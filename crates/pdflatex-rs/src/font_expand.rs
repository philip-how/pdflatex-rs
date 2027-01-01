//! pdfTeX automatic Type 1 font expansion (`pdftex.web` §17411-17710,
//! §20662-20860).
//!
//! pdfTeX keeps the expansion configuration in C arrays outside `eqtb` and
//! outside the dumped format (`pdftex.web:20599-20611`).  The metrics of an
//! automatically expanded font, however, are ordinary `font_info` words and
//! are therefore part of a format dump.  This module mirrors that split:
//! [`FontExpandStore`] lives in `Vm` next to `font_codes` (runtime-only and
//! cleared by `load_format`), while expanded `FontInfo` records live in
//! `State::fonts` and are serialized exactly like any other font.
//!
//! `auto_expand_font` shares the base font's height/depth/lig-kern/exten/
//! parameter data and allocates only width/italic/kern arrays.  The Rust
//! `FontInfo` is a value type, so those shared tables are cloned by value;
//! `words` is nevertheless charged the source allocation
//! (`nw + ni + nk`) so `font_mem_size` accounting and the source overflow
//! behaviour stay identical.

use crate::Vm;
use crate::eqtb::{DEFAULT_HYPHEN_CHAR_CODE, DEFAULT_SKEW_CHAR_CODE};
use crate::fonts::{FONT_MAX, FONT_MEM_SIZE, read_font_info_io};
use crate::ids::{CsId, FontId, NodeId};
use crate::nodes::{MarginSide, Node};
use crate::pdf::content::round_xn_over_d;
use crate::pdf::vf::VfKind;

/// One font's runtime expansion parameters.  The source stores these in
/// `pdf_font_blink`/`elink`/`stretch`/`shrink`/`step`/`expand_ratio`/
/// `auto_expand`; none of them is written by `store_fmt_file`.
#[derive(Clone, Copy, Debug, Default)]
pub struct FontExpandInfo {
    /// `pdf_font_blink`: base font of an expanded font.
    pub blink: Option<FontId>,
    /// `pdf_font_elink`: head of the base font's expanded-font list.
    pub elink: Option<FontId>,
    /// `pdf_font_stretch`: font expanded by the stretch limit.
    pub stretch: Option<FontId>,
    /// `pdf_font_shrink`: font expanded by the shrink limit.
    pub shrink: Option<FontId>,
    /// `pdf_font_step`: one expansion step in thousandths.
    pub step: i32,
    /// `pdf_font_expand_ratio`: this font's expansion amount.
    pub expand_ratio: i32,
    /// `pdf_font_auto_expand`.
    pub auto_expand: bool,
    /// `pdf_font_type <> new_font_type` for the source's "first use"
    /// warning.  A font becomes non-new when a character is written out.
    pub used: bool,
    /// True once this font has been linked onto any base font's `elink` chain.
    /// Used only to invalidate derivable chain caches if the font is later
    /// relinked or has its `expand_ratio` mutated.
    in_elink_chain: bool,
}

/// Maximum ratio span backed by a direct-indexed `Vec<FontId>` table per base
/// font.  Covers every valid `\pdffontexpand` range (`-500..=1000` => 1501);
/// typical microtype (`-20..=20`) allocates only 41 slots (164 bytes).
const MAX_DENSE_EXPAND_SPAN: usize = 1501;

/// Purely derivable O(1) lookup mirror of one base font's `elink` chain.
///
/// Always derived from [`FontExpandStore::entries`]; never serialized and
/// invalidated immediately whenever any linked node's `elink` or
/// `expand_ratio` changes.
#[derive(Clone, Debug, Default)]
struct ExpandChainCache {
    generation: u64,
    head: Option<FontId>,
    min_ratio: i32,
    /// Direct-indexed ratio map (`dense[(e - min_ratio) as usize]`), with
    /// [`FontId::NULL`] as the absent sentinel (nullfont is never linked into
    /// `elink`).
    dense: Vec<FontId>,
    /// Fallback for any ratio outside `min_ratio..min_ratio + dense.len()`.
    extra: Vec<(i32, FontId)>,
}

impl ExpandChainCache {
    #[inline]
    fn get(&self, e: i32) -> Option<FontId> {
        let off = (e as i64).wrapping_sub(self.min_ratio as i64);
        if off >= 0 && (off as usize) < self.dense.len() {
            let id = self.dense[off as usize];
            return (id != FontId::NULL).then_some(id);
        }
        if !self.extra.is_empty() {
            for &(ratio, id) in &self.extra {
                if ratio == e {
                    return Some(id);
                }
            }
        }
        None
    }

    /// Record `(e -> id)` during a head-to-tail rebuild only if `e` is not
    /// yet present, so the first node on `elink` wins.
    fn insert_if_absent(&mut self, e: i32, id: FontId) {
        let off = (e as i64).wrapping_sub(self.min_ratio as i64);
        if off >= 0 && (off as usize) < self.dense.len() {
            let slot = &mut self.dense[off as usize];
            if *slot == FontId::NULL {
                *slot = id;
            }
            return;
        }
        if !self.extra.iter().any(|&(ratio, _)| ratio == e) {
            self.extra.push((e, id));
        }
    }

    /// Update the cache in place after prepending a fresh node at the head of
    /// `elink`.  Returns `false` if `e` lies outside the dense window so the
    /// caller can lazily rebuild a widened window on the next lookup.
    #[inline]
    fn record_head(&mut self, new_head: FontId, e: i32) -> bool {
        let off = (e as i64).wrapping_sub(self.min_ratio as i64);
        if off >= 0 && (off as usize) < self.dense.len() {
            self.dense[off as usize] = new_head;
            self.head = Some(new_head);
            return true;
        }
        false
    }
}

/// Runtime-only per-font expansion state, keyed by [`FontId`].
#[derive(Default, Clone)]
pub struct FontExpandStore {
    entries: Vec<Option<FontExpandInfo>>,
    /// Derivable per-base-font mirrors of `elink` chains, kept parallel to
    /// `entries` so [`FontExpandInfo`] stays `Copy` with zero heap overhead.
    chain_cache: Vec<Option<ExpandChainCache>>,
    /// Monotonic epoch bumped whenever an already-linked node's `elink` or
    /// `expand_ratio` is mutated, invalidating all cached chains in O(1).
    chain_generation: u64,
}

impl FontExpandStore {
    #[inline]
    pub fn get(&self, font: FontId) -> Option<&FontExpandInfo> {
        self.entries.get(font.0 as usize).and_then(Option::as_ref)
    }

    pub fn entry(&mut self, font: FontId) -> &mut FontExpandInfo {
        let index = font.0 as usize;
        if self.entries.len() <= index {
            self.entries.resize_with(index + 1, || None);
        }
        self.entries[index].get_or_insert_with(FontExpandInfo::default)
    }

    /// `load_fmt_file` does not restore any of the C arrays that hold this
    /// state (`pdftex.web:33088-33108` dumps font_info only).
    pub fn reset(&mut self) {
        self.entries.clear();
        self.chain_cache.clear();
        self.chain_generation = 0;
    }

    #[inline]
    fn invalidate_chain_caches(&mut self) {
        self.chain_generation = self.chain_generation.wrapping_add(1);
    }

    /// Derived glyph results are valid within a line-break or packing call
    /// until an existing font is rebound or an existing chain is relinked.
    pub(crate) fn cache_generation(&self) -> u64 {
        self.chain_generation
    }

    /// Look up the first font with `expand_ratio == e` on `font`'s `elink`
    /// chain using the derivable O(1) cache, rebuilding from authoritative
    /// `elink` links whenever stale or absent.
    #[inline]
    pub(crate) fn lookup_expanded(&mut self, font: FontId, e: i32) -> Option<FontId> {
        let index = font.0 as usize;
        let head = self
            .entries
            .get(index)
            .and_then(Option::as_ref)
            .and_then(|info| info.elink)?;
        if let Some(Some(cache)) = self.chain_cache.get(index) {
            if cache.generation == self.chain_generation && cache.head == Some(head) {
                return cache.get(e);
            }
        }
        self.rebuild_chain_cache(font, head).get(e)
    }

    #[inline(never)]
    fn rebuild_chain_cache(&mut self, font: FontId, head: FontId) -> &ExpandChainCache {
        let index = font.0 as usize;
        let info = self.entries[index].as_ref().expect("base font entry exists");
        let mut min_r: Option<i32> = None;
        let mut max_r: Option<i32> = None;
        let mut note_ratio = |r: i32| {
            min_r = Some(min_r.map_or(r, |m| m.min(r)));
            max_r = Some(max_r.map_or(r, |m| m.max(r)));
        };
        if let Some(stretch) = info.stretch {
            if let Some(si) = self.get(stretch) {
                note_ratio(si.expand_ratio);
            }
        }
        if let Some(shrink) = info.shrink {
            if let Some(si) = self.get(shrink) {
                note_ratio(si.expand_ratio);
            }
        }
        let limit = self.entries.len();
        let mut k = Some(head);
        let mut steps = 0usize;
        while let Some(id) = k {
            let node = self.get(id);
            let ratio = node.map_or(0, |n| n.expand_ratio);
            note_ratio(ratio);
            k = node.and_then(|n| n.elink);
            steps += 1;
            if steps > limit {
                break;
            }
        }
        let (min_ratio, dense_len) = match (min_r, max_r) {
            (Some(lo), Some(hi)) => {
                let span = (hi as i64 - lo as i64) + 1;
                if span > 0 && (span as usize) <= MAX_DENSE_EXPAND_SPAN {
                    (lo, span as usize)
                } else {
                    (0, 0)
                }
            }
            _ => (0, 0),
        };
        let mut cache = ExpandChainCache {
            generation: self.chain_generation,
            head: Some(head),
            min_ratio,
            dense: vec![FontId::NULL; dense_len],
            extra: Vec::new(),
        };
        let mut k = Some(head);
        let mut steps = 0usize;
        while let Some(id) = k {
            let node = self.get(id);
            let ratio = node.map_or(0, |n| n.expand_ratio);
            cache.insert_if_absent(ratio, id);
            k = node.and_then(|n| n.elink);
            steps += 1;
            if steps > limit {
                break;
            }
        }
        if self.chain_cache.len() <= index {
            self.chain_cache.resize_with(index + 1, || None);
        }
        self.chain_cache[index] = Some(cache);
        self.chain_cache[index].as_ref().expect("just populated")
    }

    /// Prepend `new` onto `font`'s `elink` chain and maintain or invalidate
    /// the derivable lookup cache.
    fn link_expanded(&mut self, font: FontId, new: FontId, e: i32) {
        let old_head = self.get(font).and_then(|info| info.elink);
        // If `font` itself is already on an ancestor `elink` chain, rewriting
        // `font.elink` splices `new` into every ancestor chain without
        // changing the ancestor's head pointer; invalidate all cached chains
        // in O(1).  Likewise if `new` already had links or aliases `font`.
        let font_in_chain = self.get(font).is_some_and(|info| info.in_elink_chain);
        let new_had_links = self
            .get(new)
            .is_some_and(|info| info.in_elink_chain || info.elink.is_some());
        {
            let new_entry = self.entry(new);
            new_entry.elink = old_head;
            new_entry.in_elink_chain = true;
        }
        self.entry(font).elink = Some(new);
        if font_in_chain || new_had_links || new == font {
            self.invalidate_chain_caches();
            return;
        }
        let index = font.0 as usize;
        if let Some(Some(cache)) = self.chain_cache.get_mut(index) {
            if cache.generation == self.chain_generation && cache.head == old_head {
                if !cache.record_head(new, e) {
                    self.chain_cache[index] = None;
                }
            }
        }
    }

    /// Reference linked-list traversal for tests verifying cache equivalence.
    #[cfg(test)]
    fn walk_elink(&self, font: FontId, e: i32) -> Option<FontId> {
        let limit = self.entries.len();
        let mut k = self.get(font).and_then(|info| info.elink);
        let mut steps = 0usize;
        while let Some(id) = k {
            let node = self.get(id);
            if node.map_or(0, |info| info.expand_ratio) == e {
                return Some(id);
            }
            k = node.and_then(|info| info.elink);
            steps += 1;
            if steps > limit {
                break;
            }
        }
        None
    }

    /// True only before any `\pdffontexpand`/auto-expansion entry exists.
    /// The checkpoint profile rejects a live expansion store rather than
    /// pretending the dumped font metrics cover it.
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// `pdf_font_type[f] <> new_font_type` after the first shipped character.
    pub fn mark_used(&mut self, font: FontId) {
        self.entry(font).used = true;
    }

    /// `get_font_auto_expand_ratio` (`pdftex.web:16066`).
    pub fn auto_expand_ratio(&self, font: FontId) -> i32 {
        match self.get(font) {
            Some(info) if info.auto_expand => info.expand_ratio,
            _ => 0,
        }
    }

    /// The base font when this is an automatically expanded font.
    pub fn auto_expand_base(&self, font: FontId) -> Option<FontId> {
        self.get(font)
            .filter(|info| info.auto_expand)
            .and_then(|info| info.blink)
    }
}

/// Glyph substitutions for one hpack pass, which uses a single expansion
/// ratio. Collisions replace earlier entries. The font store retains all
/// actual variants and remains responsible for their creation and order.
pub(crate) struct FontSubstitution {
    ratio: i32,
    generation: u64,
    glyphs: [Option<(FontId, u8, FontId)>; 128],
}

impl FontSubstitution {
    pub(crate) fn new(ratio: i32, generation: u64) -> Self {
        Self {
            ratio,
            generation,
            glyphs: [None; 128],
        }
    }

    pub(crate) fn resolve(&mut self, vm: &mut Vm, font: FontId, character: u8) -> FontId {
        let generation = vm.font_expand.cache_generation();
        if self.generation != generation {
            self.glyphs.fill(None);
            self.generation = generation;
        }
        let slot = &mut self.glyphs[character as usize & 127];
        if let Some((cached_font, cached_character, variant)) = *slot {
            if cached_font == font && cached_character == character {
                return variant;
            }
        }
        let variant = vm.subst_font_for(font, character, self.ratio);
        if variant != FontId::NULL && !vm.done {
            *slot = Some((font, character, variant));
        }
        variant
    }
}

impl Vm {
    /// `expand_font_name` (`pdftex.web:17399`): the base name with the
    /// signed expansion amount appended (`cmr10+20`, `cmr10-20`).
    pub(crate) fn expand_font_name(&self, font: FontId, e: i32) -> String {
        let base = &self.font(font).name;
        if e > 0 {
            format!("{base}+{e}")
        } else {
            format!("{base}{e}")
        }
    }

    /// `auto_expand_font` (`pdftex.web:17411`): create the expanded font
    /// without loading a TFM.  Only width, italic and kern values are
    /// scaled; height, depth, lig-kern, extensible and parameter data are
    /// shared with the base font.
    pub(crate) fn auto_expand_font(&mut self, font: FontId, e: i32) -> FontId {
        let name = self.expand_font_name(font, e);
        self.auto_expand_font_named(font, e, name)
    }

    fn auto_expand_font_named(&mut self, font: FontId, e: i32, name: String) -> FontId {
        let base = self.font(font).clone();
        let widths: Vec<i32> = base
            .widths
            .iter()
            .map(|&w| round_xn_over_d(w, 1000 + e, 1000))
            .collect();
        let italics: Vec<i32> = base
            .italics
            .iter()
            .map(|&w| round_xn_over_d(w, 1000 + e, 1000))
            .collect();
        let kern: Vec<i32> = base
            .kern
            .iter()
            .map(|&w| round_xn_over_d(w, 1000 + e, 1000))
            .collect();
        // The source allocates only these three tables in font_info
        // (`17438-17460`); the remaining bases are shared.
        let words = widths.len() + italics.len() + kern.len();
        // `k:=font_ptr+1; incr(font_ptr); if font_ptr>=font_max then
        // overflow` (`17424-17428`).  Note this is one slot stricter than
        // `read_font_info`'s `font_ptr=font_max` test; keep the source
        // asymmetry.
        if self.fonts.len() >= FONT_MAX {
            self.overflow("maximum internal font number (font_max)", FONT_MAX as i32);
            return FontId::NULL;
        }
        let used: usize = self.fonts.iter().map(|f| f.words).sum();
        // `if fmem_ptr+nw+ni+nk >= font_mem_size then overflow`
        // (`17431-17433`).
        if used + words >= FONT_MEM_SIZE {
            self.overflow(
                "number of words of font memory (font_mem_size)",
                FONT_MEM_SIZE as i32,
            );
            return FontId::NULL;
        }
        let mut expanded = base;
        expanded.name = name;
        // `char_base[k] := char_base[f]` (`pdftex.web:17435`): the variant
        // shares the base's persistent character-info words, so a later
        // `\tagcode` write to either font is visible through both.  The
        // ordinary `FontInfo::clone` above deep-copies; this is the explicit
        // source alias.
        expanded.char_info = self.font(font).char_info.shared();
        expanded.widths = widths;
        expanded.italics = italics;
        expanded.kern = kern;
        expanded.words = words;
        self.fonts.push(expanded);
        self.font_ptr()
    }

    /// `copy_expand_params` (`pdftex.web:17469`): bind the expanded font to
    /// its base font and alias the lp/rp/ef code tables.  pdfTeX lazily
    /// creates the base tables here with defaults 0/0/1000; the typed
    /// `FontCodeStore` handle keeps the aliasing explicit.
    ///
    /// This procedure does **not** touch `param_base` or any metric table.
    /// The source only assigns `param_base[k] := param_base[f]` in
    /// `auto_expand_font` (`17440`); `tfm_lookup` may reuse a real TFM or an
    /// older synthesized variant, whose persistent parameter table must stay
    /// exactly as dumped/reused even when `pdf_font_blink` is rebound here.
    pub(crate) fn copy_expand_params(&mut self, k: FontId, f: FontId, e: i32) {
        let base_code = self.font_codes.ensure(f);
        self.font_codes.bind(k, base_code);
        let (step, auto_expand) = match self.font_expand.get(f) {
            Some(info) => (info.step, info.auto_expand),
            None => (0, false),
        };
        let mutates_linked = self
            .font_expand
            .get(k)
            .is_some_and(|info| info.in_elink_chain || info.elink.is_some());
        let info = self.font_expand.entry(k);
        info.expand_ratio = e;
        info.step = step;
        info.auto_expand = auto_expand;
        info.blink = Some(f);
        info.elink = None;
        info.stretch = None;
        info.shrink = None;
        info.used = false;
        if mutates_linked {
            self.font_expand.invalidate_chain_caches();
        }
    }

    /// `load_expand_font` (`pdftex.web:17522`).  A real TFM named
    /// `base+e` wins over automatic creation; only when it is absent and
    /// `autoexpand` was declared does the source synthesize metrics.
    pub(crate) fn load_expand_font(&mut self, font: FontId, e: i32) -> FontId {
        let name = self.expand_font_name(font, e);
        let size = self.font(font).size;
        if let Some(existing) = self
            .fonts
            .iter()
            .position(|f| f.name == name && f.size == size)
        {
            let k = FontId(existing as u32);
            self.copy_expand_params(k, font, e);
            self.font_expand.invalidate_chain_caches();
            return k;
        }
        let auto_expand = self
            .font_expand
            .get(font)
            .map(|info| info.auto_expand)
            .unwrap_or(false);
        if auto_expand {
            let k = self.auto_expand_font_named(font, e, name);
            if k != FontId::NULL {
                self.copy_expand_params(k, font, e);
            }
            return k;
        }
        let area = self.font(font).area.clone();
        match read_font_info_io(&mut self.host, &name, &area, size) {
            Ok(mut parsed) => {
                let used: usize = self.fonts.iter().map(|f| f.words).sum();
                if self.font_ptr().0 as usize == FONT_MAX
                    || used + parsed.info.words > FONT_MEM_SIZE
                {
                    self.report_font_no_room(CsId(null_cs()), &name, &area, size);
                    FontId::NULL
                } else {
                    parsed.info.id_text = self.font(font).id_text.clone();
                    parsed.info.hyphen_char = self.eqtb.int_par(DEFAULT_HYPHEN_CHAR_CODE);
                    parsed.info.skew_char = self.eqtb.int_par(DEFAULT_SKEW_CHAR_CODE);
                    let k = self.install_parsed_font(parsed);
                    self.copy_expand_params(k, font, e);
                    k
                }
            }
            Err(err) => {
                self.report_font_error(CsId(null_cs()), &name, &area, size, err);
                FontId::NULL
            }
        }
    }

    /// `get_expand_font` (`pdftex.web:17585`): search the base font's
    /// expanded-font list, creating and linking a new font when absent.
    pub(crate) fn get_expand_font(&mut self, font: FontId, e: i32) -> FontId {
        if let Some(id) = self.font_expand.lookup_expanded(font, e) {
            return id;
        }
        let new = self.load_expand_font(font, e);
        if new != FontId::NULL {
            self.font_expand.link_expanded(font, new, e);
        }
        new
    }

    /// `fix_expand_value` (`pdftex.web:17556`): clamp to the declared limit
    /// and round to the nearest multiple of the expansion step.
    pub(crate) fn fix_expand_value(&self, font: FontId, e: i32) -> i32 {
        if e == 0 {
            return 0;
        }
        let info = self.font_expand.get(font).cloned().unwrap_or_default();
        let (mut value, negative, max_expand) = if e < 0 {
            (
                -e,
                true,
                info.shrink
                    .and_then(|k| self.font_expand.get(k))
                    .map(|k| -k.expand_ratio)
                    .unwrap_or(0),
            )
        } else {
            (
                e,
                false,
                info.stretch
                    .and_then(|k| self.font_expand.get(k))
                    .map(|k| k.expand_ratio)
                    .unwrap_or(0),
            )
        };
        if value > max_expand {
            value = max_expand;
        } else {
            let step = info.step;
            if step > 0 && value % step > 0 {
                value = step * round_xn_over_d(value, 1, step);
            }
        }
        if negative { -value } else { value }
    }

    /// `expand_font` (`pdftex.web:17605`).
    pub(crate) fn expand_font(&mut self, font: FontId, e: i32) -> FontId {
        if e == 0 {
            return font;
        }
        let e = self.fix_expand_value(font, e);
        if e == 0 {
            return font;
        }
        if self
            .font_expand
            .get(font)
            .and_then(|info| info.elink)
            .is_none()
        {
            self.pdf_error_scan("font expansion", "uninitialized pdf_font_elink");
            return font;
        }
        self.get_expand_font(font, e)
    }

    /// `set_expand_params` (`pdftex.web:17612`).
    pub(crate) fn set_expand_params(
        &mut self,
        font: FontId,
        auto_expand: bool,
        stretch_limit: i32,
        shrink_limit: i32,
        step: i32,
        expand_ratio: i32,
    ) {
        {
            let info = self.font_expand.entry(font);
            info.step = step;
            info.auto_expand = auto_expand;
        }
        if stretch_limit > 0 {
            let k = self.get_expand_font(font, stretch_limit);
            if k != FontId::NULL {
                self.font_expand.entry(font).stretch = Some(k);
            }
        }
        if shrink_limit > 0 {
            let k = self.get_expand_font(font, -shrink_limit);
            if k != FontId::NULL {
                self.font_expand.entry(font).shrink = Some(k);
            }
        }
        if expand_ratio != 0 {
            let mutates_linked = self
                .font_expand
                .get(font)
                .is_some_and(|info| info.in_elink_chain && info.expand_ratio != expand_ratio);
            self.font_expand.entry(font).expand_ratio = expand_ratio;
            if mutates_linked {
                self.font_expand.invalidate_chain_caches();
            }
        }
    }

    /// `vf_expand_local_fonts` (`pdftex.web:17626-17640`): after
    /// `set_expand_params(f,...)`, an already-virtual font propagates the
    /// same configuration to every local (`vf_i_fnts`), recursively for a
    /// local that is itself virtual.  This is what makes automatic expansion
    /// of `\letterspacefont` work: the synthetic outer VF was created before
    /// `\pdffontexpand`, so its physical base would otherwise never receive
    /// the expansion parameters needed to resolve the expanded local back to
    /// the original face.
    fn vf_expand_local_fonts(&mut self, font: FontId, visiting: &mut Vec<FontId>) {
        // A malformed or recursive VF graph must terminate.  The source's
        // recursion has no explicit guard; a visited set keeps a corrupt
        // local graph from overflowing the stack.
        if visiting.contains(&font) {
            return;
        }
        visiting.push(font);
        let Some(parsed) = self.pdf_vf.font(font) else {
            visiting.pop();
            return;
        };
        let info = self.font_expand.get(font).cloned().unwrap_or_default();
        let stretch_limit = info
            .stretch
            .and_then(|k| self.font_expand.get(k))
            .map(|k| k.expand_ratio)
            .unwrap_or(0);
        let shrink_limit = info
            .shrink
            .and_then(|k| self.font_expand.get(k))
            .map(|k| -k.expand_ratio)
            .unwrap_or(0);
        let locals: Vec<FontId> = parsed
            .locals
            .iter()
            .skip(parsed.default_local)
            .map(|local| local.font)
            .collect();
        for local in locals {
            self.set_expand_params(
                local,
                info.auto_expand,
                stretch_limit,
                shrink_limit,
                info.step,
                info.expand_ratio,
            );
            if self.pdf_vf.kind(local) == Some(VfKind::Virtual) {
                self.vf_expand_local_fonts(local, visiting);
            }
        }
        visiting.pop();
    }

    /// `read_expand_font` (`pdftex.web:17642`): `\pdffontexpand`.
    pub(crate) fn read_expand_font(&mut self) {
        self.scan_font_ident();
        let font = self.cur_val.font().unwrap_or(FontId::NULL);
        if font == FontId::NULL {
            self.pdf_error_scan("font expansion", "invalid font identifier");
            return;
        }
        if self
            .font_expand
            .get(font)
            .and_then(|info| info.blink)
            .is_some()
        {
            self.pdf_error_scan(
                "font expansion",
                "\\pdffontexpand cannot be used this way (the base font has been expanded)",
            );
            return;
        }
        self.scan_optional_equals();
        self.scan_int();
        let stretch_limit = fix_int(self.cur_val.int(), 0, 1000);
        self.scan_int();
        let shrink_limit = fix_int(self.cur_val.int(), 0, 500);
        self.scan_int();
        let font_step = fix_int(self.cur_val.int(), 0, 100);
        if font_step == 0 {
            self.pdf_error_scan("font expansion", "invalid step");
            return;
        }
        let mut stretch_limit = stretch_limit - stretch_limit % font_step;
        if stretch_limit < 0 {
            stretch_limit = 0;
        }
        let mut shrink_limit = shrink_limit - shrink_limit % font_step;
        if shrink_limit < 0 {
            shrink_limit = 0;
        }
        if stretch_limit == 0 && shrink_limit == 0 {
            self.pdf_error_scan("font expansion", "invalid limit(s)");
            return;
        }
        let auto_expand = if self.scan_keyword("autoexpand") {
            self.scan_optional_space();
            true
        } else {
            false
        };

        let info = self.font_expand.get(font).cloned().unwrap_or_default();
        if info.expand_ratio != 0 {
            self.pdf_error_scan(
                "font expansion",
                "this font has been expanded by another font so it cannot be used now",
            );
            return;
        }
        if info.step != 0 {
            if info.step != font_step {
                self.pdf_error_scan(
                    "font expansion",
                    "font has been expanded with different expansion step",
                );
                return;
            }
            let stretch_ok = match info.stretch {
                None => stretch_limit == 0,
                Some(k) => {
                    self.font_expand.get(k).map(|k| k.expand_ratio).unwrap_or(0) == stretch_limit
                }
            };
            if !stretch_ok {
                self.pdf_error_scan(
                    "font expansion",
                    "font has been expanded with different stretch limit",
                );
                return;
            }
            let shrink_ok = match info.shrink {
                None => shrink_limit == 0,
                Some(k) => {
                    self.font_expand
                        .get(k)
                        .map(|k| -k.expand_ratio)
                        .unwrap_or(0)
                        == shrink_limit
                }
            };
            if !shrink_ok {
                self.pdf_error_scan(
                    "font expansion",
                    "font has been expanded with different shrink limit",
                );
                return;
            }
            if info.auto_expand != auto_expand {
                self.pdf_error_scan(
                    "font expansion",
                    "font has been expanded with different auto expansion value",
                );
                return;
            }
        } else {
            if info.used {
                self.pdf_warning_web(
                    "font expansion",
                    b"font should be expanded before its first use",
                    true,
                    true,
                );
            }
            self.set_expand_params(font, auto_expand, stretch_limit, shrink_limit, font_step, 0);
            if self.pdf_vf.kind(font) == Some(VfKind::Virtual) {
                self.vf_expand_local_fonts(font, &mut Vec::new());
            }
        }
    }

    /// `char_stretch` and `char_shrink` (`pdftex.web:20690-20719`) share
    /// the base character width and expansion factor.
    pub(crate) fn char_expansion(&self, font: FontId, character: u8, width: i32) -> (i32, i32) {
        let Some(info) = self.font_expand.get(font) else {
            return (0, 0);
        };
        if info.stretch.is_none() && info.shrink.is_none() {
            return (0, 0);
        }
        self.char_expansion_with_limits(font, info.stretch, info.shrink, character, width)
    }

    #[inline]
    pub(crate) fn char_expansion_with_limits(
        &self,
        font: FontId,
        stretch_font: Option<FontId>,
        shrink_font: Option<FontId>,
        character: u8,
        width: i32,
    ) -> (i32, i32) {
        let ef = self.font_codes.ef(font, character) as i32;
        if ef <= 0 {
            return (0, 0);
        }
        let stretch = stretch_font
            .map_or(0, |k| self.font(k).char_width(character) - width)
            .max(0);
        let shrink = shrink_font
            .map_or(0, |k| width - self.font(k).char_width(character))
            .max(0);
        if ef == 1000 {
            return (stretch, shrink);
        }
        (
            round_xn_over_d(stretch, ef, 1000),
            round_xn_over_d(shrink, ef, 1000),
        )
    }

    fn edge_font_char(&self, id: Option<NodeId>) -> Option<(FontId, u8)> {
        match id.and_then(|id| self.nodes.get(id)) {
            Some(Node::Char { font, character }) => Some((*font, *character)),
            Some(Node::Ligature {
                font, character, ..
            }) => Some((*font, *character)),
            _ => None,
        }
    }

    /// The immediate predecessor node of a kern, as pdfTeX's `prev_char_p`.
    /// `kern_stretch` requires `link(prev_char_p)=p`; callers pass the actual
    /// predecessor from their own scan, and the link check is repeated here
    /// because a glue node does not clear `prev_char_p` in the source.
    fn previous_char_of(&self, prev: Option<NodeId>, kern: NodeId) -> Option<(FontId, u8)> {
        let prev = prev?;
        if self.nodes.link(prev) != Some(kern) {
            return None;
        }
        self.edge_font_char(Some(prev))
    }

    /// `kern_stretch` (`pdftex.web:20757`).
    pub(crate) fn kern_stretch(&self, prev: Option<NodeId>, kern: NodeId) -> i32 {
        let Some((font, left_char)) = self.previous_char_of(prev, kern) else {
            return 0;
        };
        let Some(next) = self.nodes.link(kern) else {
            return 0;
        };
        let Some((right_font, right_char)) = self.edge_font_char(Some(next)) else {
            return 0;
        };
        if right_font != font {
            return 0;
        }
        let Some(stretch) = self.font_expand.get(font).and_then(|i| i.stretch) else {
            return 0;
        };
        let Some(width) = self.nodes.get(kern).and_then(|n| match n {
            Node::Kern { width, .. } => Some(*width),
            _ => None,
        }) else {
            return 0;
        };
        let d = self.font(stretch).get_kern(left_char, right_char);
        let ef = self.font_codes.ef(font, left_char) as i32;
        round_xn_over_d(d - width, ef, 1000)
    }

    /// `kern_shrink` (`pdftex.web:20786`).
    pub(crate) fn kern_shrink(&self, prev: Option<NodeId>, kern: NodeId) -> i32 {
        let Some((font, left_char)) = self.previous_char_of(prev, kern) else {
            return 0;
        };
        let Some(next) = self.nodes.link(kern) else {
            return 0;
        };
        let Some((right_font, right_char)) = self.edge_font_char(Some(next)) else {
            return 0;
        };
        if right_font != font {
            return 0;
        }
        let Some(shrink) = self.font_expand.get(font).and_then(|i| i.shrink) else {
            return 0;
        };
        let Some(width) = self.nodes.get(kern).and_then(|n| match n {
            Node::Kern { width, .. } => Some(*width),
            _ => None,
        }) else {
            return 0;
        };
        let d = self.font(shrink).get_kern(left_char, right_char);
        let ef = self.font_codes.ef(font, left_char) as i32;
        round_xn_over_d(width - d, ef, 1000)
    }

    /// `do_subst_font` (`pdftex.web:20812`): replace a character/ligature
    /// node's font by the expansion variant selected through its ef code.
    /// Returns the character-level substitution used by the margin-kern
    /// variation code without needing a scratch node.
    pub(crate) fn subst_font_for(&mut self, font: FontId, character: u8, ratio: i32) -> FontId {
        let Some(info) = self.font_expand.get(font) else {
            return font;
        };
        let (limit, sign) = match ratio.cmp(&0) {
            std::cmp::Ordering::Greater => (info.stretch, 1),
            std::cmp::Ordering::Less => (info.shrink, -1),
            std::cmp::Ordering::Equal => return font,
        };
        let Some(limit) = limit else {
            return font;
        };
        let ef = self.font_codes.ef(font, character) as i32;
        if ef == 0 {
            return font;
        }
        let max = self
            .font_expand
            .get(limit)
            .map_or(0, |k| sign * k.expand_ratio);
        let e = crate::arith::ext_xn_over_d(ratio * ef, max, 1_000_000);
        self.expand_font(font, e)
    }

    /// `do_subst_font` (`pdftex.web:20812`).
    pub(crate) fn do_subst_font(&mut self, node: NodeId, substitution: &mut FontSubstitution) {
        if let Some(Node::Disc {
            pre_break,
            post_break,
            ..
        }) = self.nodes.get(node)
        {
            let (pre_break, post_break) = (*pre_break, *post_break);
            for branch in [pre_break, post_break] {
                let mut r = branch;
                while let Some(id) = r {
                    if matches!(
                        self.nodes.get(id),
                        Some(Node::Char { .. }) | Some(Node::Ligature { .. })
                    ) {
                        self.do_subst_font(id, substitution);
                    }
                    r = self.nodes.link(id);
                }
            }
            return;
        }
        let (font, character, is_ligature) = match self.nodes.get(node) {
            Some(Node::Char { font, character }) => (*font, *character, false),
            Some(Node::Ligature {
                font, character, ..
            }) => (*font, *character, true),
            _ => {
                self.pdf_error_scan("font expansion", "invalid node type");
                return;
            }
        };
        let new_font = substitution.resolve(self, font, character);
        if new_font == font {
            return;
        }
        let ligature_list = if is_ligature {
            match self.nodes.get(node) {
                Some(Node::Ligature { list, .. }) => *list,
                _ => None,
            }
        } else {
            None
        };
        match self.nodes.get_mut(node) {
            Some(Node::Char { font, .. }) => *font = new_font,
            Some(Node::Ligature { font, .. }) => *font = new_font,
            _ => {}
        }
        let mut r = ligature_list;
        while let Some(id) = r {
            if let Some(Node::Char { font, .. }) = self.nodes.get_mut(id) {
                *font = new_font;
            }
            r = self.nodes.link(id);
        }
    }

    /// `char_pw` (`pdftex.web:20866`) without updating the edge-character
    /// globals.  Used by hpack's margin-kern expansion calculation.
    pub(crate) fn font_char_pw(&self, font: FontId, character: u8, side: MarginSide) -> i32 {
        let code = match side {
            MarginSide::Left => self.font_codes.lp(font, character),
            MarginSide::Right => self.font_codes.rp(font, character),
        };
        if code == 0 {
            return 0;
        }
        let quad = self.font_param(font, 6).unwrap_or(0);
        round_xn_over_d(quad, code as i32, 1000)
    }
}

/// `fix_int` (`pdftex.web:15443`) for scanned font-expansion integers.
fn fix_int(value: i32, min: i32, max: i32) -> i32 {
    value.clamp(min, max)
}

/// The source's `null_cs` spelling for a font error without a user
/// identifier.
fn null_cs() -> u32 {
    crate::eqtb::NULL_CS as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fonts::{CharInfo, CharInfoStore, Exten, FontInfo, LIG_TAG, LigKern, ParsedFont};

    fn vm_with_font() -> (Vm, FontId) {
        let mut vm = Vm::new(0, true).expect("vm");
        let mut info = FontInfo::null();
        info.name = "probe".to_string();
        info.id_text = "probe".to_string();
        info.widths = vec![0, 100, 101, 5, -5];
        info.heights = vec![0, 10];
        info.depths = vec![0, 20];
        info.italics = vec![0, 7, -7];
        info.char_info = CharInfoStore::from(vec![CharInfo::default(); 256]);
        info.char_info.set(
            b'a',
            CharInfo {
                width_index: 1,
                height_index: 1,
                depth_index: 1,
                italic_index: 1,
                tag: 0,
                remainder: 0,
            },
        );
        info.char_info.set(
            b'b',
            CharInfo {
                width_index: 2,
                height_index: 1,
                depth_index: 0,
                italic_index: 2,
                tag: 0,
                remainder: 0,
            },
        );
        info.char_info.set(
            b'c',
            CharInfo {
                width_index: 3,
                height_index: 1,
                depth_index: 1,
                italic_index: 1,
                tag: 0,
                remainder: 0,
            },
        );
        info.char_info.set(
            b'd',
            CharInfo {
                width_index: 4,
                height_index: 1,
                depth_index: 1,
                italic_index: 1,
                tag: 0,
                remainder: 0,
            },
        );
        info.bc = b'a';
        info.ec = b'd';
        info.lig_kern = vec![LigKern::default()];
        info.kern = vec![-7, 7];
        info.exten = vec![Exten::default()];
        let base = vm.install_parsed_font(ParsedFont {
            info,
            params: vec![0; 7],
        });
        (vm, base)
    }

    #[test]
    fn auto_expanded_metrics_scale_only_width_italic_kern() {
        let (mut vm, base) = vm_with_font();
        let plus = vm.auto_expand_font(base, 20);
        assert_eq!(vm.font(plus).name, "probe+20");
        assert_eq!(vm.font(plus).widths, vec![0, 102, 103, 5, -5]);
        assert_eq!(vm.font(plus).italics, vec![0, 7, -7]);
        assert_eq!(vm.font(plus).kern, vec![-7, 7]);
        assert_eq!(vm.font(plus).heights, vm.font(base).heights);
        assert_eq!(vm.font(plus).depths, vm.font(base).depths);
        assert_eq!(vm.font(plus).lig_kern, vm.font(base).lig_kern);
        assert_eq!(vm.font(plus).exten, vm.font(base).exten);
        assert_eq!(
            vm.font_param_values(plus),
            vm.font_param_values(base),
            "auto_expand_font must share the base param_base table"
        );
        assert_eq!(vm.font(plus).param_table, vm.font(base).param_table);
        assert_eq!(vm.font(plus).words, 5 + 3 + 2);

        // Exactly .5 rounds away from zero in both directions.
        let plus100 = vm.auto_expand_font(base, 100);
        assert_eq!(vm.font(plus100).widths, vec![0, 110, 111, 6, -6]);
        assert_eq!(vm.font(plus100).kern, vec![-8, 8]);
        let minus = vm.auto_expand_font(base, -20);
        assert_eq!(vm.font(minus).name, "probe-20");
        assert_eq!(vm.font(minus).widths, vec![0, 98, 99, 5, -5]);

        // Heights/depths and the allocated word count are not rescaled.
        assert_eq!(vm.font(minus).heights, vec![0, 10]);
        assert_eq!(vm.font(minus).depths, vec![0, 20]);
        assert_eq!(vm.font(minus).words, 10);
    }

    #[test]
    fn expansion_limits_floor_to_step_and_fix_expand_value_rounds() {
        let (mut vm, base) = vm_with_font();
        vm.font_expand.entry(base).step = 5;
        vm.font_expand.entry(base).auto_expand = true;
        let stretch = vm.auto_expand_font(base, 20);
        vm.copy_expand_params(stretch, base, 20);
        let shrink = vm.auto_expand_font(base, -15);
        vm.copy_expand_params(shrink, base, -15);
        vm.font_expand.entry(base).stretch = Some(stretch);
        vm.font_expand.entry(base).shrink = Some(shrink);

        assert_eq!(vm.fix_expand_value(base, 0), 0);
        assert_eq!(vm.fix_expand_value(base, 2), 0);
        assert_eq!(vm.fix_expand_value(base, 3), 5);
        assert_eq!(vm.fix_expand_value(base, 7), 5);
        assert_eq!(vm.fix_expand_value(base, 8), 10);
        assert_eq!(vm.fix_expand_value(base, 12), 10);
        assert_eq!(vm.fix_expand_value(base, 13), 15);
        assert_eq!(vm.fix_expand_value(base, 20), 20);
        assert_eq!(vm.fix_expand_value(base, 25), 20);
        assert_eq!(vm.fix_expand_value(base, -3), -5);
        assert_eq!(vm.fix_expand_value(base, -8), -10);
        assert_eq!(vm.fix_expand_value(base, -15), -15);
        assert_eq!(vm.fix_expand_value(base, -25), -15);
    }

    #[test]
    fn automatic_expansion_shares_mutable_font_parameters() {
        let (mut vm, base) = vm_with_font();
        vm.font_expand.entry(base).auto_expand = true;
        let expanded = vm.auto_expand_font(base, 20);
        vm.copy_expand_params(expanded, base, 20);
        assert_eq!(vm.font(expanded).param_table, vm.font(base).param_table);

        // Writes in either direction land in the one persistent table.
        vm.set_font_param(base.0 as usize, 5, 12345);
        assert_eq!(vm.font_param(expanded, 6), Some(12345));
        vm.set_font_param(expanded.0 as usize, 5, 54321);
        assert_eq!(vm.font_param(base, 6), Some(54321));
        assert_eq!(vm.font_param(expanded, 6), Some(54321));

        // A fresh real TFM owns an independent table.  Rebinding the
        // runtime blink through tfm_lookup reuse must not reparent the
        // existing expanded font or copy the new base's values.
        let mut fresh_info = FontInfo::null();
        fresh_info.name = "fresh".to_string();
        fresh_info.id_text = "fresh".to_string();
        let fresh = vm.install_parsed_font(ParsedFont {
            info: fresh_info,
            params: vec![0, 0, 0, 0, 0, 777, 0],
        });
        assert_ne!(vm.font(fresh).param_table, vm.font(base).param_table);
        vm.copy_expand_params(expanded, fresh, 20);
        assert_eq!(vm.font(expanded).param_table, vm.font(base).param_table);
        assert_eq!(vm.font_param(expanded, 6), Some(54321));
        assert_eq!(vm.font_param(fresh, 6), Some(777));

        // The immutable metric tables are the synthesized clone's own
        // scaled copies (or the base's cloned immutable values); they are
        // not overwritten merely because the runtime blink changed.
        assert_eq!(vm.font(expanded).heights, vm.font(base).heights);
        assert_ne!(vm.font(expanded).widths, vm.font(base).widths);
    }

    #[test]
    fn auto_expansion_shares_character_info_but_real_tfms_stay_independent() {
        let (mut vm, base) = vm_with_font();
        vm.font_expand.entry(base).auto_expand = true;
        let expanded = vm.auto_expand_font(base, 10);

        // `char_base[k] := char_base[f]` (`pdftex.web:17435`): both
        // directions of a tag write land in the one source block.
        vm.fonts[base.0 as usize]
            .char_info
            .with_mut(b'a', |info| info.tag = crate::fonts::LIG_TAG);
        assert_eq!(vm.font(base).get_tag_code(b'a'), 1);
        assert_eq!(vm.font(expanded).get_tag_code(b'a'), 1);
        vm.fonts[base.0 as usize].set_tag_code(b'a', -1);
        assert_eq!(vm.font(base).get_tag_code(b'a'), 0);
        assert_eq!(vm.font(expanded).get_tag_code(b'a'), 0);
        vm.fonts[expanded.0 as usize]
            .char_info
            .with_mut(b'a', |info| info.tag = crate::fonts::LIG_TAG);
        vm.fonts[expanded.0 as usize].set_tag_code(b'a', -1);
        assert_eq!(vm.font(base).get_tag_code(b'a'), 0);

        // A preloaded real expanded TFM owns a fresh block.  Reusing it
        // through `copy_expand_params` must not reparent or copy the base's
        // character info, just like the parameter-table rule.
        let mut fresh_info = FontInfo::null();
        fresh_info.name = "probe+20".to_string();
        fresh_info.id_text = "fresh".to_string();
        fresh_info.bc = b'a';
        fresh_info.ec = b'a';
        fresh_info.widths = vec![0, 42];
        fresh_info.char_info.set(
            b'a',
            CharInfo {
                width_index: 1,
                tag: LIG_TAG,
                ..CharInfo::default()
            },
        );
        let fresh = vm.install_parsed_font(ParsedFont {
            info: fresh_info,
            params: vec![0; 7],
        });
        let reused = vm.load_expand_font(base, 20);
        assert_eq!(reused, fresh, "load_expand_font reuses the real TFM");
        assert_eq!(vm.font(fresh).get_tag_code(b'a'), 1);
        // The base's cleared tag must not leak into the real TFM.
        assert_eq!(vm.font(base).get_tag_code(b'a'), 0);
        vm.fonts[base.0 as usize].set_tag_code(b'a', -1);
        assert_eq!(vm.font(fresh).get_tag_code(b'a'), 1);
        // ...and the real TFM's write must not reach the base.
        vm.fonts[fresh.0 as usize].set_tag_code(b'a', -1);
        assert_eq!(vm.font(fresh).get_tag_code(b'a'), 0);
        assert_eq!(vm.font(base).get_tag_code(b'a'), 0);
        assert_eq!(vm.font(expanded).get_tag_code(b'a'), 0);
    }

    #[test]
    fn automatic_expansion_of_a_synthetic_virtual_font_propagates_to_locals() {
        let (mut vm, base) = vm_with_font();
        // Give the outer font a real record, then attach a synthetic VF whose
        // only local is the physical base, mirroring `letter_space_font`'s
        // packet/local shape.
        let mut outer = FontInfo::null();
        outer.name = "probe+100ls".to_string();
        outer.id_text = "outer".to_string();
        let outer = vm.install_parsed_font(ParsedFont {
            info: outer,
            params: vec![0; 7],
        });
        let locals = vec![crate::pdf::vf::VfLocal {
            external: 0,
            font: base,
        }];
        vm.pdf_vf.insert(
            outer,
            crate::pdf::vf::ParsedVf {
                locals,
                default_local: 0,
                packets: std::collections::HashMap::new(),
            },
        );
        vm.pdf_vf.set_kind(outer, crate::pdf::vf::VfKind::Virtual);
        vm.set_expand_params(outer, true, 20, 20, 1, 0);
        vm.vf_expand_local_fonts(outer, &mut Vec::new());

        // The physical local received the outer's auto expansion and limits;
        // this is what later lets `auto_expand_vf` resolve `probe+20` back to
        // the real physical face instead of a missing synthetic map entry.
        let local = vm.font_expand.get(base).expect("local expansion entry");
        assert!(local.auto_expand);
        assert_eq!(local.step, 1);
        assert_eq!(
            local
                .stretch
                .and_then(|k| vm.font_expand.get(k))
                .map(|k| k.expand_ratio),
            Some(20)
        );
        assert_eq!(
            local
                .shrink
                .and_then(|k| vm.font_expand.get(k))
                .map(|k| -k.expand_ratio),
            Some(20)
        );
    }

    #[test]
    fn auto_expansion_copies_the_interword_glue_cache_once() {
        let (mut vm, base) = vm_with_font();
        vm.set_font_param(base.0 as usize, 1, 111);
        vm.set_font_param(base.0 as usize, 2, 222);
        vm.set_font_param(base.0 as usize, 3, 333);
        let cached = vm.interword_font_glue(base);
        assert_eq!(
            (cached.width, cached.stretch, cached.shrink),
            (111, 222, 333)
        );
        // `new_spec(zero_glue)` is a fresh specification, so the pointer
        // identity marker used by short_display must stay false.
        assert!(!cached.shared_zero);
        vm.font_expand.entry(base).auto_expand = true;

        // `font_glue[k] := font_glue[f]` (`pdftex.web:17432`): the new
        // variant starts with the base's cached values even when they no
        // longer equal the shared parameter words.
        vm.set_font_param(base.0 as usize, 1, 777);
        let expanded = vm.auto_expand_font(base, 20);
        assert_eq!(vm.font(expanded).font_glue, Some(cached));
        assert_eq!(vm.font(expanded).param_table, vm.font(base).param_table);

        // The cache is per font.  Clearing the base entry and reusing the
        // variant through `copy_expand_params` must not rewrite it.
        vm.fonts[base.0 as usize].font_glue = None;
        vm.copy_expand_params(expanded, base, 20);
        assert_eq!(vm.font(expanded).font_glue, Some(cached));

        // A real TFM starts with `font_glue[f]:=null` even if a caller
        // supplied a stale cache in the parsed record.
        let mut fresh_info = FontInfo::null();
        fresh_info.name = "fresh".to_string();
        fresh_info.id_text = "fresh".to_string();
        fresh_info.font_glue = Some(cached);
        let fresh = vm.install_parsed_font(ParsedFont {
            info: fresh_info,
            params: vec![0; 7],
        });
        assert_eq!(vm.font(fresh).font_glue, None);
    }

    #[test]
    fn expansion_code_tables_alias_the_base_font() {
        let (mut vm, base) = vm_with_font();
        vm.font_expand.entry(base).step = 5;
        vm.font_expand.entry(base).auto_expand = true;
        vm.font_codes.set_ef(base, b'a', 321);
        let expanded = vm.auto_expand_font(base, 20);
        vm.copy_expand_params(expanded, base, 20);
        assert_eq!(vm.font_codes.ef(base, b'a'), 321);
        assert_eq!(vm.font_codes.ef(expanded, b'a'), 321);
        vm.font_codes.set_ef(expanded, b'a', 7);
        assert_eq!(vm.font_codes.ef(base, b'a'), 7);
        vm.font_codes.reset();
        assert_eq!(vm.font_codes.ef(base, b'a'), 1000);
        assert_eq!(vm.font_codes.lp(base, b'a'), 0);
    }

    #[test]
    fn derivable_expand_chain_cache_matches_elink_across_population_reuse_mutation_and_clone() {
        let (mut vm, base) = vm_with_font();
        vm.set_expand_params(base, true, 20, 20, 1, 0);

        // Populate every step in -20..=20 in mixed order, verifying exact
        // agreement with the authoritative elink walk and stable FontId order.
        let mut created = Vec::new();
        for e in [-20, 20, 10, -10, 1, -1, 15, -15, 7, -7, 20, -20] {
            let expected_before = vm.font_expand.walk_elink(base, e);
            let id = vm.get_expand_font(base, e);
            assert_ne!(id, FontId::NULL);
            if let Some(prev) = expected_before {
                assert_eq!(id, prev, "existing ratio {e} must return identical FontId");
            } else {
                created.push((e, id));
            }
            assert_eq!(vm.font_expand.walk_elink(base, e), Some(id));
            assert_eq!(vm.font_expand.lookup_expanded(base, e), Some(id));
        }

        // Absent ratios must stay absent without creating fonts prematurely.
        let fonts_before = vm.fonts.len();
        for absent in [-19, 0, 2, 19, 25, -500, 2500] {
            assert_eq!(vm.font_expand.walk_elink(base, absent), None);
            assert_eq!(vm.font_expand.lookup_expanded(base, absent), None);
        }
        assert_eq!(vm.fonts.len(), fonts_before);

        // Out-of-window ratio (> MAX_DENSE_EXPAND_SPAN from -20..=20) still
        // works via the fallback list and matches elink.
        let extreme = vm.get_expand_font(base, 2500);
        assert_ne!(extreme, FontId::NULL);
        assert_eq!(vm.font_expand.walk_elink(base, 2500), Some(extreme));
        assert_eq!(vm.font_expand.lookup_expanded(base, 2500), Some(extreme));

        // Clone isolation: mutating a cloned FontExpandStore must not corrupt
        // the original store's cache or elink chain.
        let mut cloned_store = vm.font_expand.clone();
        assert_eq!(cloned_store.lookup_expanded(base, 10), vm.font_expand.walk_elink(base, 10));
        cloned_store.reset();
        assert!(cloned_store.is_empty());
        assert_eq!(cloned_store.lookup_expanded(base, 10), None);
        assert_eq!(vm.font_expand.lookup_expanded(base, 10), vm.font_expand.walk_elink(base, 10));

        // Multi-base reuse via `load_expand_font` (same TFM name & size):
        // reusing a linked variant from `base`'s chain mutates its `elink`
        // and must invalidate stale caches so both bases match `walk_elink`.
        let mut twin_info = vm.font(base).clone();
        twin_info.id_text = "probe_twin".to_string();
        let twin = vm.install_parsed_font(ParsedFont {
            info: twin_info,
            params: vec![0; 7],
        });
        vm.set_expand_params(twin, true, 20, 20, 1, 0);
        // `twin` reused `probe+20` and `probe-20` which were at the tail of `base`.
        for e in [-20, -15, -10, -7, -1, 1, 7, 10, 15, 20, 2500] {
            assert_eq!(
                vm.font_expand.lookup_expanded(base, e),
                vm.font_expand.walk_elink(base, e),
                "base cache diverged from elink at ratio {e} after twin reuse"
            );
            assert_eq!(
                vm.font_expand.lookup_expanded(twin, e),
                vm.font_expand.walk_elink(twin, e),
                "twin cache diverged from elink at ratio {e} after twin reuse"
            );
        }

        // Mutating an already-linked variant's `expand_ratio` via
        // `set_expand_params` must also invalidate stale caches.
        let plus10 = vm.font_expand.walk_elink(base, 10).expect("plus10 on base");
        vm.set_expand_params(plus10, true, 0, 0, 1, 12);
        assert_eq!(vm.font_expand.lookup_expanded(base, 10), vm.font_expand.walk_elink(base, 10));
        assert_eq!(vm.font_expand.lookup_expanded(base, 12), vm.font_expand.walk_elink(base, 12));
        assert_eq!(vm.font_expand.lookup_expanded(base, 12), Some(plus10));
    }

    #[test]
    fn nested_variant_expansion_invalidates_ancestor_cache_without_duplicates_and_keeps_first_match() {
        let (mut vm, base) = vm_with_font();
        vm.set_expand_params(base, true, 20, 20, 1, 0);

        // Ordinary base-font prepend stays O(1) without bumping generation.
        let v = vm.get_expand_font(base, 10);
        assert_eq!(vm.font_expand.lookup_expanded(base, 10), Some(v)); // warm base cache
        let gen_after_warm = vm.font_expand.chain_generation;
        let u = vm.get_expand_font(base, 12);
        assert_eq!(
            vm.font_expand.chain_generation, gen_after_warm,
            "ordinary unlinked base prepend must stay O(1) without invalidating caches"
        );
        // Chain is now: base -> u(12) -> v(10) -> k_-20 -> k_+20; warm base cache.
        assert_eq!(vm.font_expand.lookup_expanded(base, 12), Some(u));
        assert_eq!(vm.font_expand.lookup_expanded(base, 5), None);

        // 1. Direct `get_expand_font(v, 5)` on linked variant `v` splices `nested5`
        //    after `v` on `base`'s chain without changing `base.elink`.
        let nested5 = vm.get_expand_font(v, 5);
        assert_ne!(nested5, FontId::NULL);
        assert_eq!(vm.font_expand.walk_elink(base, 5), Some(nested5));
        assert_eq!(vm.font_expand.lookup_expanded(base, 5), Some(nested5));
        let fonts_before = vm.fonts.len();
        assert_eq!(
            vm.get_expand_font(base, 5),
            nested5,
            "base lookup must reuse spliced variant without allocating a duplicate"
        );
        assert_eq!(vm.fonts.len(), fonts_before);

        // 2. Zero/unchanged-ratio `set_expand_params(v, true, 7, 0, 1, 0)` (as in
        //    VF propagation with expand_ratio == 0) must also invalidate `base`.
        assert_eq!(vm.font_expand.lookup_expanded(base, 7), None); // base cache warm
        vm.set_expand_params(v, true, 7, 0, 1, 0);
        let nested7 = vm.font_expand.walk_elink(v, 7).expect("nested7 on v");
        assert_eq!(vm.font_expand.walk_elink(base, 7), Some(nested7));
        assert_eq!(vm.font_expand.lookup_expanded(base, 7), Some(nested7));
        let fonts_before = vm.fonts.len();
        assert_eq!(vm.get_expand_font(base, 7), nested7);
        assert_eq!(vm.fonts.len(), fonts_before);

        // 3. First-match precedence when `v` adds ratio 12 (already present ahead
        //    of `v` as `u` on `base`'s chain): `base` must still match `u` first,
        //    while `v` matches its own `v12` first.
        let v12 = vm.get_expand_font(v, 12);
        assert_ne!(v12, FontId::NULL);
        assert_ne!(v12, u);
        assert_eq!(vm.font_expand.walk_elink(base, 12), Some(u));
        assert_eq!(vm.font_expand.lookup_expanded(base, 12), Some(u));
        assert_eq!(vm.font_expand.walk_elink(v, 12), Some(v12));
        assert_eq!(vm.font_expand.lookup_expanded(v, 12), Some(v12));
        for e in [-20, 5, 7, 10, 12, 20] {
            assert_eq!(
                vm.font_expand.lookup_expanded(base, e),
                vm.font_expand.walk_elink(base, e),
                "base mismatch at ratio {e}"
            );
            assert_eq!(
                vm.font_expand.lookup_expanded(v, e),
                vm.font_expand.walk_elink(v, e),
                "v mismatch at ratio {e}"
            );
        }
    }
}
