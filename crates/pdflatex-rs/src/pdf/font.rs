//! Type 1 font resolution for the PDF backend (`pdftex.map`, encodings and
//! PFB programs).
//!
//! This is runtime-only state: the persistent format keeps `FontInfo` records
//! and VM font IDs, and the face cache is rebuilt after a format load
//! (design §4.2).  Map selection is by the exact TFM name; there is no
//! fallback face, T1/OT1 table or AFM-advance placement.  TFM `FontInfo`
//! widths remain authoritative.

use std::borrow::Cow;
use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::hash::{BuildHasher, Hash};
use std::sync::{Arc, Mutex, OnceLock};

use crate::eqtb::CsBuildHasher;

use crate::host::Host;
use crate::ids::FontId;
use crate::pdf::object::{ObjectStore, PdfObjectKind};
use crate::pdf::type1subset::{SubsetProgram, decrypt_eexec, make_subset_tag};

const MAX_CACHED_DEFAULT_MAPS: usize = 8;
const MAX_CACHED_FONT_FACES: usize = 256;
const MAX_CACHED_SUBSETS: usize = 256;
pub(crate) const MAX_CACHED_DEFLATE_STREAMS: usize = 512;
pub(crate) const MAX_CACHED_DEFLATE_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const MIN_CACHED_DEFLATE_INPUT_BYTES: usize = 128;
pub(crate) const MAX_CACHED_DEFLATE_INPUT_BYTES: usize = 16 * 1024 * 1024;
pub(crate) const MAX_CACHED_PNG_ENCODED: usize = 64;
pub(crate) const MAX_CACHED_PNG_BYTES: usize = 16 * 1024 * 1024;

#[derive(Debug)]
struct BoundedCache<K, V> {
    map: HashMap<K, V>,
    order: VecDeque<K>,
    cap: usize,
}

impl<K: Eq + Hash + Clone, V: Clone> BoundedCache<K, V> {
    fn new(cap: usize) -> Self {
        BoundedCache {
            map: HashMap::new(),
            order: VecDeque::new(),
            cap,
        }
    }

    fn get(&self, key: &K) -> Option<V> {
        self.map.get(key).cloned()
    }

    fn insert(&mut self, key: K, value: V) {
        if self.cap == 0 {
            return;
        }
        if self.map.contains_key(&key) {
            self.map.insert(key, value);
            return;
        }
        while self.map.len() >= self.cap {
            if let Some(evicted) = self.order.pop_front() {
                self.map.remove(&evicted);
            } else {
                break;
            }
        }
        self.order.push_back(key.clone());
        self.map.insert(key, value);
    }
}

/// Strictly byte-bounded FIFO cache accounting for both keys (map + queue)
/// and retained value heap bytes plus per-entry container overhead.
#[derive(Debug)]
pub(crate) struct ByteBoundedCache<K, V> {
    map: HashMap<K, (V, usize)>,
    order: VecDeque<K>,
    used_bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}

impl<K: Eq + Hash + Copy, V: Clone> ByteBoundedCache<K, V> {
    pub(crate) fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
            used_bytes: 0,
            max_entries,
            max_bytes,
        }
    }

    #[inline]
    fn entry_overhead() -> usize {
        // Two copies of K (HashMap + VecDeque), V + usize slot, plus ~64B
        // HashMap bucket / Arc control-block overhead.
        2 * std::mem::size_of::<K>() + std::mem::size_of::<(V, usize)>() + 64
    }

    pub(crate) fn get(&self, key: &K) -> Option<V> {
        self.map.get(key).map(|(v, _)| v.clone())
    }

    pub(crate) fn insert(&mut self, key: K, value: V, value_heap_bytes: usize) -> bool {
        if self.max_entries == 0 || self.max_bytes == 0 {
            return false;
        }
        let Some(entry_bytes) = Self::entry_overhead().checked_add(value_heap_bytes) else {
            return false;
        };
        if entry_bytes > self.max_bytes {
            return false;
        }
        if let Some((_, old_bytes)) = self.map.get(&key) {
            let old_bytes = *old_bytes;
            // Updating an existing key: adjust byte accounting, evict other
            // entries if the new value is larger, and keep FIFO order unique.
            self.used_bytes = self.used_bytes.saturating_sub(old_bytes);
            if self.used_bytes.saturating_add(entry_bytes) > self.max_bytes {
                // Remove old entry first so FIFO eviction won't touch it.
                self.map.remove(&key);
                self.order.retain(|k| k != &key);
            } else {
                self.map.insert(key, (value, entry_bytes));
                self.used_bytes += entry_bytes;
                return true;
            }
        }
        while self.map.len() >= self.max_entries
            || self.used_bytes.saturating_add(entry_bytes) > self.max_bytes
        {
            let Some(evicted) = self.order.pop_front() else {
                break;
            };
            if let Some((_, evicted_bytes)) = self.map.remove(&evicted) {
                self.used_bytes = self.used_bytes.saturating_sub(evicted_bytes);
            }
        }
        if self.map.len() >= self.max_entries
            || self.used_bytes.saturating_add(entry_bytes) > self.max_bytes
        {
            return false;
        }
        self.order.push_back(key);
        self.map.insert(key, (value, entry_bytes));
        self.used_bytes += entry_bytes;
        true
    }

    #[cfg(test)]
    pub(crate) fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.map.len()
    }
}

/// Content-addressed key for deterministic `deflate_bytes(input, level)` output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct DeflateStreamCacheKey {
    pub(crate) sha256: [u8; 32],
    pub(crate) len: u64,
    pub(crate) level: i32,
}

/// Content-addressed key for deterministic non-copy PNG decoding + compression.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PngEncodedCacheKey {
    pub(crate) png_sha256: [u8; 32],
    pub(crate) png_len: u64,
    pub(crate) major: i32,
    pub(crate) minor: i32,
    pub(crate) hicolor: bool,
    pub(crate) apply_gamma: bool,
    pub(crate) compress_level: i32,
}

#[derive(Debug)]
pub(crate) enum CachedPngColorSpace {
    Gray,
    Rgb,
    Indexed {
        hival: u16,
        palette_payload: Arc<[u8]>,
        palette_filter: &'static str,
    },
}

/// Object-number-independent cached PDF payloads for one non-copy PNG image.
#[derive(Debug)]
pub(crate) struct CachedPngEncoded {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) bits_per_component: u8,
    pub(crate) needs_group: bool,
    pub(crate) colorspace: CachedPngColorSpace,
    pub(crate) data_payload: Arc<[u8]>,
    pub(crate) data_filter: &'static str,
    pub(crate) smask: Option<(Arc<[u8]>, &'static str)>,
}

impl CachedPngEncoded {
    pub(crate) fn heap_bytes(&self) -> usize {
        let mut bytes = self.data_payload.len();
        if let Some((smask, _)) = &self.smask {
            bytes = bytes.saturating_add(smask.len());
        }
        if let CachedPngColorSpace::Indexed { palette_payload, .. } = &self.colorspace {
            bytes = bytes.saturating_add(palette_payload.len());
        }
        bytes
    }
}

/// Stream payload captured either immediately from a shared immutable
/// `SharedStreamBody` (`Ready`) or from a `DeferredBody` after
/// `finish_with_cache` drains the `PdfWorkPool` (zero payload copies in both).
#[derive(Debug)]
pub(crate) enum PendingPngStream {
    Ready(Arc<[u8]>),
    Deferred(Arc<super::worker::DeferredBody>),
}

impl PendingPngStream {
    pub(crate) fn known_sync_bytes(&self) -> usize {
        match self {
            Self::Ready(bytes) => bytes.len(),
            Self::Deferred(_) => 0,
        }
    }

    pub(crate) fn deferred_overhead_bytes(&self) -> usize {
        match self {
            Self::Ready(_) => 0,
            Self::Deferred(_) => std::mem::size_of::<super::worker::DeferredBody>() + 64,
        }
    }

    pub(crate) fn resolve(self) -> Option<Arc<[u8]>> {
        match self {
            Self::Ready(bytes) => Some(bytes),
            Self::Deferred(body) => body.payload_arc(),
        }
    }
}

#[derive(Debug)]
pub(crate) enum PendingPngColorSpace {
    Gray,
    Rgb,
    Indexed {
        hival: u16,
        palette_stream: PendingPngStream,
        palette_filter: &'static str,
    },
}

#[derive(Debug)]
pub(crate) struct PendingPngCacheCapture {
    pub(crate) key: PngEncodedCacheKey,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) bits_per_component: u8,
    pub(crate) needs_group: bool,
    pub(crate) colorspace: PendingPngColorSpace,
    pub(crate) data_stream: PendingPngStream,
    pub(crate) data_filter: &'static str,
    pub(crate) smask: Option<(PendingPngStream, &'static str)>,
}

impl PendingPngCacheCapture {
    /// Conservative per-entry memory charge (metadata + synchronous payload
    /// bytes + deferred-handle overhead) used to strictly bound `PendingPngQueue`.
    pub(crate) fn accounted_bytes(&self) -> usize {
        let mut bytes = std::mem::size_of::<Self>() + 64;
        bytes = bytes
            .saturating_add(self.data_stream.known_sync_bytes())
            .saturating_add(self.data_stream.deferred_overhead_bytes());
        if let Some((s, _)) = &self.smask {
            bytes = bytes
                .saturating_add(s.known_sync_bytes())
                .saturating_add(s.deferred_overhead_bytes());
        }
        if let PendingPngColorSpace::Indexed { palette_stream, .. } = &self.colorspace {
            bytes = bytes
                .saturating_add(palette_stream.known_sync_bytes())
                .saturating_add(palette_stream.deferred_overhead_bytes());
        }
        bytes
    }

    pub(crate) fn resolve(self) -> Option<(PngEncodedCacheKey, Arc<CachedPngEncoded>)> {
        let data_payload = self.data_stream.resolve()?;
        let smask = match self.smask {
            Some((stream, filter)) => Some((stream.resolve()?, filter)),
            None => None,
        };
        let colorspace = match self.colorspace {
            PendingPngColorSpace::Gray => CachedPngColorSpace::Gray,
            PendingPngColorSpace::Rgb => CachedPngColorSpace::Rgb,
            PendingPngColorSpace::Indexed {
                hival,
                palette_stream,
                palette_filter,
            } => CachedPngColorSpace::Indexed {
                hival,
                palette_payload: palette_stream.resolve()?,
                palette_filter,
            },
        };
        let encoded = CachedPngEncoded {
            width: self.width,
            height: self.height,
            bits_per_component: self.bits_per_component,
            needs_group: self.needs_group,
            colorspace,
            data_payload,
            data_filter: self.data_filter,
            smask,
        };
        if !png_entry_fits_cache(encoded.heap_bytes()) {
            return None;
        }
        Some((self.key, Arc::new(encoded)))
    }
}

/// Strictly bounded per-compile queue of deferred non-copy PNG captures waiting
/// for `finish_with_cache` to drain `PdfWorkPool`. Deduplicates by
/// `PngEncodedCacheKey` and enforces both entry-count and byte caps (including
/// metadata and mixed synchronous payload bytes) with FIFO eviction.
#[derive(Debug)]
pub(crate) struct PendingPngQueue {
    entries: VecDeque<(PendingPngCacheCapture, usize)>,
    used_bytes: usize,
    max_entries: usize,
    max_bytes: usize,
}

impl Default for PendingPngQueue {
    fn default() -> Self {
        Self::new(MAX_CACHED_PNG_ENCODED, MAX_CACHED_PNG_BYTES)
    }
}

impl PendingPngQueue {
    pub(crate) fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            used_bytes: 0,
            max_entries,
            max_bytes,
        }
    }

    pub(crate) fn contains_key(&self, key: &PngEncodedCacheKey) -> bool {
        self.entries.iter().any(|(cap, _)| &cap.key == key)
    }

    pub(crate) fn push(&mut self, capture: PendingPngCacheCapture) -> bool {
        if self.max_entries == 0 || self.max_bytes == 0 {
            return false;
        }
        if self.contains_key(&capture.key) {
            return false;
        }
        let entry_bytes = capture.accounted_bytes();
        if entry_bytes > self.max_bytes {
            return false;
        }
        while self.entries.len() >= self.max_entries
            || self.used_bytes.saturating_add(entry_bytes) > self.max_bytes
        {
            let Some((_, evicted_bytes)) = self.entries.pop_front() else {
                break;
            };
            self.used_bytes = self.used_bytes.saturating_sub(evicted_bytes);
        }
        if self.entries.len() >= self.max_entries
            || self.used_bytes.saturating_add(entry_bytes) > self.max_bytes
        {
            return false;
        }
        self.entries.push_back((capture, entry_bytes));
        self.used_bytes += entry_bytes;
        true
    }

    pub(crate) fn drain_all(&mut self) -> VecDeque<PendingPngCacheCapture> {
        self.used_bytes = 0;
        std::mem::take(&mut self.entries)
            .into_iter()
            .map(|(cap, _)| cap)
            .collect()
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.used_bytes = 0;
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    #[cfg(test)]
    pub(crate) fn used_bytes(&self) -> usize {
        self.used_bytes
    }
}

#[inline]
pub(crate) fn deflate_payload_fits_cache(payload_len: usize) -> bool {
    ByteBoundedCache::<DeflateStreamCacheKey, Arc<[u8]>>::entry_overhead()
        .checked_add(payload_len)
        .is_some_and(|total| total <= MAX_CACHED_DEFLATE_BYTES)
}

#[inline]
pub(crate) fn png_entry_fits_cache(heap_bytes: usize) -> bool {
    ByteBoundedCache::<PngEncodedCacheKey, Arc<CachedPngEncoded>>::entry_overhead()
        .checked_add(heap_bytes)
        .is_some_and(|total| total <= MAX_CACHED_PNG_BYTES)
}

#[derive(Clone, Copy, Debug)]
struct RawMapLine {
    line_start: u32,
    line_len: u32,
    tfm_start: u32,
    tfm_len: u32,
}

#[derive(Clone, Debug)]
struct MaterializedMap {
    slots: Vec<MapSlot>,
    tfm_entries: HashMap<String, usize>,
    ps_entries: OnceLock<PsEntries>,
}

#[derive(Debug)]
struct ParsedDefaultMap {
    raw: Vec<u8>,
    lines: Vec<RawMapLine>,
    /// Compact 4-byte hash table mapping ASCII TFM byte slice -> index in `lines`.
    tfm_index: hashbrown::HashTable<u32>,
    /// Populated on demand only for `get()`, `replacement_slot()`, or
    /// `materialize_base_mut()`.
    materialized: OnceLock<MaterializedMap>,
    events: Vec<MapEvent>,
    changed: bool,
}

impl ParsedDefaultMap {
    #[inline]
    fn tfm_bytes(&self, slot: usize) -> &[u8] {
        let line = self.lines[slot];
        let start = line.tfm_start as usize;
        &self.raw[start..start + line.tfm_len as usize]
    }

    #[inline]
    fn lookup_tfm_slot_index(&self, tfm: &str) -> Option<usize> {
        if let Some(mat) = self.materialized.get() {
            return mat.tfm_entries.get(tfm).copied();
        }
        let key = tfm.as_bytes();
        let h = CsBuildHasher.hash_one(key);
        self.tfm_index
            .find(h, |&slot| self.tfm_bytes(slot as usize) == key)
            .map(|&slot| slot as usize)
    }

    fn parse_slot_entry(&self, slot: usize) -> MapEntry {
        if let Some(mat) = self.materialized.get() {
            return mat.slots[slot].entry.clone();
        }
        let line = self.lines[slot];
        let start = line.line_start as usize;
        let raw_line = &self.raw[start..start + line.line_len as usize];
        let mut norm = Vec::new();
        let slice = normalize_single_map_line(raw_line, &mut norm);
        let (entry, _) = parse_map_line(slice);
        entry.expect("validated lazy map line must parse")
    }

    fn materialize(&self) -> &MaterializedMap {
        self.materialized.get_or_init(|| {
            let mut slots = Vec::with_capacity(self.lines.len());
            let mut tfm_entries = HashMap::with_capacity(self.lines.len());
            let mut norm = Vec::with_capacity(256);
            for (slot_idx, line) in self.lines.iter().enumerate() {
                let start = line.line_start as usize;
                let raw_line = &self.raw[start..start + line.line_len as usize];
                let slice = normalize_single_map_line(raw_line, &mut norm);
                let (entry, _) = parse_map_line(slice);
                let entry = entry.expect("validated lazy map line must parse");
                if entry.tfm_name != "<nontfm>" {
                    tfm_entries.insert(entry.tfm_name.clone(), slot_idx);
                }
                slots.push(MapSlot {
                    entry,
                    in_use: false,
                });
            }
            MaterializedMap {
                slots,
                tfm_entries,
                ps_entries: OnceLock::new(),
            }
        })
    }

    fn from_eager(
        slots: Vec<MapSlot>,
        tfm_entries: HashMap<String, usize>,
        ps_entries: OnceLock<PsEntries>,
        events: Vec<MapEvent>,
        changed: bool,
    ) -> Self {
        let materialized = OnceLock::new();
        let _ = materialized.set(MaterializedMap {
            slots,
            tfm_entries,
            ps_entries,
        });
        Self {
            raw: Vec::new(),
            lines: Vec::new(),
            tfm_index: hashbrown::HashTable::new(),
            materialized,
            events,
            changed,
        }
    }

    /// Build a lazy index for an initial additive map file (`MapMode::DupIgnore`
    /// on empty tables) without allocating per-line `String`s or `Vec`s.
    /// Returns `Err(raw)` to fall back to the eager parser only if the input
    /// exceeds 4 GiB or contains a non-ASCII TFM key.
    fn try_from_raw(
        raw: Vec<u8>,
        suppress_dup: bool,
        file: Option<&str>,
        events: &mut Vec<MapEvent>,
    ) -> Result<Self, Vec<u8>> {
        if raw.len() >= u32::MAX as usize {
            return Err(raw);
        }
        let est = (raw.len() / 64).max(16);
        let mut lines: Vec<RawMapLine> = Vec::with_capacity(est);
        let mut tfm_index: hashbrown::HashTable<u32> = hashbrown::HashTable::with_capacity(est);
        let mut norm_buf = Vec::new();
        let mut changed = false;
        let saved_events_len = events.len();
        let mut pos = 0usize;
        while pos < raw.len() {
            let rest = &raw[pos..];
            let (line_end, next_pos) = match memchr::memchr2(b'\n', b'\r', rest) {
                Some(off) => (pos + off, pos + off + 1),
                None => (raw.len(), raw.len()),
            };
            let mut start = pos;
            while start < line_end && matches!(raw[start], b' ' | b'\t') {
                start += 1;
            }
            pos = next_pos;
            if start >= line_end || is_cfg_comment(raw[start]) {
                continue;
            }
            let raw_line = &raw[start..line_end];
            match fast_validate_map_line(raw_line) {
                FastMapLine::Valid { tfm_len } => {
                    let tfm = &raw[start..start + tfm_len];
                    let h = CsBuildHasher.hash_one(tfm);
                    match tfm_index.entry(
                        h,
                        |&slot| {
                            let l = lines[slot as usize];
                            let s = l.tfm_start as usize;
                            &raw[s..s + l.tfm_len as usize] == tfm
                        },
                        |&slot| {
                            let l = lines[slot as usize];
                            let s = l.tfm_start as usize;
                            CsBuildHasher.hash_one(&raw[s..s + l.tfm_len as usize])
                        },
                    ) {
                        hashbrown::hash_table::Entry::Occupied(_) => {
                            if !suppress_dup {
                                let tfm_str = String::from_utf8_lossy(tfm);
                                events.push(MapEvent::Warning {
                                    file: file.map(ToOwned::to_owned),
                                    message: format!(
                                        "fontmap entry for `{tfm_str}' already exists, duplicates ignored"
                                    ),
                                });
                            }
                        }
                        hashbrown::hash_table::Entry::Vacant(vac) => {
                            let slot = lines.len() as u32;
                            vac.insert(slot);
                            lines.push(RawMapLine {
                                line_start: start as u32,
                                line_len: (line_end - start) as u32,
                                tfm_start: start as u32,
                                tfm_len: tfm_len as u32,
                            });
                            changed = true;
                        }
                    }
                }
                FastMapLine::NonAsciiTfm => {
                    events.truncate(saved_events_len);
                    return Err(raw);
                }
                FastMapLine::SlowFallback => {
                    let slice = normalize_single_map_line(raw_line, &mut norm_buf);
                    let (entry, warnings) = parse_map_line(slice);
                    for warning in warnings {
                        events.push(MapEvent::Warning {
                            file: file.map(ToOwned::to_owned),
                            message: warning,
                        });
                    }
                    let Some(entry) = entry else {
                        continue;
                    };
                    if !entry.tfm_name.is_ascii() {
                        events.truncate(saved_events_len);
                        return Err(raw);
                    }
                    let mut tfm_link = false;
                    let ps_link = entry.ps_name.is_some() && can_link_ps(&entry);
                    let tfm_len = entry.tfm_name.len();
                    if entry.tfm_name != "<nontfm>" {
                        let tfm = entry.tfm_name.as_bytes();
                        let h = CsBuildHasher.hash_one(tfm);
                        match tfm_index.entry(
                            h,
                            |&slot| {
                                let l = lines[slot as usize];
                                let s = l.tfm_start as usize;
                                &raw[s..s + l.tfm_len as usize] == tfm
                            },
                            |&slot| {
                                let l = lines[slot as usize];
                                let s = l.tfm_start as usize;
                                CsBuildHasher.hash_one(&raw[s..s + l.tfm_len as usize])
                            },
                        ) {
                            hashbrown::hash_table::Entry::Occupied(_) => {
                                if !suppress_dup {
                                    events.push(MapEvent::Warning {
                                        file: file.map(ToOwned::to_owned),
                                        message: format!(
                                            "fontmap entry for `{}' already exists, duplicates ignored",
                                            entry.tfm_name
                                        ),
                                    });
                                }
                                continue;
                            }
                            hashbrown::hash_table::Entry::Vacant(vac) => {
                                let slot = lines.len() as u32;
                                vac.insert(slot);
                                tfm_link = true;
                            }
                        }
                    }
                    if tfm_link || ps_link {
                        lines.push(RawMapLine {
                            line_start: start as u32,
                            line_len: (line_end - start) as u32,
                            tfm_start: start as u32,
                            tfm_len: tfm_len as u32,
                        });
                        changed = true;
                    }
                }
            }
        }
        Ok(Self {
            raw,
            lines,
            tfm_index,
            materialized: OnceLock::new(),
            events: Vec::new(),
            changed,
        })
    }
}

enum FastMapLine {
    Valid { tfm_len: usize },
    NonAsciiTfm,
    SlowFallback,
}

/// Normalize one raw map line identically to `for_each_map_file_line` (tabs
/// become spaces, leading spaces skipped, consecutive spaces collapsed).
/// Borrows `raw_line` directly when already normalized.
#[inline]
fn normalize_single_map_line<'a>(raw_line: &'a [u8], buf: &'a mut Vec<u8>) -> &'a [u8] {
    let mut prev_space = false;
    let mut needs_norm = false;
    for (i, &b) in raw_line.iter().enumerate() {
        if b == b'\t' || (b == b' ' && (i == 0 || prev_space)) {
            needs_norm = true;
            break;
        }
        prev_space = b == b' ';
    }
    if !needs_norm {
        return raw_line;
    }
    buf.clear();
    for &byte in raw_line {
        let byte = if byte == b'\t' { b' ' } else { byte };
        if byte == b' ' && (buf.is_empty() || buf.last() == Some(&b' ')) {
            continue;
        }
        buf.push(byte);
    }
    buf.as_slice()
}

/// Byte classification for `fast_validate_map_line`:
/// bit 0 (1): whitespace (` ` or `\t`)
/// bit 1 (2): field delimiter (`<` or `"`)
/// bit 2 (4): non-ASCII (`>= 128`)
const MAP_BYTE_CLASS: [u8; 256] = {
    let mut t = [0u8; 256];
    t[b' ' as usize] = 1;
    t[b'\t' as usize] = 1;
    t[b'<' as usize] = 2;
    t[b'"' as usize] = 2;
    let mut i = 128usize;
    while i < 256 {
        t[i] = 4;
        i += 1;
    }
    t
};

/// Zero-allocation validator matching `parse_map_line` + `check_fm_entry`.
/// Returns `Valid` only when `parse_map_line` is guaranteed to yield
/// `Some(entry)` with zero warnings and an ASCII, non-`<nontfm>` TFM name.
fn fast_validate_map_line(line: &[u8]) -> FastMapLine {
    let len = line.len();
    let mut pos = 0usize;
    while pos < len {
        let cls = MAP_BYTE_CLASS[line[pos] as usize];
        if cls != 0 {
            if cls & 4 != 0 {
                return FastMapLine::NonAsciiTfm;
            }
            break;
        }
        pos += 1;
    }
    let tfm_len = pos;
    if tfm_len == 0 || (tfm_len == 8 && &line[..8] == b"<nontfm>") {
        return FastMapLine::SlowFallback;
    }
    while pos < len && MAP_BYTE_CLASS[line[pos] as usize] == 1 {
        pos += 1;
    }

    let mut has_ps = false;
    if pos < len && !line[pos].is_ascii_digit() {
        let ps_start = pos;
        while pos < len && (MAP_BYTE_CLASS[line[pos] as usize] & 3) == 0 {
            pos += 1;
        }
        has_ps = pos > ps_start;
        while pos < len && MAP_BYTE_CLASS[line[pos] as usize] == 1 {
            pos += 1;
        }
    }
    if pos < len && line[pos].is_ascii_digit() {
        let start = pos;
        while pos < len && line[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == len || (MAP_BYTE_CLASS[line[pos] as usize] & 3) != 0 {
            while pos < len && MAP_BYTE_CLASS[line[pos] as usize] == 1 {
                pos += 1;
            }
        } else {
            pos = start;
        }
    }

    let mut u = 0u8;
    let mut v = 0u8;
    let mut font_file: Option<&[u8]> = None;
    let mut has_enc = false;
    let mut included = false;
    let mut subsetted = false;
    let mut slant = 0i32;
    let mut extend = 0i32;

    while pos < len {
        match line[pos] {
            b'"' => {
                pos += 1;
                loop {
                    while pos < len && MAP_BYTE_CLASS[line[pos] as usize] == 1 {
                        pos += 1;
                    }
                    let cur = MapCursor { bytes: line, pos };
                    if let Some((value, used)) = cur.float_prefix() {
                        pos += used;
                        while pos < len && MAP_BYTE_CLASS[line[pos] as usize] == 1 {
                            pos += 1;
                        }
                        let rest = &line[pos..];
                        if rest.starts_with(b"SlantFont") {
                            slant = round_float_milli(value);
                            pos += b"SlantFont".len();
                        } else if rest.starts_with(b"ExtendFont") {
                            extend = round_float_milli(value);
                            if extend == 1000 {
                                extend = 0;
                            }
                            pos += b"ExtendFont".len();
                        } else {
                            return FastMapLine::SlowFallback;
                        }
                    } else {
                        while pos < len {
                            let c = line[pos];
                            if c == b' ' || c == b'\t' || c == b'"' {
                                break;
                            }
                            pos += 1;
                        }
                    }
                    if pos < len && MAP_BYTE_CLASS[line[pos] as usize] == 1 {
                        continue;
                    }
                    if pos < len && line[pos] == b'"' {
                        pos += 1;
                        break;
                    }
                    return FastMapLine::SlowFallback;
                }
            }
            b'P' if line[pos..].starts_with(b"PidEid=") => {
                return FastMapLine::SlowFallback;
            }
            first => {
                let mut a = 0u8;
                let mut b = 0u8;
                if first == b'<' {
                    a = b'<';
                    pos += 1;
                    if pos < len {
                        let next = line[pos];
                        if next == b'<' || next == b'[' {
                            b = next;
                            pos += 1;
                        }
                    }
                }
                let fstart = pos;
                while pos < len && (MAP_BYTE_CLASS[line[pos] as usize] & 3) == 0 {
                    pos += 1;
                }
                let field = &line[fstart..pos];
                if field.len() > 4
                    && (field[field.len() - 1] | 0x20) == b'c'
                    && field[field.len() - 4..].eq_ignore_ascii_case(b".enc")
                {
                    has_enc = true;
                    u = 0;
                    v = 0;
                } else if !field.is_empty() {
                    if a == b'<' || u == b'<' {
                        included = true;
                        if (a == b'<' && b == 0) || (a == 0 && v == 0) {
                            subsetted = true;
                        }
                    }
                    font_file = Some(field);
                    u = 0;
                    v = 0;
                } else {
                    u = a;
                    v = b;
                }
            }
        }
        while pos < len && MAP_BYTE_CLASS[line[pos] as usize] == 1 {
            pos += 1;
        }
    }

    let format = if !has_ps && font_file.is_none() {
        MapFormat::Pk
    } else {
        match font_file {
            Some(file) if matches!(file.last().map(|&c| c | 0x20), Some(b'f' | b'c')) => {
                if has_extension(file, b"ttf") || has_extension(file, b"ttc") {
                    MapFormat::TrueType
                } else if has_extension(file, b"otf") {
                    MapFormat::OpenType
                } else {
                    MapFormat::Type1
                }
            }
            _ => MapFormat::Type1,
        }
    };

    if font_file.is_some() && !included {
        return FastMapLine::SlowFallback;
    }
    if format == MapFormat::TrueType && has_enc && !subsetted {
        return FastMapLine::SlowFallback;
    }
    let t1_included = format == MapFormat::Type1 && font_file.is_some() && included;
    if (slant != 0 || extend != 0) && !t1_included {
        return FastMapLine::SlowFallback;
    }
    if slant.wrapping_abs() > 1000 || extend.wrapping_abs() > 2000 {
        return FastMapLine::SlowFallback;
    }
    if font_file.is_some() && format == MapFormat::Pk {
        return FastMapLine::SlowFallback;
    }
    if has_ps && format == MapFormat::Pk {
        return FastMapLine::SlowFallback;
    }
    FastMapLine::Valid { tfm_len }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct DefaultMapCacheKey {
    sha256: [u8; 32],
    len: usize,
    display: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct FontFaceCacheKey {
    pfb_sha256: [u8; 32],
    pfb_len: usize,
    enc_identity: Option<([u8; 32], usize)>,
    policy: FaceLoadPolicy,
    tfm_name: String,
    ps_name: Option<String>,
    font_file: Vec<u8>,
    encoding_file: Option<Vec<u8>>,
    included: bool,
    subsetted: bool,
    slant: i32,
    extend: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct SubsetCacheKey {
    pfb_sha256: [u8; 32],
    pfb_len: usize,
    all_glyphs: bool,
    tag: String,
    glyphs: Vec<Vec<u8>>,
    slant: i32,
    extend: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct PkFaceCacheKey {
    pk_sha256: [u8; 32],
    pk_len: usize,
    tfm_name: String,
    pk_resolution: u32,
    dpi: u32,
}

/// Session-scoped, bounded, content-addressed cache for pure deterministic PDF
/// font parsing and Type 1 subsetting products.
///
/// Every caller still executes fresh kpathsea lookups, file reads, observation
/// ledger recording, and admission validation before consulting this cache;
/// entries are keyed strictly by fresh-read SHA-256 + byte length plus all
/// semantic inputs.
/// Strictly byte-bounded, job-local deterministic compression and PNG payload
/// cache.  Unlike per-session font/map caches, this handle may be shared across
/// fresh rebuilds of a single document inside `PreviewRunner` because every
/// table enforces hard entry-count and heap-byte limits and stores immutable
/// `Arc`-backed payloads keyed by fresh-read SHA-256 + length + semantic inputs.
#[derive(Debug)]
pub(crate) struct PdfCompressionCache {
    deflate_streams: ByteBoundedCache<DeflateStreamCacheKey, Arc<[u8]>>,
    png_encoded: ByteBoundedCache<PngEncodedCacheKey, Arc<CachedPngEncoded>>,
    #[cfg(test)]
    deflate_hits: usize,
    #[cfg(test)]
    png_hits: usize,
}

impl Default for PdfCompressionCache {
    fn default() -> Self {
        Self {
            deflate_streams: ByteBoundedCache::new(
                MAX_CACHED_DEFLATE_STREAMS,
                MAX_CACHED_DEFLATE_BYTES,
            ),
            png_encoded: ByteBoundedCache::new(MAX_CACHED_PNG_ENCODED, MAX_CACHED_PNG_BYTES),
            #[cfg(test)]
            deflate_hits: 0,
            #[cfg(test)]
            png_hits: 0,
        }
    }
}

impl PdfCompressionCache {
    pub(crate) fn new_handle() -> PdfCompressionCacheHandle {
        Arc::new(Mutex::new(Self::default()))
    }

    pub(crate) fn get_deflate_stream(&mut self, key: &DeflateStreamCacheKey) -> Option<Arc<[u8]>> {
        let found = self.deflate_streams.get(key);
        #[cfg(test)]
        if found.is_some() {
            self.deflate_hits += 1;
        }
        found
    }

    pub(crate) fn insert_deflate_stream(
        &mut self,
        key: DeflateStreamCacheKey,
        compressed: Arc<[u8]>,
    ) {
        let heap = compressed.len();
        self.deflate_streams.insert(key, compressed, heap);
    }

    pub(crate) fn get_png_encoded(
        &mut self,
        key: &PngEncodedCacheKey,
    ) -> Option<Arc<CachedPngEncoded>> {
        let found = self.png_encoded.get(key);
        #[cfg(test)]
        if found.is_some() {
            self.png_hits += 1;
        }
        found
    }

    pub(crate) fn insert_png_encoded(
        &mut self,
        key: PngEncodedCacheKey,
        encoded: Arc<CachedPngEncoded>,
    ) {
        let heap = encoded.heap_bytes();
        self.png_encoded.insert(key, encoded, heap);
    }

    #[cfg(test)]
    pub(crate) fn stats(&self) -> (usize, usize, usize, usize) {
        (
            self.deflate_hits,
            self.png_hits,
            self.deflate_streams.used_bytes(),
            self.png_encoded.used_bytes(),
        )
    }
}

pub(crate) type PdfCompressionCacheHandle = Arc<Mutex<PdfCompressionCache>>;

#[derive(Debug)]
pub(crate) struct PdfResourceCache {
    default_maps: BoundedCache<DefaultMapCacheKey, Arc<ParsedDefaultMap>>,
    faces: BoundedCache<FontFaceCacheKey, Arc<FontFace>>,
    pk_faces: BoundedCache<PkFaceCacheKey, Arc<FontFace>>,
    subsets: BoundedCache<SubsetCacheKey, Arc<SubsetProgram>>,
    compression: PdfCompressionCacheHandle,
    #[cfg(test)]
    map_hits: usize,
    #[cfg(test)]
    face_hits: usize,
    #[cfg(test)]
    subset_hits: usize,
}

impl Default for PdfResourceCache {
    fn default() -> Self {
        Self::with_compression(PdfCompressionCache::new_handle())
    }
}

impl PdfResourceCache {
    fn with_compression(compression: PdfCompressionCacheHandle) -> Self {
        PdfResourceCache {
            default_maps: BoundedCache::new(MAX_CACHED_DEFAULT_MAPS),
            faces: BoundedCache::new(MAX_CACHED_FONT_FACES),
            pk_faces: BoundedCache::new(MAX_CACHED_FONT_FACES),
            subsets: BoundedCache::new(MAX_CACHED_SUBSETS),
            compression,
            #[cfg(test)]
            map_hits: 0,
            #[cfg(test)]
            face_hits: 0,
            #[cfg(test)]
            subset_hits: 0,
        }
    }

    pub(crate) fn new_handle() -> PdfResourceCacheHandle {
        Arc::new(Mutex::new(PdfResourceCache::default()))
    }

    /// Create a fresh per-session `PdfResourceCache` (empty maps/faces/PK/subsets)
    /// backed by a shared strictly byte-bounded `PdfCompressionCacheHandle`.
    pub(crate) fn new_handle_with_compression(
        compression: PdfCompressionCacheHandle,
    ) -> PdfResourceCacheHandle {
        Arc::new(Mutex::new(Self::with_compression(compression)))
    }

    pub(crate) fn compression_handle(&self) -> PdfCompressionCacheHandle {
        Arc::clone(&self.compression)
    }

    pub(crate) fn get_png_encoded(
        &mut self,
        key: &PngEncodedCacheKey,
    ) -> Option<Arc<CachedPngEncoded>> {
        self.compression
            .lock()
            .ok()
            .and_then(|mut c| c.get_png_encoded(key))
    }

    pub(crate) fn insert_png_encoded(
        &mut self,
        key: PngEncodedCacheKey,
        encoded: Arc<CachedPngEncoded>,
    ) {
        if let Ok(mut c) = self.compression.lock() {
            c.insert_png_encoded(key, encoded);
        }
    }

    #[cfg(test)]
    pub(crate) fn hit_counts(&self) -> (usize, usize, usize) {
        (self.map_hits, self.face_hits, self.subset_hits)
    }

    #[cfg(test)]
    pub(crate) fn compression_cache_stats(&self) -> (usize, usize, usize, usize) {
        self.compression
            .lock()
            .ok()
            .map(|c| c.stats())
            .unwrap_or((0, 0, 0, 0))
    }
}

pub(crate) type PdfResourceCacheHandle = Arc<Mutex<PdfResourceCache>>;

/// Source `fm_entry` font format (`mapfile.c:554-569`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapFormat {
    Type1,
    TrueType,
    OpenType,
    Pk,
}

/// One scanned `pdftex.map` line (`fm_entry`).  Fields keep the source
/// parser's notion: a missing `ps_name`/font file is `None`, and a source
/// line that this backend cannot embed keeps `unsupported` until that exact
/// TFM is selected.  Line syntax errors are rejected while scanning.
#[derive(Clone, Debug)]
pub struct MapEntry {
    pub tfm_name: String,
    pub ps_name: Option<String>,
    /// `<fontfile` token bytes, e.g. `cmr10.pfb` (`fm->ff_name`).
    /// Source map fields are C byte strings, not UTF-8; keep the exact bytes
    /// used for lookup and for the program/descriptor cache identity.
    pub font_file: Option<Vec<u8>>,
    /// `.enc` file bytes from a `ReEncodeFont` map line, if any.
    pub encoding_file: Option<Vec<u8>>,
    /// Source map embedding flags (`mapfile.c:526-546`): `<` includes and
    /// subsets, `<<`/`<[` includes the whole program.
    pub included: bool,
    pub subsetted: bool,
    pub slant: i32,
    pub extend: i32,
    pub format: MapFormat,
    /// Source-valid entry whose embedding policy this backend does not
    /// implement.  It remains in the map database (so source duplicate,
    /// replace and delete semantics still apply) but fails at first use.
    pub unsupported: Option<String>,
}

impl MapEntry {
    pub fn ps_name(&self) -> &str {
        self.ps_name.as_deref().unwrap_or("")
    }

    pub fn font_file(&self) -> &[u8] {
        self.font_file.as_deref().unwrap_or(b"")
    }

    /// Lossy text for diagnostics only.  Never use this for a file lookup or
    /// a cache key.
    pub fn font_file_display(&self) -> String {
        display_bytes(self.font_file())
    }

    pub fn program_key(&self) -> FontProgramKey {
        FontProgramKey {
            font_file: self.font_file().to_vec(),
        }
    }

    pub fn descriptor_key(&self) -> FontDescriptorKey {
        FontDescriptorKey {
            program: self.program_key(),
            slant: self.slant,
            extend: self.extend,
        }
    }
}

fn display_bytes(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Source identity of a font program: the exact `<fontfile` token
/// (`fm->ff_name`).  Pinned `mapfile.c`'s `ff_tree` and `writefont.c`'s
/// `comp_fd_entry` compare this string, not the PostScript name or the
/// resolved kpathsea path.  Two map aliases that spell the same file
/// differently are distinct source programs; two map entries that repeat
/// the same token share it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FontProgramKey {
    pub font_file: Vec<u8>,
}

/// Source `fd_tree` key (`comp_fd_entry`): font file plus slant/extend.
/// Distinct `SlantFont`/`ExtendFont` transforms of the same `.pfb` therefore
/// always get separate descriptors, subset tags, and transformed font programs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FontDescriptorKey {
    pub program: FontProgramKey,
    pub slant: i32,
    pub extend: i32,
}

/// One `fm_entry` in the runtime map database.  `in_use` is the `fmlookup`
/// pin that makes later `=`/`-` operations refuse to replace or delete it.
#[derive(Clone, Debug)]
struct MapSlot {
    entry: MapEntry,
    in_use: bool,
}

type PsEntries = HashMap<(String, i32, i32), usize>;

/// Only included Type 1 programs can be selected for PostScript replacement.
fn can_link_ps(entry: &MapEntry) -> bool {
    entry.format == MapFormat::Type1 && entry.font_file.is_some() && entry.included
}

/// Build the replacement index for an initial additive map. TFM duplicates
/// were already rejected. The first eligible slot for each PS key wins.
fn index_ps_entries(slots: &[MapSlot]) -> PsEntries {
    let mut entries = HashMap::new();
    for (index, slot) in slots.iter().enumerate() {
        let entry = &slot.entry;
        if can_link_ps(entry) {
            if let Some(name) = &entry.ps_name {
                entries
                    .entry((name.clone(), entry.slant, entry.extend))
                    .or_insert(index);
            }
        }
    }
    entries
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapMode {
    DupIgnore,
    Replace,
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MapEvent {
    BeginFile(String),
    EndFile,
    Warning {
        file: Option<String>,
        message: String,
    },
}

/// Runtime map database (`tfm_tree`/`ps_tree`).  The default `pdftex.map`
/// is read lazily on the first lookup or modifier map operation; a bare
/// (unmodified) `\pdfmapfile`/`\pdfmapline` blocks that read
/// (`mapfile.c:849-866`, manual §pdfmapfile).
#[derive(Clone, Debug)]
pub struct FontMap {
    /// Immutable shared base parsed from the default `pdftex.map`.
    /// When `Some`, `slots`, `tfm_entries`, and `ps_entries` are empty and
    /// `base_in_use` tracks per-attempt `in_use` pins until the first
    /// `\pdfmapfile`/`\pdfmapline` mutation materializes private storage.
    base: Option<Arc<ParsedDefaultMap>>,
    base_in_use: HashSet<usize>,
    slots: Vec<MapSlot>,
    tfm_entries: HashMap<String, usize>,
    /// Source `ps_tree`: exact `(ps_name, slant, extend)`. Built on first
    /// replacement lookup or mutation affecting PostScript links.
    ps_entries: OnceLock<PsEntries>,
    default_pending: bool,
}

impl Default for FontMap {
    fn default() -> Self {
        FontMap {
            base: None,
            base_in_use: HashSet::new(),
            slots: Vec::new(),
            tfm_entries: HashMap::new(),
            ps_entries: OnceLock::new(),
            default_pending: true,
        }
    }
}

impl FontMap {
    fn is_empty_tables(&self) -> bool {
        self.base.is_none()
            && self.base_in_use.is_empty()
            && self.slots.is_empty()
            && self.tfm_entries.is_empty()
            && self.ps_entries.get().is_none_or(HashMap::is_empty)
    }

    fn materialize_base_mut(&mut self) {
        if let Some(base) = self.base.take() {
            let mat = base.materialize();
            self.slots = mat.slots.clone();
            self.tfm_entries = mat.tfm_entries.clone();
            self.ps_entries = mat.ps_entries.clone();
            for slot in self.base_in_use.drain() {
                self.slots[slot].in_use = true;
            }
        }
    }

    /// Read-only lookup used by diagnostics/tests.
    pub fn get(&self, tfm: &str) -> Option<&MapEntry> {
        if let Some(base) = &self.base {
            let slot = base.lookup_tfm_slot_index(tfm)?;
            return Some(&base.materialize().slots[slot].entry);
        }
        self.tfm_entries
            .get(tfm)
            .map(|&slot| &self.slots[slot].entry)
    }

    /// `fmlookup` (`mapfile.c:641-656`): exact TFM lookup, marking the
    /// entry `in_use`.  A later `=`/`-` operation refuses to touch it.
    fn lookup_tfm_slot(&mut self, tfm: &str) -> Option<(usize, MapEntry)> {
        if let Some(base) = &self.base {
            let slot = base.lookup_tfm_slot_index(tfm)?;
            self.base_in_use.insert(slot);
            return Some((slot, base.parse_slot_entry(slot)));
        }
        let slot = *self.tfm_entries.get(tfm)?;
        self.slots[slot].in_use = true;
        Some((slot, self.slots[slot].entry.clone()))
    }

    #[cfg(test)]
    fn lookup_tfm(&mut self, tfm: &str) -> Option<MapEntry> {
        self.lookup_tfm_slot(tfm).map(|(_, entry)| entry)
    }

    pub fn error_for(&self, tfm: &str) -> Option<&str> {
        self.get(tfm).and_then(|entry| entry.unsupported.as_deref())
    }

    /// `lookup_fontmap(ps_name)` selects a Type 1 map entry by PostScript
    /// name, independent of the TFM key.  Map lines with transformations or
    /// non-Type1 formats are absent from this table, as in the source
    /// `ps_tree`.  The selected entry is pinned: observed source behavior
    /// refuses a later `=`/`-` for a map entry already used by an embedded
    /// font replacement.
    pub fn replacement_entry(&self, ps_name: &str) -> Option<&MapEntry> {
        let (slots, index) = self.replacement_slot(ps_name)?;
        Some(&slots[index].entry)
    }

    fn replacement_slot(&self, ps_name: &str) -> Option<(&[MapSlot], usize)> {
        let (slots, index) = match &self.base {
            Some(base) => {
                let mat = base.materialize();
                (&mat.slots, &mat.ps_entries)
            }
            None => (&self.slots, &self.ps_entries),
        };
        let (name, slant, extend) = split_ps_transform(ps_name);
        let slot = *index.get_or_init(|| index_ps_entries(slots)).get(&(
            name.to_string(),
            slant,
            extend,
        ))?;
        Some((slots, slot))
    }

    fn lookup_replacement(&mut self, ps_name: &str) -> Option<MapEntry> {
        let (slots, slot) = self.replacement_slot(ps_name)?;
        let entry = slots[slot].entry.clone();
        if self.base.is_some() {
            self.base_in_use.insert(slot);
        } else {
            self.slots[slot].in_use = true;
        }
        Some(entry)
    }

    #[cfg(test)]
    fn do_entry(
        &mut self,
        entry: MapEntry,
        mode: MapMode,
        suppress_dup: bool,
        file: Option<&str>,
        events: &mut Vec<MapEvent>,
    ) -> bool {
        self.apply_entry(entry, mode, suppress_dup, file, events, false)
    }

    /// `avl_do_entry` (`mapfile.c:180-239`). Returns whether a link changed.
    /// The initial additive file can collect PS candidates in slot order.
    fn apply_entry(
        &mut self,
        entry: MapEntry,
        mode: MapMode,
        suppress_dup: bool,
        file: Option<&str>,
        events: &mut Vec<MapEvent>,
        defer_ps: bool,
    ) -> bool {
        self.materialize_base_mut();
        let slot = self.slots.len();
        let mut changed = false;
        let mut tfm_link = false;
        let mut ps_link = false;

        if entry.tfm_name != "<nontfm>" {
            match self.tfm_entries.entry(entry.tfm_name.clone()) {
                Entry::Vacant(vacant) => {
                    if mode != MapMode::Delete {
                        vacant.insert(slot);
                        tfm_link = true;
                    }
                }
                Entry::Occupied(mut occupied) => {
                    let old = &self.slots[*occupied.get()];
                    let tfm_name = &entry.tfm_name;
                    if mode == MapMode::DupIgnore {
                        if !suppress_dup {
                            events.push(MapEvent::Warning {
                                file: file.map(ToOwned::to_owned),
                                message: format!(
                                    "fontmap entry for `{tfm_name}' already exists, duplicates ignored"
                                ),
                            });
                        }
                        return false;
                    }
                    if old.in_use {
                        events.push(MapEvent::Warning {
                            file: file.map(ToOwned::to_owned),
                            message: format!(
                                "fontmap entry for `{tfm_name}' has been used, replace/delete not allowed"
                            ),
                        });
                        return false;
                    }
                    changed = true;
                    if mode == MapMode::Delete {
                        occupied.remove();
                    } else {
                        occupied.insert(slot);
                        tfm_link = true;
                    }
                }
            }
        }

        if let Some(name) = &entry.ps_name {
            let add_ps = mode != MapMode::Delete && can_link_ps(&entry);
            if defer_ps {
                ps_link = add_ps;
            } else {
                self.ps_entries
                    .get_or_init(|| index_ps_entries(&self.slots));
                let entries = self.ps_entries.get_mut().expect("initialized above");
                match entries.entry((name.clone(), entry.slant, entry.extend)) {
                    Entry::Vacant(vacant) => {
                        if add_ps {
                            vacant.insert(slot);
                            ps_link = true;
                        }
                    }
                    Entry::Occupied(mut occupied) => {
                        let old = &self.slots[*occupied.get()];
                        if mode != MapMode::DupIgnore && !old.in_use {
                            changed = true;
                            if add_ps {
                                occupied.insert(slot);
                                ps_link = true;
                            } else {
                                occupied.remove();
                            }
                        }
                    }
                }
            }
        }

        if tfm_link || ps_link {
            self.slots.push(MapSlot {
                entry,
                in_use: false,
            });
            changed = true;
        }
        changed
    }

    fn process_line(
        &mut self,
        line: &[u8],
        mode: MapMode,
        suppress_dup: bool,
        file: Option<&str>,
        events: &mut Vec<MapEvent>,
        defer_ps: bool,
    ) -> bool {
        let (entry, warnings) = parse_map_line(line);
        for warning in warnings {
            events.push(MapEvent::Warning {
                file: file.map(ToOwned::to_owned),
                message: warning,
            });
        }
        match entry {
            Some(entry) => self.apply_entry(entry, mode, suppress_dup, file, events, defer_ps),
            None => false,
        }
    }

    fn process_file_lines(
        &mut self,
        data: &[u8],
        mode: MapMode,
        suppress_dup: bool,
        file: Option<&str>,
        events: &mut Vec<MapEvent>,
    ) -> bool {
        let defer_ps =
            mode == MapMode::DupIgnore && self.is_empty_tables() && self.ps_entries.get().is_none();
        let mut changed = false;
        for_each_map_file_line(data, |line| {
            changed |= self.process_line(line, mode, suppress_dup, file, events, defer_ps);
        });
        changed
    }

    fn process_file_in(
        &mut self,
        mut host: Option<&mut Host>,
        name: &[u8],
        mode: MapMode,
        suppress_dup: bool,
        events: &mut Vec<MapEvent>,
    ) -> bool {
        let found = match host.as_deref_mut() {
            Some(host) => host.find_file_bytes_io(name, pdflatex_rs_kpse::Format::Map),
            None => Host::find_file_bytes(name, pdflatex_rs_kpse::Format::Map),
        };
        let Some((path, _display)) = found else {
            events.push(MapEvent::Warning {
                file: Some(display_bytes(name)),
                message: "cannot open font map file".to_string(),
            });
            return false;
        };
        let data = match host.as_deref_mut() {
            Some(host) => host.read_file_io(&path, crate::session::ReadMode::Whole),
            None => Host::read_file(&path),
        };
        let Some(data) = data else {
            events.push(MapEvent::Warning {
                file: Some(display_bytes(name)),
                message: "cannot open font map file".to_string(),
            });
            return false;
        };
        // `fm_read_info` leaves `cur_file_name` pointing at the opened
        // path, including a kpathsea-added `.map` suffix.
        let path_text = path.to_string_lossy();
        let display = path_text
            .strip_prefix("./")
            .unwrap_or(&path_text)
            .to_string();
        events.push(MapEvent::BeginFile(display.clone()));
        let changed = if mode == MapMode::DupIgnore
            && self.is_empty_tables()
            && self.ps_entries.get().is_none()
        {
            match ParsedDefaultMap::try_from_raw(data, suppress_dup, Some(&display), events) {
                Ok(parsed) => {
                    let changed = parsed.changed;
                    self.base = Some(Arc::new(parsed));
                    changed
                }
                Err(data) => {
                    self.process_file_lines(&data, mode, suppress_dup, Some(&display), events)
                }
            }
        } else {
            self.process_file_lines(&data, mode, suppress_dup, Some(&display), events)
        };
        events.push(MapEvent::EndFile);
        changed
    }
}

/// Read the default map once (`fm_read_info` via `pdf_init_map_file`).  A
/// missing default file is a warning, not a fatal error; the following font
/// lookup is what fails visibly.
fn ensure_default_map(map: &mut FontMap, events: &mut Vec<MapEvent>) -> bool {
    ensure_default_map_in(None, map, events)
}

fn ensure_default_map_in(
    mut host: Option<&mut Host>,
    map: &mut FontMap,
    events: &mut Vec<MapEvent>,
) -> bool {
    if !map.default_pending {
        return false;
    }
    map.default_pending = false;
    let resource_cache = host
        .as_deref()
        .and_then(|host| host.pdf_resource_cache().cloned());
    if let (Some(cache_handle), true) = (resource_cache, map.is_empty_tables()) {
        let found = match host.as_deref_mut() {
            Some(host) => host.find_file_bytes_io(b"pdftex.map", pdflatex_rs_kpse::Format::Map),
            None => Host::find_file_bytes(b"pdftex.map", pdflatex_rs_kpse::Format::Map),
        };
        let Some((path, _display)) = found else {
            events.push(MapEvent::Warning {
                file: Some("pdftex.map".to_string()),
                message: "cannot open font map file".to_string(),
            });
            return false;
        };
        let read = match host.as_deref_mut() {
            Some(host) => host.read_file_io_with_sha256(&path, crate::session::ReadMode::Whole),
            None => Host::read_file(&path).map(|data| (data, None)),
        };
        let Some((data, observed_sha256)) = read else {
            events.push(MapEvent::Warning {
                file: Some("pdftex.map".to_string()),
                message: "cannot open font map file".to_string(),
            });
            return false;
        };
        let path_text = path.to_string_lossy();
        let display = path_text
            .strip_prefix("./")
            .unwrap_or(&path_text)
            .to_string();
        let sha256 = observed_sha256.unwrap_or_else(|| crate::checkpoint::sha256(&data));
        let key = DefaultMapCacheKey {
            sha256,
            len: data.len(),
            display: display.clone(),
        };
        let cached = cache_handle.lock().ok().and_then(|mut cache| {
            let hit = cache.default_maps.get(&key);
            #[cfg(test)]
            if hit.is_some() {
                cache.map_hits += 1;
            }
            hit
        });
        let parsed = if let Some(parsed) = cached {
            parsed
        } else {
            let mut map_events = Vec::new();
            map_events.push(MapEvent::BeginFile(display.clone()));
            let parsed = match ParsedDefaultMap::try_from_raw(
                data,
                false,
                Some(&display),
                &mut map_events,
            ) {
                Ok(mut parsed) => {
                    map_events.push(MapEvent::EndFile);
                    parsed.events = map_events;
                    Arc::new(parsed)
                }
                Err(data) => {
                    let mut fresh = FontMap {
                        default_pending: false,
                        ..FontMap::default()
                    };
                    let changed = fresh.process_file_lines(
                        &data,
                        MapMode::DupIgnore,
                        false,
                        Some(&display),
                        &mut map_events,
                    );
                    map_events.push(MapEvent::EndFile);
                    Arc::new(ParsedDefaultMap::from_eager(
                        fresh.slots,
                        fresh.tfm_entries,
                        fresh.ps_entries,
                        map_events,
                        changed,
                    ))
                }
            };
            if let Ok(mut cache) = cache_handle.lock() {
                cache.default_maps.insert(key, Arc::clone(&parsed));
            }
            parsed
        };
        events.extend(parsed.events.iter().cloned());
        let changed = parsed.changed;
        map.base = Some(parsed);
        return changed;
    }
    map.process_file_in(
        host.as_deref_mut(),
        b"pdftex.map",
        MapMode::DupIgnore,
        false,
        events,
    )
}

/// Source `append_char_to_buf` normalization for MAPFILE lines: tab becomes
/// a space, CR/EOF/newline ends the line, and consecutive spaces collapse.
fn for_each_map_file_line(data: &[u8], mut visit: impl FnMut(&[u8])) {
    let mut line = Vec::new();
    for &byte in data {
        if byte == b'\r' || byte == b'\n' {
            visit(&line);
            line.clear();
            continue;
        }
        let byte = if byte == b'\t' { b' ' } else { byte };
        if byte == b' ' && line.is_empty() {
            continue;
        }
        if byte == b' ' && line.last() == Some(&b' ') {
            continue;
        }
        line.push(byte);
    }
    if !line.is_empty() {
        visit(&line);
    }
}

/// `lookup_fontmap` name transformation: strip a six-letter subset tag, then
/// the optional `-Slant_<slant>`/`-Extend_<extend>` suffix (`mapfile.c:690-745`).
fn split_ps_transform(ps_name: &str) -> (&str, i32, i32) {
    let base = strip_subset_tag(ps_name);
    if let Some(i) = base.find("-Slant_") {
        let rest = &base[i + "-Slant_".len()..];
        if let Some((slant, used)) = parse_signed_decimal_prefix(rest) {
            let after = &rest[used..];
            if after.is_empty() {
                return (&base[..i], slant, 0);
            }
            if let Some(j) = after.find("-Extend_") {
                let rest = &after[j + "-Extend_".len()..];
                if let Some((extend, used)) = parse_signed_decimal_prefix(rest) {
                    if used == rest.len() {
                        return (&base[..i], slant, extend);
                    }
                }
            }
        }
    } else if let Some(i) = base.find("-Extend_") {
        let rest = &base[i + "-Extend_".len()..];
        if let Some((extend, used)) = parse_signed_decimal_prefix(rest) {
            if used == rest.len() {
                return (&base[..i], 0, extend);
            }
        }
    }
    (base, 0, 0)
}

/// `strtol` prefix used by the `-Slant_`/`-Extend_` suffix parser.
fn parse_signed_decimal_prefix(bytes: &str) -> Option<(i32, usize)> {
    let bytes = bytes.as_bytes();
    let mut i = 0;
    if matches!(bytes.first(), Some(b'+') | Some(b'-')) {
        i += 1;
    }
    let start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    std::str::from_utf8(&bytes[..i])
        .ok()?
        .parse()
        .ok()
        .map(|v| (v, i))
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

/// Which source loader contract builds this face.
///
/// Native TFM faces come through `create_fontdictionary`, which resolves the
/// map entry's `encname` through `fe_tree` only for a reencoded entry and
/// fails visibly when that `.enc` is missing.  Embedded-PDF replacement faces
/// come through `lookup_fontmap` + `epdf_create_fontdescriptor`: the source
/// routine validates only the program file, never opens `fm->encname`, and
/// `addEncoding(gfont)` takes the encoding from the imported font dictionary.
/// The replacement loader must therefore not demand the unrelated native
/// map `.enc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum FaceLoadPolicy {
    Native,
    EmbeddedReplacement,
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
    /// Decrypted Private dictionary, including eexec padding, retained for
    /// subsets so font finalization can reuse the descriptor scan's input.
    private: Vec<u8>,
    /// Fresh-read SHA-256 and raw byte length of the source PFB bytes when
    /// loaded under a session resource cache, used to key pure subset caching.
    pub(crate) pfb_identity: Option<([u8; 32], usize)>,
    pub len1: u32,
    pub len2: u32,
    pub len3: u32,
    /// Effective glyph name per code; `None` is `.notdef`.  For a native
    /// face this is the map `.enc` vector when the entry re-encodes, else the
    /// program's builtin encoding.  An embedded-PDF replacement has no native
    /// re-encoding: its source encoding is carried by `sourcefont`, and this
    /// field is the program's real builtin `/Encoding` used by subsetting.
    pub encoding: [Option<Vec<u8>>; 256],
    /// The program's own encoding, used to rewrite the embedded
    /// `/Encoding` when subsetting; independent of a map `.enc`.
    pub builtin_encoding: [Option<Vec<u8>>; 256],
    pub builtin_is_standard: bool,
    /// `.enc` name bytes from the map line, used for the CMap name.
    pub enc_file: Option<Vec<u8>>,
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
    /// Validated pre-generated PK bitmap program when embedded as PDF Type 3
    /// (`writet3.c`); `None` for all Type 1 faces.
    pub pk: Option<Arc<super::pk::PkFont>>,
}

impl FontFace {
    #[inline]
    pub fn is_pk(&self) -> bool {
        self.pk.is_some()
    }
}

/// Runtime face cache.  Not serialized; rebuilt from persistent fonts.
#[derive(Default, Clone)]
pub struct FontCache {
    map: FontMap,
    faces: HashMap<FontId, Arc<FontFace>>,
    /// Already-loaded native faces keyed by their pinned `FontMap` slot index.
    /// Once `lookup_tfm_slot` marks a slot `in_use`, no later `=`/`-` map
    /// operation may replace or delete it, and the first `FontId` on that slot
    /// already performed the `Host` lookup and read of its `.pfb`/`.enc` files.
    faces_by_slot: HashMap<usize, Arc<FontFace>>,
    /// Embedded-PDF replacement faces keyed by source BaseFont without a
    /// subset tag.  Shared across every inclusion and page selection.  Any
    /// map database change clears this cache: source `lookup_fontmap` runs
    /// again for each newly included source font.
    replacement_faces: HashMap<String, Option<Arc<FontFace>>>,
    /// Source `fd_tree`: descriptor state keyed by font file plus
    /// slant/extend, shared across embedded-PDF replacement and native Type 1
    /// fonts.  Never keyed by the PostScript name alone: distinct files may
    /// legitimately carry the same FontName.
    descriptors: HashMap<FontDescriptorKey, DescriptorState>,
    /// Subset tags already used in this document (`make_subset_tag`'s
    /// process-global collision table).
    used_tags: HashSet<String>,
    warnings: Vec<FontWarning>,
    /// Default-map read events deferred until the VM can print them at the
    /// first face/replacement lookup.
    map_events: Vec<MapEvent>,
}

#[derive(Clone, Debug)]
pub struct FontWarning {
    pub file: Option<String>,
    pub message: String,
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
    Tfm {
        info: crate::fonts::FontInfo,
        x_height: i32,
    },
    Imported {
        source_stem_v: i32,
    },
}

#[derive(Clone)]
pub struct DescriptorState {
    pub face: Arc<FontFace>,
    pub style: DescriptorStyle,
    pub objects: SharedFontObjects,
    /// Source `gl_tree`: top-level used encoding names (before seac closure).
    pub glyphs: BTreeSet<Vec<u8>>,
    /// Source `fd->all_glyphs`: imported font without a source `/CharSet`.
    pub all_glyphs: bool,
    /// Merged subsetting flag (`true` only while every user of this descriptor
    /// is `<` subsetted; any `<<` full user turns off subsetting for the shared
    /// descriptor, matching pdfTeX `fd_tree`).
    pub subsetted: bool,
    pub tag: Option<String>,
    pub charset: BTreeSet<Vec<u8>>,
}

/// The experimental checkpoint profile records a closed lookup contract
/// instead of pretending the source hash covers fonts and map files.
/// Rendering the first page after resume re-runs the same lookups; every key
/// the supported continuation may request is captured here, including absent
/// virtual-font probes (recorded as negative dependencies).
pub(crate) fn checkpoint_font_dependencies(
    fonts: &[crate::fonts::FontInfo],
) -> Vec<(crate::checkpoint::DependencyKind, Vec<u8>)> {
    use crate::checkpoint::DependencyKind::*;

    let mut out = vec![(FontMap, b"pdftex.map".to_vec())];
    let mut map = crate::pdf::font::FontMap::default();
    let mut events = Vec::new();
    ensure_default_map(&mut map, &mut events);
    for info in fonts.iter().skip(1) {
        out.push((Tfm, format!("{}{}.tfm", info.area, info.name).into_bytes()));
        // `ensure_vf_kind` probes this exact key at the first shipout even
        // when no virtual font exists, so absence is part of the contract.
        out.push((VirtualFont, format!("{}.vf", info.name).into_bytes()));
        let Some(entry) = map.get(&info.name) else {
            continue;
        };
        if let Some(file) = &entry.font_file {
            out.push((Type1Font, file.clone()));
        }
        if let Some(enc) = &entry.encoding_file {
            out.push((Encoding, enc.clone()));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    out.dedup();
    out
}

impl FontCache {
    /// True only before the default map read and any face/descriptor work.
    /// All of this is runtime-only; the initial checkpoint profile asserts
    /// the default instead of pretending `FormatState` captured it.
    pub(crate) fn is_pristine(&self) -> bool {
        self.map.default_pending
            && self.map.is_empty_tables()
            && self.faces.is_empty()
            && self.faces_by_slot.is_empty()
            && self.replacement_faces.is_empty()
            && self.descriptors.is_empty()
            && self.used_tags.is_empty()
            && self.warnings.is_empty()
            && self.map_events.is_empty()
    }

    /// True when no shared font descriptors or subset tags have been
    /// registered yet (e.g. no imported PDF font replacement occurred).
    pub(crate) fn has_no_finalization_state(&self) -> bool {
        self.descriptors.is_empty() && self.used_tags.is_empty()
    }

    /// Clone only the descriptor and subset-tag tables mutated during PDF
    /// document finalization, skipping the parsed font map (`pdftex.map`),
    /// face lookup caches, warnings and map events that finalization never
    /// reads.
    pub(crate) fn clone_for_finalization(&self) -> FontCache {
        FontCache {
            map: FontMap::default(),
            faces: HashMap::new(),
            faces_by_slot: HashMap::new(),
            replacement_faces: HashMap::new(),
            descriptors: self.descriptors.clone(),
            used_tags: self.used_tags.clone(),
            warnings: Vec::new(),
            map_events: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn cached_slot_dependencies(
        &self,
    ) -> Vec<(String, Option<Vec<u8>>, Option<Vec<u8>>)> {
        let slots: &[MapSlot] = match &self.map.base {
            Some(base) => &base.materialize().slots,
            None => &self.map.slots,
        };
        self.faces_by_slot
            .keys()
            .map(|&slot| {
                let entry = &slots[slot].entry;
                (
                    entry.tfm_name.clone(),
                    entry.font_file.clone(),
                    entry.encoding_file.clone(),
                )
            })
            .collect()
    }

    pub fn is_pk_font(&self, id: FontId) -> bool {
        self.faces.get(&id).is_some_and(|face| face.is_pk())
    }

    /// Resolve and cache the face for one VM font record.  The map lookup is
    /// pinned to this font id: a later map mutation cannot change a face that
    /// has already been used, but a newly loaded font record performs a fresh
    /// `fmlookup` exactly like source `pdffontmap`.
    pub fn face(
        &mut self,
        id: FontId,
        info: &crate::fonts::FontInfo,
    ) -> Result<Arc<FontFace>, FontError> {
        self.face_in(None, id, info, 72)
    }

    pub(crate) fn face_io(
        &mut self,
        host: &mut Host,
        id: FontId,
        info: &crate::fonts::FontInfo,
    ) -> Result<Arc<FontFace>, FontError> {
        self.face_in(Some(host), id, info, 72)
    }

    pub(crate) fn face_io_with_pk(
        &mut self,
        host: &mut Host,
        id: FontId,
        info: &crate::fonts::FontInfo,
        pk_resolution: u32,
    ) -> Result<Arc<FontFace>, FontError> {
        self.face_in(Some(host), id, info, pk_resolution)
    }

    fn face_in(
        &mut self,
        mut host: Option<&mut Host>,
        id: FontId,
        info: &crate::fonts::FontInfo,
        pk_resolution: u32,
    ) -> Result<Arc<FontFace>, FontError> {
        if let Some(face) = self.faces.get(&id) {
            return Ok(face.clone());
        }
        self.ensure_default_loaded(host.as_deref_mut());
        let Some((slot, entry)) = self.map.lookup_tfm_slot(&info.name) else {
            if let Some(error) = self.map.error_for(&info.name) {
                return Err(FontError::new(error.to_string()));
            }
            let face = load_pk_face_in(host.as_deref_mut(), info, pk_resolution, true)?;
            self.faces.insert(id, face.clone());
            return Ok(face);
        };
        if entry.format == MapFormat::Pk {
            let face = load_pk_face_in(host.as_deref_mut(), info, pk_resolution, false)?;
            self.faces.insert(id, face.clone());
            return Ok(face);
        }
        if let Some(reason) = &entry.unsupported {
            return Err(FontError::new(reason.clone()));
        }
        if let Some(entry) = self.faces_by_slot.get(&slot) {
            let face = entry.clone();
            self.faces.insert(id, face.clone());
            return Ok(face);
        }
        let face = load_face_in(host.as_deref_mut(), &entry, FaceLoadPolicy::Native)?;
        self.faces_by_slot.insert(slot, face.clone());
        self.faces.insert(id, face.clone());
        Ok(face)
    }

    /// Apply `\pdfmapfile`/`\pdfmapline`.  The default map is flushed first
    /// for a modified item unless it has already been read or blocked by a
    /// bare (unmodified) call.  Events are returned so the VM can print
    /// `pdftex_warn` diagnostics at the primitive, not at document end.
    pub fn map_operation(
        &mut self,
        file: bool,
        argument: &[u8],
        suppress_dup: bool,
    ) -> Vec<MapEvent> {
        self.map_operation_in(None, file, argument, suppress_dup)
    }

    pub(crate) fn map_operation_io(
        &mut self,
        host: &mut Host,
        file: bool,
        argument: &[u8],
        suppress_dup: bool,
    ) -> Vec<MapEvent> {
        self.map_operation_in(Some(host), file, argument, suppress_dup)
    }

    fn map_operation_in(
        &mut self,
        mut host: Option<&mut Host>,
        file: bool,
        argument: &[u8],
        suppress_dup: bool,
    ) -> Vec<MapEvent> {
        let mut events = Vec::new();
        let mut s = argument;
        if s.first() == Some(&b' ') {
            s = &s[1..];
        }
        let mut mode = MapMode::DupIgnore;
        let default_blocked_here = match s.first() {
            Some(b'+') => {
                s = &s[1..];
                false
            }
            Some(b'=') => {
                s = &s[1..];
                mode = MapMode::Replace;
                false
            }
            Some(b'-') => {
                s = &s[1..];
                mode = MapMode::Delete;
                false
            }
            _ => {
                // `process_map_item` (`mapfile.c:772-828`): a bare item also
                // suppresses the pending default map read.
                self.map.default_pending = false;
                true
            }
        };
        if !default_blocked_here {
            self.ensure_default_loaded_events(host.as_deref_mut(), &mut events);
        }
        if s.first() == Some(&b' ') {
            s = &s[1..];
        }
        if s.is_empty() {
            return events;
        }
        let changed = if file {
            let name = s.split(|&b| b == b' ').next().unwrap_or(&[]);
            self.map
                .process_file_in(host.as_deref_mut(), name, mode, suppress_dup, &mut events)
        } else {
            self.map
                .process_line(s, mode, suppress_dup, None, &mut events, false)
        };
        if changed {
            // Source has no face cache; a fresh source PDF inclusion calls
            // `lookup_fontmap` again after the database changes.
            self.replacement_faces.clear();
        }
        events
    }

    fn ensure_default_loaded(&mut self, mut host: Option<&mut Host>) {
        let mut events = Vec::new();
        self.ensure_default_loaded_events(host.as_deref_mut(), &mut events);
        self.map_events.extend(events);
    }

    pub(crate) fn take_map_events(&mut self) -> Vec<MapEvent> {
        std::mem::take(&mut self.map_events)
    }

    fn ensure_default_loaded_events(
        &mut self,
        mut host: Option<&mut Host>,
        events: &mut Vec<MapEvent>,
    ) {
        let changed = ensure_default_map_in(host.as_deref_mut(), &mut self.map, events);
        if changed {
            self.replacement_faces.clear();
        }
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
        face: &Arc<FontFace>,
        info: &crate::fonts::FontInfo,
        x_height: i32,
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
                    style: DescriptorStyle::Tfm {
                        info: info.clone(),
                        x_height,
                    },
                    objects,
                    glyphs: BTreeSet::new(),
                    all_glyphs: false,
                    subsetted: face.subsetted,
                    tag: None,
                    charset: BTreeSet::new(),
                },
            );
        }
        let state = self.descriptors.get_mut(&key).expect("registered above");
        state.subsetted &= face.subsetted;
        if !state.subsetted {
            return;
        }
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
        face: &Arc<FontFace>,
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
                    subsetted: face.subsetted,
                    tag: None,
                    charset: BTreeSet::new(),
                },
            );
            self.descriptors.get_mut(&key).expect("just inserted")
        };
        state.subsetted &= face.subsetted;
        if state.objects.name.is_none() {
            state.objects.name = Some(objects.reserve(PdfObjectKind::Other));
        }
        if !state.subsetted {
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
        self.write_shared_font_objects_with_cache(objects, compress_level, omit_charset, None, None)
    }

    pub(crate) fn write_shared_font_objects_with_cache(
        &mut self,
        objects: &mut ObjectStore,
        compress_level: i32,
        omit_charset: bool,
        resource_cache: Option<&PdfResourceCacheHandle>,
        pool: Option<&super::worker::PdfWorkPool>,
    ) -> Result<(), String> {
        let mut keys: Vec<FontDescriptorKey> = self.descriptors.keys().cloned().collect();
        keys.sort_by(|a, b| {
            (a.program.font_file.as_slice(), a.slant, a.extend).cmp(&(
                b.program.font_file.as_slice(),
                b.slant,
                b.extend,
            ))
        });
        let pool = pool.filter(|p| keys.len() > 1 || p.is_active());
        for key in keys {
            let (face, glyphs, all_glyphs, subsetted, style, shared) = {
                let state = self.descriptors.get(&key).expect("collected above");
                (
                    state.face.clone(),
                    state.glyphs.clone(),
                    state.all_glyphs,
                    state.subsetted,
                    state.style.clone(),
                    state.objects,
                )
            };
            let transformed_name = transformed_ps_name(&face.ps_name, key.slant, key.extend);
            let mut tag = None;
            let mut charset = None;
            let mut cached_subset: Option<Arc<SubsetProgram>> = None;
            let mut owned_subset: Option<SubsetProgram> = None;
            let mut transformed_full: Option<Vec<u8>> = None;
            let (len1, len2, len3) = if subsetted {
                let subset_tag =
                    make_subset_tag(&glyphs, transformed_name.as_bytes(), &mut self.used_tags);
                let cache_key = match (resource_cache, face.pfb_identity) {
                    (Some(_), Some((pfb_sha256, pfb_len))) => Some(SubsetCacheKey {
                        pfb_sha256,
                        pfb_len,
                        all_glyphs,
                        tag: subset_tag.clone(),
                        glyphs: glyphs.iter().cloned().collect(),
                        slant: key.slant,
                        extend: key.extend,
                    }),
                    _ => None,
                };
                let hit = match (resource_cache, cache_key.as_ref()) {
                    (Some(handle), Some(cache_key)) => handle.lock().ok().and_then(|mut cache| {
                        let found = cache.subsets.get(cache_key);
                        #[cfg(test)]
                        if found.is_some() {
                            cache.subset_hits += 1;
                        }
                        found
                    }),
                    _ => None,
                };
                if let Some(output) = hit {
                    self.warnings
                        .extend(output.warnings.iter().cloned().map(|message| FontWarning {
                            file: None,
                            message,
                        }));
                    tag = Some(subset_tag);
                    charset = Some(output.charset.clone());
                    let lens = (output.len1, output.len2, output.len3);
                    cached_subset = Some(output);
                    lens
                } else {
                    let output = super::type1subset::subset_decrypted_program(
                        &face.program[..face.len1 as usize],
                        &face.private,
                        &face.builtin_encoding,
                        face.builtin_is_standard,
                        &glyphs,
                        all_glyphs,
                        &subset_tag,
                        key.slant,
                        key.extend,
                    )?;
                    self.warnings
                        .extend(output.warnings.iter().cloned().map(|message| FontWarning {
                            file: None,
                            message,
                        }));
                    tag = Some(subset_tag);
                    let lens = (output.len1, output.len2, output.len3);
                    if let (Some(handle), Some(cache_key)) = (resource_cache, cache_key) {
                        charset = Some(output.charset.clone());
                        let shared_output = Arc::new(output);
                        if let Ok(mut cache) = handle.lock() {
                            cache.subsets.insert(cache_key, Arc::clone(&shared_output));
                        }
                        cached_subset = Some(shared_output);
                    } else {
                        charset = Some(output.charset.clone());
                        owned_subset = Some(output);
                    }
                    lens
                }
            } else if key.slant != 0 || key.extend != 0 {
                let (full_bytes, l1, l2, l3) = super::type1subset::transform_full_program(
                    &face.program,
                    face.len1,
                    face.len2,
                    key.slant,
                    key.extend,
                );
                transformed_full = Some(full_bytes);
                (l1, l2, l3)
            } else {
                (face.len1, face.len2, face.len3)
            };
            let program: &[u8] = if let Some(ref output) = cached_subset {
                output.program.as_slice()
            } else if let Some(ref output) = owned_subset {
                output.program.as_slice()
            } else if let Some(ref full) = transformed_full {
                full.as_slice()
            } else {
                face.program.as_slice()
            };
            let header = format!("/Length1 {len1}\n/Length2 {len2}\n/Length3 {len3}\n");
            let body = super::object::ObjectBody::stream_with_cache(
                Cow::Borrowed(program),
                header.into_bytes(),
                compress_level,
                pool,
                resource_cache,
            )?;
            objects.put_standalone_body(shared.font_file, body);
            let state = self.descriptors.get_mut(&key).expect("collected above");
            state.tag = tag.clone();
            state.charset = charset.clone().unwrap_or_default();
            let name = tagged_name(&transformed_name, tag.as_deref());
            if let Some(name_object) = shared.name {
                objects.put_level(name_object, format!("/{name}").into_bytes(), 1);
            }
            let charset_block = if subsetted && !omit_charset {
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
            objects.put_level(shared.descriptor, descriptor, 1);
        }
        Ok(())
    }

    /// Glyph name used in `/BaseFont`, `/FontName` and the indirect name
    /// object: `[TAG+]Name[-Slant_<slant>][-Extend_<extend>]`.
    pub fn font_name(&self, key: &FontDescriptorKey) -> Option<String> {
        self.descriptors.get(key).map(|state| {
            let transformed = transformed_ps_name(&state.face.ps_name, key.slant, key.extend);
            tagged_name(&transformed, state.tag.as_deref())
        })
    }

    pub fn take_warnings(&mut self) -> Vec<FontWarning> {
        std::mem::take(&mut self.warnings)
    }

    /// `lookup_fontmap` for embedded-PDF Type 1 replacement: strip the
    /// optional six-uppercase-letter subset tag and source slant/extend name
    /// suffix, then select a map entry by its PostScript name.  A map entry
    /// whose program file is unavailable is not eligible and the source font
    /// is copied instead.
    pub fn replacement_face(
        &mut self,
        base_font: &str,
    ) -> Result<Option<Arc<FontFace>>, FontError> {
        self.replacement_face_in(None, base_font)
    }

    pub(crate) fn replacement_face_io(
        &mut self,
        host: &mut Host,
        base_font: &str,
    ) -> Result<Option<Arc<FontFace>>, FontError> {
        self.replacement_face_in(Some(host), base_font)
    }

    fn replacement_face_in(
        &mut self,
        mut host: Option<&mut Host>,
        base_font: &str,
    ) -> Result<Option<Arc<FontFace>>, FontError> {
        let name = strip_subset_tag(base_font);
        if let Some(cached) = self.replacement_faces.get(name) {
            return Ok(cached.clone());
        }
        self.ensure_default_loaded(host.as_deref_mut());
        let entry = self.map.replacement_entry(base_font).cloned();
        let available = entry.as_ref().and_then(|entry| entry.font_file.as_deref());
        let face = match entry {
            Some(entry)
                if available.is_some_and(|file| match host.as_deref_mut() {
                    Some(host) => host
                        .find_file_bytes_io(file, pdflatex_rs_kpse::Format::Type1)
                        .is_some(),
                    None => Host::find_file_bytes(file, pdflatex_rs_kpse::Format::Type1).is_some(),
                }) =>
            {
                if let Some(reason) = &entry.unsupported {
                    return Err(FontError::new(reason.clone()));
                }
                let face = load_face_in(
                    host.as_deref_mut(),
                    &entry,
                    FaceLoadPolicy::EmbeddedReplacement,
                )?;
                // An unavailable replacement copies the source font and must
                // remain mutable; pin only a successfully selected program.
                self.map.lookup_replacement(base_font);
                Some(face)
            }
            _ => None,
        };
        self.replacement_faces
            .insert(name.to_string(), face.clone());
        Ok(face)
    }
}

pub(crate) fn transformed_ps_name(ps_name: &str, slant: i32, extend: i32) -> String {
    let mut name = ps_name.to_string();
    if slant != 0 {
        name.push_str(&format!("-Slant_{slant}"));
    }
    if extend != 0 {
        name.push_str(&format!("-Extend_{extend}"));
    }
    name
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
        DescriptorStyle::Tfm { info, x_height } => {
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
            let x_height = divide_scaled(*x_height, size, 3).0;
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

/// One map line parser, ported from `fm_scan_line` (`mapfile.c:431-582`).
/// Returns an accepted `fm_entry` plus parser warnings.  Source-invalid
/// lines are dropped; source-valid lines that select unsupported embedding
/// stay in the database with a deferred `unsupported` reason.
fn parse_map_line(line: &[u8]) -> (Option<MapEntry>, Vec<String>) {
    let mut warnings = Vec::new();
    if line.is_empty() || is_cfg_comment(line[0]) {
        return (None, warnings);
    }
    let mut cur = MapCursor {
        bytes: line,
        pos: 0,
    };
    let mut entry = MapEntry {
        tfm_name: String::new(),
        ps_name: None,
        font_file: None,
        encoding_file: None,
        included: false,
        subsetted: false,
        slant: 0,
        extend: 0,
        format: MapFormat::Pk,
        unsupported: None,
    };
    let tfm = cur.read_field();
    entry.tfm_name = display_bytes(tfm);
    if !cur.digit() {
        let ps = cur.read_field();
        if !ps.is_empty() {
            entry.ps_name = Some(display_bytes(ps));
        }
    }
    if cur.digit() {
        // Font descriptor /Flags digits, only when followed by a field
        // delimiter (not e.g. `8r.enc`).
        let start = cur.pos;
        while cur.digit() {
            cur.pos += 1;
        }
        if matches!(cur.peek(), None | Some(b' ' | b'"' | b'<')) {
            // fd_flags is not used by this backend.
        } else {
            cur.pos = start;
        }
    }
    let mut u = 0u8;
    let mut v = 0u8;
    loop {
        cur.skip_space();
        let Some(c) = cur.peek() else { break };
        match c {
            b'"' => {
                cur.pos += 1;
                loop {
                    cur.skip_space();
                    if let Some((value, used)) = cur.float_prefix() {
                        cur.pos += used;
                        cur.skip_whitespace();
                        let rest = &line[cur.pos..];
                        if rest.starts_with(b"SlantFont") {
                            entry.slant = round_float_milli(value);
                            cur.pos += b"SlantFont".len();
                        } else if rest.starts_with(b"ExtendFont") {
                            entry.extend = round_float_milli(value);
                            if entry.extend == 1000 {
                                entry.extend = 0;
                            }
                            cur.pos += b"ExtendFont".len();
                        } else {
                            let name_start = cur.pos;
                            while !matches!(cur.peek(), None | Some(b' ' | b'"')) {
                                cur.pos += 1;
                            }
                            let name =
                                String::from_utf8_lossy(&line[name_start..cur.pos]).into_owned();
                            warnings.push(format!(
                                "invalid entry for `{}': unknown name `{name}' ignored",
                                entry.tfm_name
                            ));
                        }
                    } else {
                        while !matches!(cur.peek(), None | Some(b' ' | b'"')) {
                            cur.pos += 1;
                        }
                    }
                    if cur.peek() == Some(b' ') {
                        continue;
                    }
                    if cur.peek() == Some(b'"') {
                        cur.pos += 1;
                        break;
                    }
                    warnings.push(format!(
                        "invalid entry for `{}': closing quote missing",
                        entry.tfm_name
                    ));
                    return (None, warnings);
                }
            }
            b'P' => {
                if let Some(used) = parse_pid_eid(&line[cur.pos..], &mut entry) {
                    cur.pos += used;
                } else {
                    parse_map_special(&mut cur, &mut entry, &mut u, &mut v, &mut warnings);
                }
            }
            _ => parse_map_special(&mut cur, &mut entry, &mut u, &mut v, &mut warnings),
        }
    }
    // `done:` classification (`mapfile.c:554-569`).
    if entry.ps_name.is_none() && entry.font_file.is_none() {
        entry.format = MapFormat::Pk;
    } else {
        entry.format = match entry.font_file.as_deref() {
            Some(file) if has_extension(file, b"ttf") || has_extension(file, b"ttc") => {
                MapFormat::TrueType
            }
            Some(file) if has_extension(file, b"otf") => MapFormat::OpenType,
            _ => MapFormat::Type1,
        };
    }
    if !check_fm_entry(&mut entry, &mut warnings) {
        return (None, warnings);
    }
    // Valid source entries this backend cannot embed.  Keep the database
    // entry and fail only when the TFM is selected.
    entry.unsupported = match entry.format {
        MapFormat::TrueType => Some(format!(
            "font format .ttf is unsupported (Type 1 only): {}",
            entry.font_file_display()
        )),
        MapFormat::OpenType => Some(format!(
            "font format .otf is unsupported (Type 1 only): {}",
            entry.font_file_display()
        )),
        MapFormat::Pk => None,
        MapFormat::Type1 if entry.font_file.is_none() => Some(format!(
            "built-in Type 1 font is unsupported (no embedded font file): {}",
            entry.tfm_name
        )),
        MapFormat::Type1 if !entry.included => Some(format!(
            "non-embedded Type 1 font is unsupported: {}",
            entry.font_file_display()
        )),
        _ => None,
    };
    (Some(entry), warnings)
}

fn is_cfg_comment(c: u8) -> bool {
    matches!(c, b'\n' | b'*' | b'#' | b';' | b'%')
}

fn has_extension(file: &[u8], ext: &[u8]) -> bool {
    file.len() > ext.len() + 1
        && file[file.len() - ext.len() - 1] == b'.'
        && file[file.len() - ext.len()..].eq_ignore_ascii_case(ext)
}

fn round_float_milli(value: f64) -> i32 {
    let scaled = value * 1000.0;
    if scaled > 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    }
}

struct MapCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> MapCursor<'a> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn digit(&self) -> bool {
        self.peek().is_some_and(|b| b.is_ascii_digit())
    }

    fn skip_space(&mut self) {
        if self.peek() == Some(b' ') {
            self.pos += 1;
        }
    }

    fn skip_whitespace(&mut self) {
        while self
            .peek()
            .is_some_and(|b| b == b' ' || b == b'\t' || b == b'\r' || b == b'\n')
        {
            self.pos += 1;
        }
    }

    fn read_field(&mut self) -> &'a [u8] {
        let start = self.pos;
        while !matches!(self.peek(), None | Some(b' ' | b'<' | b'"')) {
            self.pos += 1;
        }
        let field = &self.bytes[start..self.pos];
        self.skip_space();
        field
    }

    fn float_prefix(&self) -> Option<(f64, usize)> {
        let rest = std::str::from_utf8(&self.bytes[self.pos..]).ok()?;
        let bytes = rest.as_bytes();
        let mut end = 0usize;
        let mut seen_digit = false;
        let mut seen_dot = false;
        let mut seen_exp = false;
        while end < bytes.len() {
            let b = bytes[end];
            match b {
                b'+' | b'-' if end == 0 => end += 1,
                b'0'..=b'9' => {
                    seen_digit = true;
                    end += 1;
                }
                b'.' if !seen_dot && !seen_exp => {
                    seen_dot = true;
                    end += 1;
                }
                b'e' | b'E' if seen_digit && !seen_exp => {
                    seen_exp = true;
                    end += 1;
                    if matches!(bytes.get(end), Some(b'+') | Some(b'-')) {
                        end += 1;
                    }
                }
                _ => break,
            }
        }
        if !seen_digit {
            return None;
        }
        rest[..end].parse().ok().map(|value| (value, end))
    }
}

fn parse_pid_eid(bytes: &[u8], entry: &mut MapEntry) -> Option<usize> {
    let rest = std::str::from_utf8(bytes).ok()?;
    let tail = rest.strip_prefix("PidEid=")?;
    let (pid, tail) = parse_decimal_prefix(tail)?;
    let tail = tail.strip_prefix(',')?.trim_start_matches(' ');
    let (eid, tail) = parse_decimal_prefix(tail)?;
    entry.unsupported = Some(format!(
        "PidEid={pid},{eid} is unsupported (TrueType subfonts only)"
    ));
    Some(bytes.len() - tail.len())
}

fn parse_decimal_prefix(s: &str) -> Option<(i32, &str)> {
    let bytes = s.as_bytes();
    let mut i = 0;
    if matches!(bytes.first(), Some(b'+') | Some(b'-')) {
        i += 1;
    }
    let start = i;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == start {
        return None;
    }
    s[..i].parse().ok().map(|value| (value, &s[i..]))
}

fn parse_map_special(
    cur: &mut MapCursor<'_>,
    entry: &mut MapEntry,
    u: &mut u8,
    v: &mut u8,
    warnings: &mut Vec<String>,
) {
    let mut a = 0u8;
    let mut b = 0u8;
    if cur.peek() == Some(b'<') {
        a = b'<';
        cur.pos += 1;
        if matches!(cur.peek(), Some(b'<' | b'[')) {
            b = cur.peek().unwrap();
            cur.pos += 1;
        }
    }
    let field = cur.read_field();
    if field.len() > 4 && field[field.len() - 4..].eq_ignore_ascii_case(b".enc") {
        entry.encoding_file = Some(field.to_vec());
        *u = 0;
        *v = 0;
    } else if !field.is_empty() {
        if a == b'<' || *u == b'<' {
            entry.included = true;
            if (a == b'<' && b == 0) || (a == 0 && *v == 0) {
                entry.subsetted = true;
            }
        }
        entry.font_file = Some(field.to_vec());
        *u = 0;
        *v = 0;
    } else {
        *u = a;
        *v = b;
    }
    let _ = warnings;
}

/// `check_fm_entry` (`mapfile.c:279-365`).  Returns false for a line the
/// source discards.  `font file present but not included` only clears the
/// file and keeps the entry, so all source diagnostics remain visible.
fn check_fm_entry(entry: &mut MapEntry, warnings: &mut Vec<String>) -> bool {
    let mut bad = 0;
    if entry.font_file.is_some() && !entry.included {
        warnings.push(format!(
            "ambiguous entry for `{}': font file present but not included, will be treated as font file not present",
            entry.tfm_name
        ));
        entry.font_file = None;
    }
    if entry.tfm_name.is_empty() {
        warnings.push("invalid map entry: tfm missing".to_string());
        bad += 1;
    }
    if entry.format == MapFormat::TrueType && entry.encoding_file.is_some() && !entry.subsetted {
        warnings.push(format!(
            "invalid entry for `{}': only subsetted TrueType fonts can be reencoded",
            entry.tfm_name
        ));
        bad += 2;
    }
    let t1_included =
        entry.format == MapFormat::Type1 && entry.font_file.is_some() && entry.included;
    if (entry.slant != 0 || entry.extend != 0) && (entry.tfm_name.is_empty() || !t1_included) {
        warnings.push(format!(
            "invalid entry for `{}': SlantFont/ExtendFont can be used only with embedded Type1 fonts",
            entry.tfm_name
        ));
        bad += 4;
    }
    // The pinned pdfTeX binary wraps abs(INT_MIN) after an extreme
    // negative transform is converted to an integer.
    if entry.slant.wrapping_abs() > 1000 {
        warnings.push(format!(
            "invalid entry for `{}': SlantFont value too big: {}",
            entry.tfm_name,
            entry.slant as f64 / 1000.0
        ));
        bad += 8;
    }
    if entry.extend.wrapping_abs() > 2000 {
        warnings.push(format!(
            "invalid entry for `{}': ExtendFont value too big: {}",
            entry.tfm_name,
            entry.extend as f64 / 1000.0
        ));
        bad += 16;
    }
    if entry
        .unsupported
        .as_deref()
        .is_some_and(|s| s.starts_with("PidEid="))
        && !(entry.format == MapFormat::TrueType
            && entry.subsetted
            && entry.encoding_file.is_none())
    {
        warnings.push(format!(
            "invalid entry for `{}': PidEid can be used only with subsetted non-reencoded TrueType fonts",
            entry.tfm_name
        ));
        bad += 32;
    }
    if entry.font_file.is_some() && entry.format == MapFormat::Pk {
        warnings.push(format!(
            "invalid entry for `{}': FontFile cannot be specified for bitmap PK font: {}",
            entry.tfm_name,
            entry.font_file_display()
        ));
        bad += 64;
    }
    if entry.ps_name.is_some() && entry.format == MapFormat::Pk {
        warnings.push(format!(
            "invalid entry for `{}': PsName cannot be specified for bitmap PK font: {}",
            entry.tfm_name,
            entry.ps_name()
        ));
        bad += 128;
    }
    bad == 0
}

fn load_face_in(
    mut host: Option<&mut Host>,
    entry: &MapEntry,
    policy: FaceLoadPolicy,
) -> Result<Arc<FontFace>, FontError> {
    let Some(file) = entry.font_file.as_deref() else {
        return Err(FontError::new(format!(
            "map entry for {} has no embedded font file",
            entry.tfm_name
        )));
    };
    if entry.format != MapFormat::Type1 {
        let ext = file
            .rsplit(|&b| b == b'.')
            .next()
            .map(|bytes| display_bytes(bytes).to_ascii_lowercase())
            .unwrap_or_default();
        return Err(FontError::new(format!(
            "font format .{ext} is unsupported (Type 1 only): {}",
            entry.font_file_display()
        )));
    }
    let found = match host.as_deref_mut() {
        Some(host) => host.find_file_bytes_io(file, pdflatex_rs_kpse::Format::Type1),
        None => Host::find_file_bytes(file, pdflatex_rs_kpse::Format::Type1),
    };
    let Some((path, _)) = found else {
        return Err(FontError::new(format!(
            "Type 1 font file not found: {}",
            entry.font_file_display()
        )));
    };
    let (bytes, observed_pfb_sha256) = match host.as_deref_mut() {
        Some(host) => host.read_file_io_with_sha256(&path, crate::session::ReadMode::Whole),
        None => Host::read_file(&path).map(|data| (data, None)),
    }
    .ok_or_else(|| FontError::new(format!("cannot read {}", path.display())))?;

    let resource_cache = host
        .as_deref()
        .and_then(|host| host.pdf_resource_cache().cloned());

    let pfb_identity = resource_cache.as_ref().map(|_| {
        let pfb_sha = observed_pfb_sha256.unwrap_or_else(|| crate::checkpoint::sha256(&bytes));
        (pfb_sha, bytes.len())
    });

    // Only check the session face cache before parsing the PFB when we either
    // need no `.enc` read or already validated this exact PFB content before.
    // This preserves exact error and observation order for malformed PFBs.
    let pfb_already_validated = match (resource_cache.as_ref(), pfb_identity) {
        (Some(handle), Some((pfb_sha256, pfb_len))) => handle.lock().ok().is_some_and(|cache| {
            cache
                .faces
                .map
                .keys()
                .any(|k| k.pfb_sha256 == pfb_sha256 && k.pfb_len == pfb_len)
        }),
        _ => false,
    };

    if pfb_already_validated {
        let (pfb_sha256, pfb_len) = pfb_identity.expect("present when validated");
        let (enc_data_opt, enc_identity) = match policy {
            FaceLoadPolicy::Native => {
                if let Some(enc) = &entry.encoding_file {
                    let found = match host.as_deref_mut() {
                        Some(host) => host.find_file_bytes_io(enc, pdflatex_rs_kpse::Format::Enc),
                        None => Host::find_file_bytes(enc, pdflatex_rs_kpse::Format::Enc),
                    };
                    let Some((enc_path, _)) = found else {
                        return Err(FontError::new(format!(
                            "encoding file not found: {}",
                            display_bytes(enc)
                        )));
                    };
                    let (enc_data, observed_enc_sha256) = match host.as_deref_mut() {
                        Some(host) => host
                            .read_file_io_with_sha256(&enc_path, crate::session::ReadMode::Whole),
                        None => Host::read_file(&enc_path).map(|data| (data, None)),
                    }
                    .ok_or_else(|| FontError::new(format!("cannot read {}", enc_path.display())))?;
                    let sha =
                        observed_enc_sha256.unwrap_or_else(|| crate::checkpoint::sha256(&enc_data));
                    let enc_len = enc_data.len();
                    (Some(enc_data), Some((sha, enc_len)))
                } else {
                    (None, None)
                }
            }
            FaceLoadPolicy::EmbeddedReplacement => (None, None),
        };
        let key = FontFaceCacheKey {
            pfb_sha256,
            pfb_len,
            enc_identity,
            policy,
            tfm_name: entry.tfm_name.clone(),
            ps_name: entry.ps_name.clone(),
            font_file: file.to_vec(),
            encoding_file: entry.encoding_file.clone(),
            included: entry.included,
            subsetted: entry.subsetted,
            slant: entry.slant,
            extend: entry.extend,
        };
        if let Some(handle) = resource_cache.as_ref() {
            let hit = handle.lock().ok().and_then(|mut cache| {
                let found = cache.faces.get(&key);
                #[cfg(test)]
                if found.is_some() {
                    cache.face_hits += 1;
                }
                found
            });
            if let Some(face) = hit {
                return Ok(face);
            }
        }
        // Cache miss on a previously validated PFB (e.g., new `.enc` or new TFM):
        // finish parsing using the already-read `enc_data_opt` without re-reading `.enc`.
        let parts = PfbParts::parse(&bytes)?;
        let clear = &parts.program[..parts.len1 as usize];
        let ps_name = parse_font_name(clear).unwrap_or_else(|| entry.ps_name().to_string());
        let (bbox, italic_angle) = parse_descriptor_keys(clear, entry.slant, entry.extend);
        let private = parts.decrypt_private();
        let (ascent, cap_height, descent, stroke_width, x_height) =
            parse_metric_keys(clear, &private);
        let (builtin_encoding, builtin_is_standard) = parse_builtin_program_encoding(clear)?;
        let (encoding, enc_file) = match policy {
            FaceLoadPolicy::Native => {
                let encoding = if let Some(enc_data) = enc_data_opt.as_deref() {
                    parse_enc_file(enc_data)?
                } else {
                    builtin_encoding.clone()
                };
                (encoding, entry.encoding_file.clone())
            }
            FaceLoadPolicy::EmbeddedReplacement => (builtin_encoding.clone(), None),
        };
        let face = Arc::new(FontFace {
            tfm_name: entry.tfm_name.clone(),
            ps_name,
            program_key: entry.program_key(),
            descriptor_key: entry.descriptor_key(),
            program: parts.program,
            private: if entry.subsetted { private } else { Vec::new() },
            pfb_identity,
            len1: parts.len1,
            len2: parts.len2,
            len3: parts.len3,
            encoding,
            builtin_encoding,
            builtin_is_standard,
            enc_file,
            included: entry.included,
            subsetted: entry.subsetted,
            bbox,
            italic_angle,
            ascent,
            cap_height,
            descent,
            stem_v: stroke_width,
            x_height,
            pk: None,
        });
        if let Some(handle) = resource_cache.as_ref() {
            if let Ok(mut cache) = handle.lock() {
                cache.faces.insert(key, Arc::clone(&face));
            }
        }
        return Ok(face);
    }

    let parts = PfbParts::parse(&bytes)?;

    let clear = &parts.program[..parts.len1 as usize];
    let font_type = parse_font_type(clear);
    if let Some(font_type) = font_type {
        if font_type != 1 {
            return Err(FontError::new(format!(
                "Type{font_type} fonts are unsupported: {}",
                entry.font_file_display()
            )));
        }
    }
    let ps_name = parse_font_name(clear).unwrap_or_else(|| entry.ps_name().to_string());
    let (bbox, italic_angle) = parse_descriptor_keys(clear, entry.slant, entry.extend);
    let private = parts.decrypt_private();
    let (ascent, cap_height, descent, stroke_width, x_height) = parse_metric_keys(clear, &private);
    let (builtin_encoding, builtin_is_standard) = parse_builtin_program_encoding(clear)?;
    let (encoding, enc_file, enc_identity) = match policy {
        FaceLoadPolicy::Native => {
            if let Some(enc) = &entry.encoding_file {
                let found = match host.as_deref_mut() {
                    Some(host) => host.find_file_bytes_io(enc, pdflatex_rs_kpse::Format::Enc),
                    None => Host::find_file_bytes(enc, pdflatex_rs_kpse::Format::Enc),
                };
                let Some((enc_path, _)) = found else {
                    return Err(FontError::new(format!(
                        "encoding file not found: {}",
                        display_bytes(enc)
                    )));
                };
                let (enc_data, observed_enc_sha256) = match host.as_deref_mut() {
                    Some(host) => {
                        host.read_file_io_with_sha256(&enc_path, crate::session::ReadMode::Whole)
                    }
                    None => Host::read_file(&enc_path).map(|data| (data, None)),
                }
                .ok_or_else(|| FontError::new(format!("cannot read {}", enc_path.display())))?;
                let enc_id = resource_cache.as_ref().map(|_| {
                    let sha =
                        observed_enc_sha256.unwrap_or_else(|| crate::checkpoint::sha256(&enc_data));
                    (sha, enc_data.len())
                });
                (
                    parse_enc_file(&enc_data)?,
                    entry.encoding_file.clone(),
                    enc_id,
                )
            } else {
                (builtin_encoding.clone(), entry.encoding_file.clone(), None)
            }
        }
        // `epdf_create_fontdescriptor` (`epdf.c`) only registers the map
        // program; the source import path never calls `get_fe_entry`
        // for `fm->encname`.  `copyFont` writes the source font's
        // `/Encoding`, and `writet1` reads the program's builtin `/Encoding`
        // for a subset.  A missing `.enc` on the map line is therefore not
        // part of the replacement contract; leaving `enc_file = None` also
        // keeps the native `fe_tree`/CMap writer from seeing a map
        // re-encoding that the imported dictionary does not use.
        FaceLoadPolicy::EmbeddedReplacement => (builtin_encoding.clone(), None, None),
    };
    let face = Arc::new(FontFace {
        tfm_name: entry.tfm_name.clone(),
        ps_name,
        program_key: entry.program_key(),
        descriptor_key: entry.descriptor_key(),
        program: parts.program,
        private: if entry.subsetted { private } else { Vec::new() },
        pfb_identity,
        len1: parts.len1,
        len2: parts.len2,
        len3: parts.len3,
        encoding,
        builtin_encoding,
        builtin_is_standard,
        enc_file,
        included: entry.included,
        subsetted: entry.subsetted,
        bbox,
        italic_angle,
        ascent,
        cap_height,
        descent,
        stem_v: stroke_width,
        x_height,
        pk: None,
    });
    if let (Some(handle), Some((pfb_sha256, pfb_len))) = (resource_cache.as_ref(), pfb_identity) {
        let key = FontFaceCacheKey {
            pfb_sha256,
            pfb_len,
            enc_identity,
            policy,
            tfm_name: entry.tfm_name.clone(),
            ps_name: entry.ps_name.clone(),
            font_file: file.to_vec(),
            encoding_file: entry.encoding_file.clone(),
            included: entry.included,
            subsetted: entry.subsetted,
            slant: entry.slant,
            extend: entry.extend,
        };
        if let Ok(mut cache) = handle.lock() {
            cache.faces.insert(key, Arc::clone(&face));
        }
    }
    Ok(face)
}

/// Resolve and validate a pre-generated PK bitmap font through `pdflatex-rs-kpse`
/// (`Format::Pk`) without invoking external font generators.  Fresh lookup and
/// read observations always execute before consulting `PdfResourceCache`.
fn load_pk_face_in(
    mut host: Option<&mut Host>,
    info: &crate::fonts::FontInfo,
    pk_resolution: u32,
    from_missing_map: bool,
) -> Result<Arc<FontFace>, FontError> {
    let pk_res = super::pk::effective_pk_resolution(pk_resolution as i32);
    let dpi = super::pk::pk_lookup_dpi(pk_res, info.size, info.design_size);
    let pk_name = format!("{}.{dpi}pk", info.name);
    let found = match host.as_deref_mut() {
        Some(host) => host.find_file_bytes_io(pk_name.as_bytes(), pdflatex_rs_kpse::Format::Pk),
        None => Host::find_file_bytes(pk_name.as_bytes(), pdflatex_rs_kpse::Format::Pk),
    };
    let Some((path, _)) = found else {
        return Err(FontError::new(if from_missing_map {
            format!(
                "font {} is not in pdftex.map (PK font {} not found)",
                display_name(info),
                pk_name
            )
        } else {
            format!("PK font not found: {pk_name}")
        }));
    };
    let (bytes, observed_sha256) = match host.as_deref_mut() {
        Some(host) => host.read_file_io_with_sha256(&path, crate::session::ReadMode::Whole),
        None => Host::read_file(&path).map(|data| (data, None)),
    }
    .ok_or_else(|| FontError::new(format!("cannot read {}", path.display())))?;

    let resource_cache = host
        .as_deref()
        .and_then(|host| host.pdf_resource_cache().cloned());
    let cache_key = resource_cache.as_ref().map(|_| {
        let pk_sha256 = observed_sha256.unwrap_or_else(|| crate::checkpoint::sha256(&bytes));
        PkFaceCacheKey {
            pk_sha256,
            pk_len: bytes.len(),
            tfm_name: info.name.clone(),
            pk_resolution: pk_res,
            dpi,
        }
    });
    if let (Some(handle), Some(key)) = (resource_cache.as_ref(), cache_key.as_ref()) {
        if let Some(face) = handle.lock().ok().and_then(|cache| cache.pk_faces.get(key)) {
            return Ok(face);
        }
    }

    let pk = super::pk::PkFont::parse(bytes, pk_res, dpi, pk_name.clone())
        .map_err(|err| FontError::new(format!("invalid PK font {pk_name}: {err}")))?;
    let program_key = FontProgramKey {
        font_file: pk_name.into_bytes(),
    };
    let descriptor_key = FontDescriptorKey {
        program: program_key.clone(),
        slant: 0,
        extend: 0,
    };
    let face = Arc::new(FontFace {
        tfm_name: info.name.clone(),
        ps_name: String::new(),
        program_key,
        descriptor_key,
        program: Vec::new(),
        private: Vec::new(),
        pfb_identity: None,
        len1: 0,
        len2: 0,
        len3: 0,
        encoding: std::array::from_fn(|_| None),
        builtin_encoding: std::array::from_fn(|_| None),
        builtin_is_standard: false,
        enc_file: None,
        included: true,
        subsetted: false,
        bbox: [0; 4],
        italic_angle: 0,
        ascent: None,
        cap_height: None,
        descent: None,
        stem_v: None,
        x_height: None,
        pk: Some(Arc::new(pk)),
    });
    if let (Some(handle), Some(key)) = (resource_cache.as_ref(), cache_key) {
        if let Ok(mut cache) = handle.lock() {
            cache.pk_faces.insert(key, Arc::clone(&face));
        }
    }
    Ok(face)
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
    fn decrypt_private(&self) -> Vec<u8> {
        let start = self.len1 as usize;
        decrypt_eexec(&self.program[start..start + self.len2 as usize])
    }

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
/// font space, matching pdfTeX `writet1.c` under `SlantFont`/`ExtendFont`.
fn parse_descriptor_keys(clear: &[u8], slant: i32, extend: i32) -> ([i32; 4], i32) {
    let mut bbox = [0, 0, 0, 0];
    let mut raw_italic: Option<f64> = None;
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
            if let Some(&v) = numbers(rest).first() {
                raw_italic = Some(v);
            }
        }
    }
    let italic = descriptor_italic_angle(raw_italic, slant, extend);
    (bbox, italic)
}

fn descriptor_italic_angle(raw_italic: Option<f64>, slant: i32, extend: i32) -> i32 {
    if slant != 0 {
        raw_italic.map_or(0, |orig| {
            (orig - (slant as f64 / 1000.0).atan().to_degrees()).round() as i32
        })
    } else if extend != 0 {
        0
    } else {
        raw_italic.map_or(0, |orig| orig.trunc() as i32)
    }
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
    let private = if private.len() > 4 {
        &private[4..]
    } else {
        private
    };
    for line in clear_lines(clear).chain(clear_lines(private)) {
        ascent = ascent.or_else(|| parse_metric_int(line, b"/Ascent"));
        cap_height = cap_height.or_else(|| parse_metric_int(line, b"/CapHeight"));
        descent = descent.or_else(|| parse_metric_int(line, b"/Descent"));
        stem_v = stem_v.or_else(|| parse_metric_int(line, b"/StdVW"));
        x_height = x_height.or_else(|| parse_metric_int(line, b"/XHeight"));
    }
    (ascent, cap_height, descent, stem_v, x_height)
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
///
/// The `dup` form follows `writet1.c:765-885`: adjacent code/name tokens such
/// as `dup 0/grave put` are legal because the source scans with
/// `sscanf(p, "dup %i%255s put", ...)`, and the vector ends at the exact
/// `def` token.  Installed txfonts use the adjacent spelling throughout.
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
    } else if first.ends_with(b"def") {
        // `t1_builtin_enc` accepts only the predefined StandardEncoding here.
        let rest = trim(&first[b"/Encoding".len()..]);
        let token = rest
            .split(|b| b.is_ascii_whitespace())
            .find(|t| !t.is_empty())
            .unwrap_or(b"?");
        return Err(FontError::new(format!(
            "cannot subset font (unknown predefined encoding `{}')",
            display_bytes(token)
        )));
    } else {
        parse_builtin_dup_encoding(&text, &mut encoding)?;
    }
    Ok(encoding)
}

enum DupAction {
    Put(i32, Vec<u8>),
    Copy { from: i32, to: i32, count: i32 },
}

fn valid_type1_code(code: i32) -> bool {
    (0..256).contains(&code)
}

/// `sscanf`'s `%i`: optional sign, `0x` hexadecimal or a leading `0` octal.
fn parse_c_int_prefix(bytes: &[u8]) -> Option<(i32, usize)> {
    let mut i = 0usize;
    let negative = match bytes.first() {
        Some(b'-') => {
            i += 1;
            true
        }
        Some(b'+') => {
            i += 1;
            false
        }
        _ => false,
    };
    let (radix, start) = if bytes.get(i) == Some(&b'0')
        && matches!(bytes.get(i + 1), Some(b'x') | Some(b'X'))
        && bytes.get(i + 2).is_some_and(|b| b.is_ascii_hexdigit())
    {
        (16, i + 2)
    } else if bytes.get(i) == Some(&b'0') {
        (8, i)
    } else {
        (10, i)
    };
    let mut end = start;
    while end < bytes.len() {
        let digit = bytes[end];
        let valid = match radix {
            16 => digit.is_ascii_hexdigit(),
            8 => (b'0'..=b'7').contains(&digit),
            _ => digit.is_ascii_digit(),
        };
        if !valid {
            break;
        }
        end += 1;
    }
    if end == start {
        return None;
    }
    let text = std::str::from_utf8(&bytes[start..end]).ok()?;
    let mut value = i64::from_str_radix(text, radix).ok()?;
    if negative {
        value = -value;
    }
    i32::try_from(value).ok().map(|value| (value, end))
}

fn parse_exact_c_int(bytes: &[u8]) -> Option<i32> {
    parse_c_int_prefix(bytes)
        .filter(|(_, used)| *used == bytes.len())
        .map(|(value, _)| value)
}

fn next_postscript_word<'a>(bytes: &'a [u8], pos: &mut usize) -> Option<&'a [u8]> {
    while *pos < bytes.len() && (bytes[*pos] == b' ' || bytes[*pos] == b'\t') {
        *pos += 1;
    }
    if *pos >= bytes.len() || bytes[*pos] == b'\n' || bytes[*pos] == b'\r' {
        return None;
    }
    let start = *pos;
    while *pos < bytes.len()
        && bytes[*pos] != b' '
        && bytes[*pos] != b'\t'
        && bytes[*pos] != b'\n'
        && bytes[*pos] != b'\r'
    {
        *pos += 1;
    }
    Some(&bytes[start..*pos])
}

/// One `dup` statement starting at the beginning of `line`.
fn parse_dup_statement(line: &[u8]) -> Option<(usize, DupAction)> {
    let mut pos = 0usize;
    if next_postscript_word(line, &mut pos)? != b"dup" {
        return None;
    }
    let second = next_postscript_word(line, &mut pos)?;
    if second == b"dup" {
        let first = next_postscript_word(line, &mut pos)?;
        let first = parse_exact_c_int(first)?;
        let operation = next_postscript_word(line, &mut pos)?;
        if operation == b"exch" {
            let from = parse_exact_c_int(next_postscript_word(line, &mut pos)?)?;
            if next_postscript_word(line, &mut pos)? != b"get"
                || next_postscript_word(line, &mut pos)? != b"put"
            {
                return None;
            }
            return Some((
                pos,
                DupAction::Copy {
                    from,
                    to: first,
                    count: 1,
                },
            ));
        }
        let count = parse_exact_c_int(operation)?;
        if next_postscript_word(line, &mut pos)? != b"getinterval" {
            return None;
        }
        let to = parse_exact_c_int(next_postscript_word(line, &mut pos)?)?;
        if next_postscript_word(line, &mut pos)? != b"exch"
            || next_postscript_word(line, &mut pos)? != b"putinterval"
        {
            return None;
        }
        return Some((
            pos,
            DupAction::Copy {
                from: first,
                to,
                count,
            },
        ));
    }
    let (code, used) = parse_c_int_prefix(second)?;
    let remainder = &second[used..];
    let name = if remainder.is_empty() {
        let token = next_postscript_word(line, &mut pos)?;
        token.strip_prefix(b"/")?
    } else {
        remainder.strip_prefix(b"/")?
    };
    if next_postscript_word(line, &mut pos)? != b"put" {
        return None;
    }
    Some((pos, DupAction::Put(code, name.to_vec())))
}

/// `t1_builtin_enc`'s second form: a `dup` vector terminated by `def`.
/// Unknown tokens are skipped one word at a time, as the source does.
fn parse_builtin_dup_encoding(
    text: &[u8],
    encoding: &mut [Option<Vec<u8>>; 256],
) -> Result<(), FontError> {
    let mut pos = 0usize;
    while pos < text.len() {
        while pos < text.len() && (text[pos] == b' ' || text[pos] == b'\t') {
            pos += 1;
        }
        if pos >= text.len() {
            break;
        }
        if text[pos] == b'\n' || text[pos] == b'\r' {
            pos += 1;
            continue;
        }
        let end = text[pos..]
            .iter()
            .position(|&b| b == b'\n' || b == b'\r')
            .map(|offset| pos + offset)
            .unwrap_or(text.len());
        let line = &text[pos..end];
        if line == b"def" && (pos == 0 || matches!(text[pos - 1], b' ' | b'\t' | b'\n' | b'\r')) {
            return Ok(());
        }
        if let Some((used, action)) = parse_dup_statement(line) {
            match action {
                DupAction::Put(code, name) if valid_type1_code(code) && name != b".notdef" => {
                    encoding[code as usize] = Some(name);
                }
                DupAction::Put(..) => {}
                DupAction::Copy { from, to, count }
                    if valid_type1_code(from) && valid_type1_code(to) && count >= 0 =>
                {
                    for offset in 0..count {
                        let source = from + offset;
                        let target = to + offset;
                        if !valid_type1_code(source) || !valid_type1_code(target) {
                            break;
                        }
                        encoding[target as usize] = encoding[source as usize].clone();
                    }
                }
                DupAction::Copy { .. } => {}
            }
            pos += used;
            continue;
        }
        while pos < end && text[pos] != b' ' && text[pos] != b'\t' {
            pos += 1;
        }
    }
    Err(FontError::new("unterminated Type 1 /Encoding vector"))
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

enum UniRenderedRef<'a> {
    Numeric(u32),
    Hex(Cow<'a, [u8]>),
}

impl UniRenderedRef<'_> {
    fn into_owned(self) -> UniRendered {
        match self {
            UniRenderedRef::Numeric(code) => UniRendered::Numeric(code),
            UniRenderedRef::Hex(digits) => UniRendered::Hex(digits.into_owned()),
        }
    }
}

/// Resolve one encoding glyph name exactly like `set_glyph_unicode`.
pub fn glyph_unicode(
    name: Option<&[u8]>,
    tfm_name: &str,
    map: &crate::tounicode::GlyphToUnicode,
) -> Option<UniRendered> {
    let name = name?;
    let mut overrides = map.tfm_overrides(tfm_name);
    glyph_unicode_with_overrides(name, map, &mut overrides).map(UniRenderedRef::into_owned)
}

fn glyph_unicode_with_overrides<'a>(
    name: &'a [u8],
    map: &'a crate::tounicode::GlyphToUnicode,
    overrides: &mut crate::tounicode::TfmOverrideLookup<'a>,
) -> Option<UniRenderedRef<'a>> {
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
            match glyph_unicode_with_overrides(component, map, overrides) {
                Some(UniRenderedRef::Numeric(code)) => push_utf16be(&mut hex, code),
                Some(UniRenderedRef::Hex(digits)) => hex.extend_from_slice(&digits),
                None => {}
            }
        }
        return Some(UniRenderedRef::Hex(Cow::Owned(hex)));
    }

    if let Some(value) = overrides.get(name) {
        return mapped_value_ref(value);
    }
    if let Some(value) = map.get(name) {
        return mapped_value_ref(value);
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
                    return Some(UniRenderedRef::Numeric(last));
                }
                return Some(UniRenderedRef::Hex(Cow::Borrowed(rest)));
            }
        }
        return None;
    }
    if let Some(rest) = name.strip_prefix(b"u") {
        if (4..=6).contains(&rest.len()) {
            if let Some(code) = parse_hex(rest) {
                if (0..=0xD7FF).contains(&code) || (0xE000..=0x10FFFF).contains(&code) {
                    return Some(UniRenderedRef::Numeric(code));
                }
            }
        }
    }
    None
}

fn mapped_value_ref(value: &crate::tounicode::GlyphUnicodeValue) -> Option<UniRenderedRef<'_>> {
    use crate::tounicode::GlyphUnicodeValue;
    match value {
        GlyphUnicodeValue::Numeric(code) => Some(UniRenderedRef::Numeric(*code)),
        GlyphUnicodeValue::RawHex(digits) => Some(UniRenderedRef::Hex(Cow::Borrowed(digits))),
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

const UPPER_HEX: &[u8; 16] = b"0123456789ABCDEF";

#[inline]
fn push_hex2(out: &mut Vec<u8>, byte: u8) {
    out.extend_from_slice(&[
        UPPER_HEX[(byte >> 4) as usize],
        UPPER_HEX[(byte & 0x0f) as usize],
    ]);
}

#[inline]
fn push_hex4(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&[
        UPPER_HEX[((value >> 12) & 0x0f) as usize],
        UPPER_HEX[((value >> 8) & 0x0f) as usize],
        UPPER_HEX[((value >> 4) & 0x0f) as usize],
        UPPER_HEX[(value & 0x0f) as usize],
    ]);
}

#[inline]
fn push_utf16be(out: &mut Vec<u8>, code: u32) {
    if code <= 0xFFFF {
        push_hex4(out, code);
    } else {
        let v = code - 0x10000;
        let high = v / 0x400 + 0xD800;
        let low = v % 0x400 + 0xDC00;
        if high <= 0xFFFF {
            push_hex4(out, high);
        } else {
            use std::io::Write;
            write!(out, "{high:04X}").expect("write hex to memory");
        }
        push_hex4(out, low);
    }
}

#[inline]
fn push_lossy_utf8(out: &mut Vec<u8>, bytes: &[u8]) {
    if bytes.is_ascii() {
        out.extend_from_slice(bytes);
    } else {
        out.extend_from_slice(String::from_utf8_lossy(bytes).as_bytes());
    }
}

#[inline]
fn push_small_usize(out: &mut Vec<u8>, mut value: usize) {
    if value < 10 {
        out.push(b'0' + value as u8);
        return;
    }
    let mut digits = [0u8; 20];
    let mut n = 0usize;
    while value > 0 {
        digits[n] = b'0' + (value % 10) as u8;
        value /= 10;
        n += 1;
    }
    for &d in digits[..n].iter().rev() {
        out.push(d);
    }
}

/// `utf16be_str` (`tounicode.c:171`).
pub fn utf16be(code: u32) -> String {
    let mut out = Vec::with_capacity(8);
    push_utf16be(&mut out, code);
    // SAFETY: `push_utf16be` emits only ASCII uppercase hex digits.
    unsafe { String::from_utf8_unchecked(out) }
}

/// CMap stream bytes.  The encoding-file token is printed as its exact map
/// bytes, so the stream is not necessarily UTF-8; `Display` is only the lossy
/// diagnostic view.
pub struct CMapStream(Vec<u8>);

impl CMapStream {
    pub(crate) fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

impl std::ops::Deref for CMapStream {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.0
    }
}

impl std::fmt::Display for CMapStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(&self.0))
    }
}

impl CMapStream {
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// ASCII search used by the CMap tests.
    #[cfg(test)]
    fn contains(&self, needle: &str) -> bool {
        self.0
            .windows(needle.len())
            .any(|window| window == needle.as_bytes())
    }
}

/// Generate the complete CMap stream for one font (`write_tounicode`).
pub fn write_tounicode(
    encoding: &[Option<Vec<u8>>; 256],
    tfm_name: &str,
    enc_file: Option<&[u8]>,
    map: &crate::tounicode::GlyphToUnicode,
) -> CMapStream {
    let enc_suffix: &[u8] = match enc_file {
        Some(enc) => enc.strip_suffix(b".enc").unwrap_or(enc),
        None => b"builtin",
    };
    let mut name = Vec::with_capacity(tfm_name.len() + 1 + enc_suffix.len());
    name.extend_from_slice(tfm_name.as_bytes());
    name.push(b'-');
    name.extend_from_slice(enc_suffix);

    // `gtab[257]` in tounicode.c: the extra slot is the UNI_UNDEF sentinel
    // that bounds the lookahead at slot 255.
    let mut gtab: [Option<UniRenderedRef<'_>>; 257] = std::array::from_fn(|_| None);
    let mut overrides = map.tfm_overrides(tfm_name);
    for (entry, glyph) in gtab.iter_mut().zip(encoding) {
        if let Some(glyph) = glyph {
            *entry = glyph_unicode_with_overrides(glyph, map, &mut overrides);
        }
    }

    // range_size[i]: 0 = no entry, 1 = bfchar, >1 = bfrange run.
    let mut range_size = [0u16; 257];
    let mut i = 0;
    while i < 256 {
        if let Some(UniRenderedRef::Hex(_)) = gtab[i] {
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
                let Some(UniRenderedRef::Numeric(current)) = gtab[i] else {
                    unreachable!()
                };
                let Some(UniRenderedRef::Numeric(next)) = gtab[i + 1] else {
                    break;
                };
                if current.checked_add(1) != Some(next) || !last_byte_valid(j, i, current) {
                    break;
                }
                i += 1;
            }
            i += 1;
            range_size[j] = (i - j) as u16;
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
                i += n as usize;
            }
        }
    }

    let mut out = Vec::with_capacity(512 + 20 * (bfrange_count + bfchar_count));
    out.extend_from_slice(
        b"%!PS-Adobe-3.0 Resource-CMap\n\
          %%DocumentNeededResources: ProcSet (CIDInit)\n\
          %%IncludeResource: ProcSet (CIDInit)\n\
          %%BeginResource: CMap (TeX-",
    );
    out.extend_from_slice(&name);
    out.extend_from_slice(b"-0)\n%%Title: (TeX-");
    out.extend_from_slice(&name);
    out.extend_from_slice(b"-0 TeX ");
    out.extend_from_slice(&name);
    out.extend_from_slice(
        b" 0)\n\
          %%Version: 1.000\n\
          %%EndComments\n\
          /CIDInit /ProcSet findresource begin\n\
          12 dict begin\n\
          begincmap\n\
          /CIDSystemInfo\n\
          << /Registry (TeX)\n\
          /Ordering (",
    );
    out.extend_from_slice(&name);
    out.extend_from_slice(b")\n/Supplement 0\n>> def\n/CMapName /TeX-");
    out.extend_from_slice(&name);
    out.extend_from_slice(
        b"-0 def\n\
          /CMapType 2 def\n\
          1 begincodespacerange\n\
          <00> <FF>\n\
          endcodespacerange\n",
    );

    let mut i = 0;
    loop {
        let sub = bfrange_count.min(100);
        bfrange_count -= sub;
        push_small_usize(&mut out, sub);
        out.extend_from_slice(b" beginbfrange\n");
        for _ in 0..sub {
            while range_size[i] <= 1 && i < 256 {
                i += 1;
            }
            let n = range_size[i] as usize;
            let Some(UniRenderedRef::Numeric(code)) = gtab[i] else {
                unreachable!()
            };
            out.push(b'<');
            push_hex2(&mut out, i as u8);
            out.extend_from_slice(b"> <");
            push_hex2(&mut out, (i + n - 1) as u8);
            out.extend_from_slice(b"> <");
            push_utf16be(&mut out, code);
            out.extend_from_slice(b">\n");
            i += n;
        }
        out.extend_from_slice(b"endbfrange\n");
        if bfrange_count == 0 {
            break;
        }
    }
    i = 0;
    loop {
        let sub = bfchar_count.min(100);
        bfchar_count -= sub;
        push_small_usize(&mut out, sub);
        out.extend_from_slice(b" beginbfchar\n");
        for _ in 0..sub {
            while i < 256 {
                if range_size[i] > 1 {
                    i += range_size[i] as usize;
                } else if range_size[i] == 0 {
                    i += 1;
                } else {
                    break;
                }
            }
            out.push(b'<');
            push_hex2(&mut out, i as u8);
            out.extend_from_slice(b"> <");
            match &gtab[i] {
                Some(UniRenderedRef::Hex(digits)) => push_lossy_utf8(&mut out, digits),
                Some(UniRenderedRef::Numeric(code)) => push_utf16be(&mut out, *code),
                None => unreachable!(),
            }
            out.extend_from_slice(b">\n");
            i += 1;
        }
        out.extend_from_slice(b"endbfchar\n");
        if bfchar_count == 0 {
            break;
        }
    }
    out.extend_from_slice(
        b"endcmap\n\
          CMapName currentdict /CMap defineresource pop\n\
          end\n\
          end\n\
          %%EndResource\n\
          %%EOF\n",
    );
    CMapStream(out)
}

/// `is_last_byte_valid`: the last UTF-16 byte must not overflow a bfrange
/// when code increments.
fn last_byte_valid(first: usize, last: usize, code: u32) -> bool {
    // Both 0x10000 and the base of the low-surrogate range are multiples of
    // 256, so the final UTF-16 byte also equals the code point's low byte.
    (code & 0xff) < 255 - (last as u32 - first as u32)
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

    fn parse_map(data: &[u8]) -> FontMap {
        let mut map = FontMap::default();
        map.default_pending = false;
        let mut events = Vec::new();
        map.process_file_lines(data, MapMode::DupIgnore, false, None, &mut events);
        map
    }

    fn parse_one(line: &str) -> Option<MapEntry> {
        parse_map_line(line.as_bytes()).0
    }

    #[test]
    fn lazy_map_preserves_eager_warnings_entries_and_pins() {
        let input = b"% comment\r\n   first PS <first.pfb\r\n\
                      first Other <duplicate.pfb\n\
                      missing PS \" no closing quote\n\
                      number PS \" -1e100 SlantFont \" <number.pfb\n\
                      second\tPS \" 0.1 SlantFont \"  <second.pfb\r\
                      fallback PS \" 1 UnknownFont \" <fallback.pfb\n\
                      third T 4 <<font.ttf <font.enc\n\
                      fourth PS font.pfb";
        let file = Some("default.map");
        let mut eager = FontMap::default();
        let mut eager_events = Vec::new();
        let changed =
            eager.process_file_lines(input, MapMode::DupIgnore, false, file, &mut eager_events);
        let mut lazy_events = Vec::new();
        let parsed = ParsedDefaultMap::try_from_raw(input.to_vec(), false, file, &mut lazy_events)
            .expect("lazy map supported");
        assert_eq!(lazy_events, eager_events);
        assert!(!lazy_events.iter().any(|event| matches!(
            event, MapEvent::Warning { message, .. } if message.contains("`number'")
        )));
        assert_eq!(parsed.changed, changed);
        let mut lazy = FontMap {
            base: Some(Arc::new(parsed)),
            default_pending: false,
            ..FontMap::default()
        };
        for key in [
            "first", "missing", "number", "second", "fallback", "third", "fourth",
        ] {
            // Debug includes the full parsed entry, including exact program
            // and encoding bytes, even for an unsupported embedding mode.
            assert_eq!(
                format!("{:?}", lazy.lookup_tfm(key)),
                format!("{:?}", eager.lookup_tfm(key)),
                "{key}"
            );
        }
        assert_eq!(
            format!("{:?}", lazy.lookup_replacement("PS")),
            format!("{:?}", eager.lookup_replacement("PS"))
        );
        for (line, mode) in [
            (b"first New <replacement.pfb".as_slice(), MapMode::Replace),
            (b"second".as_slice(), MapMode::Delete),
            (b"first PS <duplicate.pfb".as_slice(), MapMode::DupIgnore),
        ] {
            assert_eq!(
                lazy.process_line(line, mode, false, None, &mut lazy_events, false),
                eager.process_line(line, mode, false, None, &mut eager_events, false)
            );
        }
        assert_eq!(lazy_events, eager_events);
    }

    #[test]
    fn map_line_selects_exact_tfm_and_reencoding() {
        let map = parse_map(
            b"cmr10 CMR10 <cmr10.pfb\necrm1000 SFRM1000 \" T1Encoding ReEncodeFont \" <cm-super-t1.enc <sfrm1000.pfb\n% comment\n",
        );
        let cmr = map.get("cmr10").unwrap();
        assert_eq!(cmr.ps_name.as_deref(), Some("CMR10"));
        assert_eq!(cmr.font_file.as_deref(), Some(b"cmr10.pfb".as_slice()));
        assert!(cmr.encoding_file.is_none());
        let ec = map.get("ecrm1000").unwrap();
        assert_eq!(
            ec.encoding_file.as_deref(),
            Some(b"cm-super-t1.enc".as_slice())
        );
        assert_eq!(ec.font_file.as_deref(), Some(b"sfrm1000.pfb".as_slice()));
        assert!(map.get("CMR10").is_none());
        assert!(cmr.included && cmr.subsetted);
    }

    #[test]
    fn map_embedding_flags_distinguish_subset_from_whole_embedding() {
        let map = parse_map(
            b"a A <a.pfb\nb B <<b.pfb\nc C << c.pfb\nd D <[d.pfb\ne E \" enc ReEncodeFont \" <e.enc <e.pfb\n",
        );
        assert!(map.get("a").unwrap().subsetted);
        assert!(map.get("a").unwrap().included);
        for tfm in ["b", "c", "d"] {
            let entry = map.get(tfm).unwrap();
            assert!(entry.included, "{tfm}");
            assert!(!entry.subsetted, "{tfm} must be whole embedding");
            assert_eq!(
                entry.font_file.as_deref(),
                Some(format!("{tfm}.pfb").as_bytes())
            );
        }
        let reencoded = map.get("e").unwrap();
        assert!(reencoded.subsetted);
        assert_eq!(
            reencoded.encoding_file.as_deref(),
            Some(b"e.enc".as_slice())
        );
        assert_eq!(reencoded.font_file.as_deref(), Some(b"e.pfb".as_slice()));
    }

    #[test]
    fn embedded_type1_map_transformations_are_accepted() {
        let map = parse_map(
            b"x X \" 0.167 SlantFont \" <x.pfb\n\
              y Y \" 1.2 ExtendFont \" <y.pfb\n\
              z Z \" -.25 SlantFont 1.2 ExtendFont \" <<z.pfb\n\
              u U \" 1.0 ExtendFont \" <u.pfb\n",
        );
        let x = map.get("x").expect("x");
        assert!(x.unsupported.is_none(), "{:?}", x.unsupported);
        assert_eq!((x.slant, x.extend), (167, 0));
        let y = map.get("y").expect("y");
        assert!(y.unsupported.is_none(), "{:?}", y.unsupported);
        assert_eq!((y.slant, y.extend), (0, 1200));
        let z = map.get("z").expect("z");
        assert!(z.unsupported.is_none(), "{:?}", z.unsupported);
        assert_eq!((z.slant, z.extend), (-250, 1200));
        assert!(!z.subsetted);
        let u = map.get("u").expect("u");
        assert!(u.unsupported.is_none(), "{:?}", u.unsupported);
        assert_eq!((u.slant, u.extend), (0, 0));
        assert_eq!(
            transformed_ps_name("NimbusRomNo9L-Regu", 0, 0),
            "NimbusRomNo9L-Regu"
        );
        assert_eq!(
            transformed_ps_name("NimbusRomNo9L-Regu", 167, 0),
            "NimbusRomNo9L-Regu-Slant_167"
        );
        assert_eq!(
            transformed_ps_name("NimbusRomNo9L-Regu", 0, 1200),
            "NimbusRomNo9L-Regu-Extend_1200"
        );
        assert_eq!(
            transformed_ps_name("NimbusRomNo9L-Regu", -250, 1200),
            "NimbusRomNo9L-Regu-Slant_-250-Extend_1200"
        );
        assert_eq!(descriptor_italic_angle(Some(0.0), 167, 0), -9);
        assert_eq!(descriptor_italic_angle(Some(0.0), 168, 0), -10);
        assert_eq!(descriptor_italic_angle(Some(0.0), -250, 0), 14);
        assert_eq!(descriptor_italic_angle(Some(-15.5), 167, 1200), -25);
        assert_eq!(descriptor_italic_angle(Some(-15.5), 0, 1200), 0);
        assert_eq!(descriptor_italic_angle(Some(-15.5), 0, 0), -15);
        assert_eq!(descriptor_italic_angle(None, 167, 0), 0);
    }

    #[test]
    fn map_errors_are_deferred_to_the_selected_font() {
        let map = parse_map(
            b"ttf T \" T1Encoding ReEncodeFont \" <e.enc <s.ttf\ncmr10 CMR10 <cmr10.pfb\n",
        );
        assert!(map.get("cmr10").is_some());
        assert!(map.error_for("ttf").is_some());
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
        let cmap = write_tounicode(
            &encoding,
            "ecrm1000",
            Some(b"cm-super-t1.enc".as_slice()),
            &map,
        );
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
        let cmap = write_tounicode(
            &encoding,
            "ecrm1000",
            Some(b"cm-super-t1.enc".as_slice()),
            &map,
        );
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
    fn builtin_encoding_accepts_source_adjacent_dup_and_copy_forms() {
        // Installed txfonts spell `dup <code>/<name> put` without a space;
        // `writet1.c` scans that with `sscanf(p, "dup %i%255s put")`.
        // Several statements may share a line, and `readonly def` ends the
        // vector.  Unknown words are skipped, as in the source.
        let adjacent = b"/Encoding 256 array\n\
0 1 255 {1 index exch /.notdef put} for\n\
dup 0/Gamma put\n\
dup 1 /Delta put\n\
dup 2/Theta put dup 3/Lambda put\n\
noise words here\n\
readonly def\n\
/FontType 1 def\n";
        let encoding = parse_builtin_encoding(adjacent).unwrap();
        assert_eq!(encoding[0].as_deref(), Some(b"Gamma".as_slice()));
        assert_eq!(encoding[1].as_deref(), Some(b"Delta".as_slice()));
        assert_eq!(encoding[2].as_deref(), Some(b"Theta".as_slice()));
        assert_eq!(encoding[3].as_deref(), Some(b"Lambda".as_slice()));
        assert!(encoding[4].is_none());

        // The two source copy forms: `dup dup <to> exch <from> get put`
        // and `dup dup <from> <size> getinterval <to> exch putinterval`.
        let copies = b"/Encoding 256 array\n\
0 1 255 {1 index exch /.notdef put} for\n\
dup 0/Gamma put\n\
dup 1/Delta put\n\
dup 5/Q put\n\
dup dup 9 exch 5 get put\n\
dup dup 0 2 getinterval 10 exch putinterval\n\
def\n";
        let encoding = parse_builtin_encoding(copies).unwrap();
        assert_eq!(encoding[5].as_deref(), Some(b"Q".as_slice()));
        assert_eq!(encoding[9].as_deref(), Some(b"Q".as_slice()));
        assert_eq!(encoding[10].as_deref(), Some(b"Gamma".as_slice()));
        assert_eq!(encoding[11].as_deref(), Some(b"Delta".as_slice()));
        assert!(encoding[2].is_none());
    }

    #[test]
    fn builtin_encoding_source_errors_stay_visible() {
        // A predefined encoding other than StandardEncoding is a source
        // failure, not a silently empty vector.
        let unknown = parse_builtin_encoding(b"/Encoding ISOLatin1Encoding def\n");
        assert!(
            unknown
                .unwrap_err()
                .0
                .contains("unknown predefined encoding")
        );

        // The source reads lines until the terminating `def`; a truncated
        // program remains a visible error.
        let truncated = parse_builtin_encoding(b"/Encoding 256 array\ndup 0/A put\n");
        assert!(
            truncated
                .unwrap_err()
                .0
                .contains("unterminated Type 1 /Encoding")
        );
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
        let first = parse_map(b"cmr10 CMR10 <cmr10.pfb\nother CMR10 <cmbx10.pfb\n");
        assert_eq!(
            first
                .replacement_entry("CMR10")
                .unwrap()
                .font_file
                .as_deref(),
            Some(b"cmr10.pfb".as_slice())
        );
        let reversed = parse_map(b"other CMR10 <cmbx10.pfb\ncmr10 CMR10 <cmr10.pfb\n");
        assert_eq!(
            reversed
                .replacement_entry("CMR10")
                .unwrap()
                .font_file
                .as_deref(),
            Some(b"cmbx10.pfb".as_slice())
        );
        // A duplicate TFM line exits avl_do_entry before the ps link, so it
        // cannot smuggle a second PostScript alias into replacement.
        let duplicate_tfm = parse_map(b"cmr10 CMR10 <cmr10.pfb\ncmr10 CMBX10 <cmbx10.pfb\n");
        assert_eq!(
            duplicate_tfm
                .replacement_entry("CMR10")
                .unwrap()
                .font_file
                .as_deref(),
            Some(b"cmr10.pfb".as_slice())
        );
        assert!(duplicate_tfm.replacement_entry("CMBX10").is_none());
        // ps_tree only receives embedded Type1 font files.
        let non_type1 = parse_map(b"t CMR10 <cmr10.ttf\np CMR10 <cmr10.pfb\n");
        assert_eq!(
            non_type1
                .replacement_entry("CMR10")
                .unwrap()
                .font_file
                .as_deref(),
            Some(b"cmr10.pfb".as_slice())
        );
        let noembed = parse_map(b"a CMR10 cmr10.pfb\n");
        assert!(noembed.replacement_entry("CMR10").is_none());
        assert!(noembed.error_for("a").is_some());
    }

    #[test]
    fn map_file_fields_keep_exact_bytes_and_do_not_collide() {
        let map = parse_map(
            b"a A <caf\xe9.pfb\nb B <caf\xff.pfb\nc C \" T1Encoding ReEncodeFont \" <caf\xe9.enc <caf\xe9.pfb\n",
        );
        let a = map.get("a").unwrap();
        let b = map.get("b").unwrap();
        let c = map.get("c").unwrap();
        assert_eq!(a.font_file.as_deref(), Some(b"caf\xe9.pfb".as_slice()));
        assert_eq!(b.font_file.as_deref(), Some(b"caf\xff.pfb".as_slice()));
        assert_eq!(c.encoding_file.as_deref(), Some(b"caf\xe9.enc".as_slice()));
        // Both names collapse to the same replacement-character text, so a
        // lossy string key would merge two distinct source programs.
        assert_eq!(a.font_file_display(), b.font_file_display());
        assert_ne!(a.program_key(), b.program_key());
        assert_ne!(a.descriptor_key(), b.descriptor_key());
    }

    #[test]
    fn failed_replacement_probe_does_not_pin_but_selection_does() {
        // `lookup_fontmap` only probes; source pins an entry when a valid
        // replacement program is actually selected.  A failed probe must
        // leave the entry mutable for a later = or -.
        let mut probe = parse_map(b"cmr10 CMR10 <missing.pfb\n");
        assert!(probe.replacement_entry("CMR10").is_some());
        let mut events = Vec::new();
        let replacement = parse_one("cmr10 CMR10 <cmbx10.pfb").unwrap();
        assert!(probe.do_entry(replacement, MapMode::Replace, false, None, &mut events));
        assert_eq!(
            probe.get("cmr10").unwrap().font_file.as_deref(),
            Some(b"cmbx10.pfb".as_slice())
        );
        assert!(events.is_empty(), "{events:?}");

        // A failed probe also leaves a later delete permitted.
        let mut probe_delete = parse_map(b"cmr10 CMR10 <missing.pfb\n");
        assert!(probe_delete.replacement_entry("CMR10").is_some());
        let mut events = Vec::new();
        let deletion = parse_one("cmr10 CMR10 <missing.pfb").unwrap();
        assert!(probe_delete.do_entry(deletion, MapMode::Delete, false, None, &mut events));
        assert!(probe_delete.get("cmr10").is_none());
        assert!(events.is_empty(), "{events:?}");

        // A successfully selected replacement is pinned exactly like
        // `fmlookup`: later = and - are refused with the source warning.
        let mut selected = parse_map(b"cmr10 CMR10 <cmr10.pfb\n");
        assert!(selected.lookup_replacement("CMR10").is_some());
        let mut events = Vec::new();
        let replacement = parse_one("cmr10 CMR10 <cmbx10.pfb").unwrap();
        assert!(!selected.do_entry(replacement, MapMode::Replace, false, None, &mut events));
        assert!(matches!(
            &events[0],
            MapEvent::Warning { message, .. }
                if message.contains("has been used, replace/delete not allowed")
        ));
        assert_eq!(
            selected.get("cmr10").unwrap().font_file.as_deref(),
            Some(b"cmr10.pfb".as_slice())
        );
        let mut events = Vec::new();
        let deletion = parse_one("cmr10 CMR10 <cmr10.pfb").unwrap();
        assert!(!selected.do_entry(deletion, MapMode::Delete, false, None, &mut events));
        assert!(matches!(
            &events[0],
            MapEvent::Warning { message, .. }
                if message.contains("has been used, replace/delete not allowed")
        ));
        assert!(selected.get("cmr10").is_some());
    }

    #[test]
    fn replace_and_delete_follow_source_link_lifetimes() {
        let mut map = parse_map(b"cmr10 CMR10 <cmr10.pfb\n");
        let mut events = Vec::new();
        let replacement = parse_one("cmr10 CMBX10 <cmbx10.pfb").unwrap();
        assert!(map.do_entry(replacement, MapMode::Replace, false, None, &mut events));
        assert_eq!(
            map.get("cmr10").unwrap().font_file.as_deref(),
            Some(b"cmbx10.pfb".as_slice())
        );
        // The old ps link outlives its TFM link, exactly as avl_do_entry's
        // two trees do.
        assert_eq!(
            map.replacement_entry("CMR10").unwrap().font_file.as_deref(),
            Some(b"cmr10.pfb".as_slice())
        );
        let deletion = parse_one("cmr10 CMBX10 <cmbx10.pfb").unwrap();
        assert!(map.do_entry(deletion, MapMode::Delete, false, None, &mut events));
        assert!(map.get("cmr10").is_none());
        assert!(map.replacement_entry("CMBX10").is_none());
        assert!(map.replacement_entry("CMR10").is_some());
    }

    #[test]
    fn used_map_entries_refuse_replace_and_delete_with_source_warning() {
        let mut map = parse_map(b"cmr10 CMR10 <cmr10.pfb\n");
        assert!(map.lookup_tfm("cmr10").is_some());
        let mut events = Vec::new();
        let replacement = parse_one("cmr10 CMBX10 <cmbx10.pfb").unwrap();
        assert!(!map.do_entry(replacement, MapMode::Replace, false, None, &mut events));
        assert_eq!(
            map.get("cmr10").unwrap().font_file.as_deref(),
            Some(b"cmr10.pfb".as_slice())
        );
        assert!(matches!(
            &events[0],
            MapEvent::Warning { message, .. }
                if message.contains("has been used, replace/delete not allowed")
        ));
        let mut events = Vec::new();
        let deletion = parse_one("cmr10 CMR10 <cmr10.pfb").unwrap();
        assert!(!map.do_entry(deletion, MapMode::Delete, false, None, &mut events));
        assert!(map.get("cmr10").is_some());
    }

    #[test]
    fn duplicate_tfm_warns_once_unless_suppressed() {
        let mut map = parse_map(b"cmr10 CMR10 <cmr10.pfb\n");
        let mut events = Vec::new();
        let duplicate = parse_one("cmr10 CMR10 <cmbx10.pfb").unwrap();
        assert!(!map.do_entry(
            duplicate,
            MapMode::DupIgnore,
            false,
            Some("x.map"),
            &mut events
        ));
        assert!(matches!(
            &events[0],
            MapEvent::Warning { file: Some(file), message }
                if file == "x.map" && message.contains("already exists, duplicates ignored")
        ));
        let mut events = Vec::new();
        let duplicate = parse_one("cmr10 CMR10 <cmbx10.pfb").unwrap();
        map.do_entry(
            duplicate,
            MapMode::DupIgnore,
            true,
            Some("x.map"),
            &mut events,
        );
        assert!(events.is_empty());
    }

    #[test]
    fn bare_map_operation_blocks_the_pending_default_map() {
        let mut cache = FontCache::default();
        assert!(cache.map.default_pending);
        let events = cache.map_operation(false, b"", false);
        assert!(events.is_empty());
        assert!(!cache.map.default_pending);
    }

    #[test]
    fn replacement_lookup_obeys_source_slant_extend_suffix() {
        let map = parse_map(b"cmr10 CMR10 <cmr10.pfb\nsl CMR10 \" 0.167 SlantFont \" <cmr10.pfb\n");
        assert_eq!(
            map.replacement_entry("CMR10-Slant_167")
                .unwrap()
                .font_file
                .as_deref(),
            Some(b"cmr10.pfb".as_slice())
        );
        assert!(
            map.replacement_entry("CMR10-Slant_167")
                .unwrap()
                .unsupported
                .is_none()
        );
        assert_eq!(
            (
                map.replacement_entry("CMR10-Slant_167").unwrap().slant,
                map.replacement_entry("CMR10-Slant_167").unwrap().extend
            ),
            (167, 0)
        );
        assert_eq!(
            map.replacement_entry("ABCDEF+CMR10-Slant_167")
                .unwrap()
                .tfm_name,
            "sl"
        );
    }

    #[test]
    fn subset_cache_key_distinguishes_slant_and_extend() {
        let base = SubsetCacheKey {
            pfb_sha256: [7; 32],
            pfb_len: 1024,
            all_glyphs: false,
            tag: "ABCDEF".to_string(),
            glyphs: vec![b"A".to_vec()],
            slant: 0,
            extend: 0,
        };
        let slanted = SubsetCacheKey {
            slant: 167,
            ..base.clone()
        };
        let extended = SubsetCacheKey {
            extend: 1200,
            ..base.clone()
        };
        let both = SubsetCacheKey {
            slant: 167,
            extend: 1200,
            ..base.clone()
        };
        assert_ne!(base, slanted);
        assert_ne!(base, extended);
        assert_ne!(slanted, extended);
        assert_ne!(slanted, both);
    }

    #[test]
    fn pk_map_entries_and_cache_keys_are_supported_and_distinct() {
        let map = parse_map(b"dsrom12\n");
        let entry = map.get("dsrom12").expect("bare PK map entry");
        assert_eq!(entry.format, MapFormat::Pk);
        assert!(entry.unsupported.is_none(), "{:?}", entry.unsupported);

        let k600 = PkFaceCacheKey {
            pk_sha256: [1; 32],
            pk_len: 5088,
            tfm_name: "dsrom12".to_string(),
            pk_resolution: 600,
            dpi: 600,
        };
        let k720 = PkFaceCacheKey {
            dpi: 720,
            ..k600.clone()
        };
        let k300 = PkFaceCacheKey {
            pk_resolution: 300,
            ..k600.clone()
        };
        assert_ne!(k600, k720);
        assert_ne!(k600, k300);
    }

    #[test]
    fn byte_bounded_cache_enforces_key_and_value_byte_cap_and_fifo_eviction() {
        let overhead = ByteBoundedCache::<DeflateStreamCacheKey, Arc<[u8]>>::entry_overhead();
        // Allow at most 2 entries of 100 payload bytes each (accounting for keys + overhead).
        let cap_bytes = 2 * (overhead + 100);
        let mut cache = ByteBoundedCache::<DeflateStreamCacheKey, Arc<[u8]>>::new(16, cap_bytes);
        let mk_key = |id: u8| DeflateStreamCacheKey {
            sha256: [id; 32],
            len: 100,
            level: 9,
        };

        assert!(cache.insert(mk_key(1), Arc::from(vec![1u8; 100]), 100));
        assert!(cache.insert(mk_key(2), Arc::from(vec![2u8; 100]), 100));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.used_bytes(), cap_bytes);

        // Oversized single entry is refused without evicting live entries.
        assert!(!cache.insert(mk_key(99), Arc::from(vec![9u8; cap_bytes]), cap_bytes));
        assert_eq!(cache.len(), 2);
        assert!(cache.get(&mk_key(1)).is_some());
        assert!(cache.get(&mk_key(2)).is_some());

        // Inserting a 3rd entry evicts FIFO oldest (key 1) and stays <= cap_bytes.
        assert!(cache.insert(mk_key(3), Arc::from(vec![3u8; 100]), 100));
        assert_eq!(cache.len(), 2);
        assert!(cache.used_bytes() <= cap_bytes);
        assert!(cache.get(&mk_key(1)).is_none());
        assert!(cache.get(&mk_key(2)).is_some());
        assert!(cache.get(&mk_key(3)).is_some());

        // Updating an existing key with a larger payload evicts older entries accurately.
        let bigger = cap_bytes - overhead;
        assert!(cache.insert(mk_key(2), Arc::from(vec![22u8; bigger]), bigger));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.used_bytes(), cap_bytes);
        assert_eq!(cache.get(&mk_key(2)).unwrap().len(), bigger);
        assert!(cache.get(&mk_key(3)).is_none());
    }

    #[test]
    fn shared_stream_body_clones_share_payload_allocation_for_general_streams_and_snapshots() {
        use crate::pdf::object::{ObjectBody, ObjectStore, PdfObjectKind};

        let cache = PdfResourceCache::new_handle();
        let input: Vec<u8> = b"BT /F1 10 Tf (Shared immutable stream payload) Tj ET\n"
            .iter()
            .copied()
            .cycle()
            .take(8192)
            .collect();

        // Miss populates cache and returns SharedStream; hit returns SharedStream
        // sharing the EXACT same Arc<[u8]> allocation (zero payload copy).
        let body1 = ObjectBody::stream_with_cache(
            Cow::Borrowed(&input),
            b"/X 1\n".to_vec(),
            6,
            None,
            Some(&cache),
        )
        .expect("miss stream");
        let body2 = ObjectBody::stream_with_cache(
            Cow::Borrowed(&input),
            b"/X 2\n".to_vec(),
            6,
            None,
            Some(&cache),
        )
        .expect("hit stream");
        let (p1, p2) = match (&body1, &body2) {
            (ObjectBody::SharedStream(s1), ObjectBody::SharedStream(s2)) => {
                (s1.payload_arc(), s2.payload_arc())
            }
            other => panic!("expected SharedStream variants, got {other:?}"),
        };
        assert!(
            Arc::ptr_eq(&p1, &p2),
            "cached stream hit must share immutable Arc<[u8]> backing with zero payload copy"
        );
        // Verify exact byte-for-byte serialization parity with stream_body_with_header.
        let expected1 = crate::pdf::stream_body_with_header(&p1, "/Filter /FlateDecode", b"/X 1\n");
        let expected2 = crate::pdf::stream_body_with_header(&p2, "/Filter /FlateDecode", b"/X 2\n");
        assert_eq!(body1.to_vec().unwrap(), expected1);
        assert_eq!(body2.to_vec().unwrap(), expected2);

        // Snapshot clones of ObjectStore must share the exact same Arc<[u8]>
        // without duplicating payload bytes across retained checkpoints.
        let mut store = ObjectStore::new();
        let id = store.reserve(PdfObjectKind::Other);
        store.put_standalone_body(id, body2);
        let snap1 = store.clone();
        let snap2 = store.clone();
        assert_eq!(snap1.object_body(id).as_deref(), Some(expected2.as_slice()));
        assert_eq!(snap2.object_body(id).as_deref(), Some(expected2.as_slice()));
        // Total strong refs: cache (1) + body1 (1) + store (1) + snap1 (1) + snap2 (1) + p1 (1) + p2 (1) = 7.
        assert_eq!(Arc::strong_count(&p1), 7);
    }

    #[test]
    fn pending_png_queue_enforces_dedup_metadata_and_mixed_sync_async_byte_bounds() {
        let mk_key = |id: u8| PngEncodedCacheKey {
            png_sha256: [id; 32],
            png_len: 1024,
            major: 1,
            minor: 5,
            hicolor: true,
            apply_gamma: false,
            compress_level: 9,
        };
        let mk_mixed = |id: u8, sync_bytes: usize| PendingPngCacheCapture {
            key: mk_key(id),
            width: 32,
            height: 32,
            bits_per_component: 8,
            needs_group: true,
            colorspace: PendingPngColorSpace::Rgb,
            data_stream: PendingPngStream::Ready(Arc::from(vec![id; sync_bytes])),
            data_filter: "/Filter /FlateDecode",
            smask: Some((
                PendingPngStream::Deferred(Arc::new(crate::pdf::worker::DeferredBody::default())),
                "/Filter /FlateDecode",
            )),
        };

        let sample = mk_mixed(1, 1000);
        let one_cost = sample.accounted_bytes();
        // Overhead includes metadata + deferred struct size beyond the 1000 sync bytes.
        assert!(one_cost > 1000);

        let mut queue = PendingPngQueue::new(4, one_cost * 2);
        assert!(queue.push(sample));
        // Duplicate key is rejected without consuming extra slots or bytes.
        assert!(!queue.push(mk_mixed(1, 1000)));
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.used_bytes(), one_cost);

        // Oversized single entry is refused without evicting live pending entries.
        assert!(!queue.push(mk_mixed(99, one_cost * 2)));
        assert_eq!(queue.len(), 1);
        assert!(queue.contains_key(&mk_key(1)));

        // Pushing 2nd fills cap; pushing 3rd evicts FIFO oldest (key 1).
        assert!(queue.push(mk_mixed(2, 1000)));
        assert_eq!(queue.len(), 2);
        assert_eq!(queue.used_bytes(), one_cost * 2);
        assert!(queue.push(mk_mixed(3, 1000)));
        assert_eq!(queue.len(), 2);
        assert!(queue.used_bytes() <= one_cost * 2);
        assert!(!queue.contains_key(&mk_key(1)));
        assert!(queue.contains_key(&mk_key(2)));
        assert!(queue.contains_key(&mk_key(3)));

        let drained = queue.drain_all();
        assert_eq!(drained.len(), 2);
        assert_eq!(queue.len(), 0);
        assert_eq!(queue.used_bytes(), 0);
    }

    #[test]
    fn write_tounicode_differential_preserves_exact_bytes_and_edge_cases() {
        use crate::tounicode::{GlyphToUnicode, GlyphUnicodeValue};
        use std::collections::BTreeMap;
        use std::io::Write;

        fn ref_utf16be(code: u32) -> String {
            if code <= 0xFFFF {
                format!("{code:04X}")
            } else {
                let v = code - 0x10000;
                let high = v / 0x400 + 0xD800;
                let low = v % 0x400 + 0xDC00;
                format!("{high:04X}{low:04X}")
            }
        }

        fn ref_resolve(
            name: &[u8],
            tfm_name: &str,
            map: &BTreeMap<Vec<u8>, GlyphUnicodeValue>,
        ) -> Option<UniRendered> {
            if name == b".notdef" {
                return None;
            }
            let name = match name.iter().position(|&b| b == b'.') {
                Some(p) => &name[..p],
                None => name,
            };
            if name.is_empty() {
                return None;
            }
            if name.contains(&b'_') {
                let mut hex = Vec::new();
                for component in name.split(|&b| b == b'_') {
                    match ref_resolve(component, tfm_name, map) {
                        Some(UniRendered::Numeric(code)) => {
                            hex.extend_from_slice(ref_utf16be(code).as_bytes());
                        }
                        Some(UniRendered::Hex(digits)) => hex.extend(digits),
                        None => {}
                    }
                }
                return Some(UniRendered::Hex(hex));
            }
            let mut qualified = format!("tfm:{tfm_name}/").into_bytes();
            qualified.extend_from_slice(name);
            let mv = |v: &GlyphUnicodeValue| match v {
                GlyphUnicodeValue::Numeric(c) => Some(UniRendered::Numeric(*c)),
                GlyphUnicodeValue::RawHex(d) => Some(UniRendered::Hex(d.clone())),
                GlyphUnicodeValue::Undefined => None,
            };
            if let Some(v) = map.get(&qualified) {
                return mv(v);
            }
            if let Some(v) = map.get(name) {
                return mv(v);
            }
            if let Some(rest) = name.strip_prefix(b"uni") {
                if !rest.is_empty() && rest.len() % 4 == 0 {
                    let mut ok = true;
                    let mut last = 0u32;
                    for chunk in rest.chunks(4) {
                        match parse_hex(chunk) {
                            Some(code)
                                if (0..=0xD7FF).contains(&code)
                                    || (0xE000..=0xFFFF).contains(&code) =>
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
                        return Some(if rest.len() == 4 {
                            UniRendered::Numeric(last)
                        } else {
                            UniRendered::Hex(rest.to_vec())
                        });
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

        fn ref_write_tounicode(
            encoding: &[Option<Vec<u8>>; 256],
            tfm_name: &str,
            enc_file: Option<&[u8]>,
            map: &BTreeMap<Vec<u8>, GlyphUnicodeValue>,
        ) -> Vec<u8> {
            let mut name = tfm_name.as_bytes().to_vec();
            name.push(b'-');
            match enc_file {
                Some(enc) => name.extend_from_slice(enc.strip_suffix(b".enc").unwrap_or(enc)),
                None => name.extend_from_slice(b"builtin"),
            }
            let mut gtab: [Option<UniRendered>; 257] = std::array::from_fn(|_| None);
            for (entry, glyph) in gtab.iter_mut().zip(encoding) {
                if let Some(glyph) = glyph {
                    *entry = ref_resolve(glyph, tfm_name, map);
                }
            }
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
            let (mut bfrange_count, mut bfchar_count) = (0usize, 0usize);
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
            let mut out = Vec::new();
            write!(&mut out, "%!PS-Adobe-3.0 Resource-CMap\n").unwrap();
            write!(&mut out, "%%DocumentNeededResources: ProcSet (CIDInit)\n").unwrap();
            write!(&mut out, "%%IncludeResource: ProcSet (CIDInit)\n").unwrap();
            out.extend_from_slice(b"%%BeginResource: CMap (TeX-");
            out.extend_from_slice(&name);
            out.extend_from_slice(b"-0)\n%%Title: (TeX-");
            out.extend_from_slice(&name);
            out.extend_from_slice(b"-0 TeX ");
            out.extend_from_slice(&name);
            out.extend_from_slice(b" 0)\n");
            write!(&mut out, "%%Version: 1.000\n").unwrap();
            write!(&mut out, "%%EndComments\n").unwrap();
            write!(
                &mut out,
                "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n"
            )
            .unwrap();
            write!(&mut out, "/CIDSystemInfo\n<< /Registry (TeX)\n").unwrap();
            out.extend_from_slice(b"/Ordering (");
            out.extend_from_slice(&name);
            out.extend_from_slice(b")\n/Supplement 0\n>> def\n");
            out.extend_from_slice(b"/CMapName /TeX-");
            out.extend_from_slice(&name);
            out.extend_from_slice(b"-0 def\n/CMapType 2 def\n");
            write!(
                &mut out,
                "1 begincodespacerange\n<00> <FF>\nendcodespacerange\n"
            )
            .unwrap();
            i = 0;
            loop {
                let sub = bfrange_count.min(100);
                bfrange_count -= sub;
                write!(&mut out, "{sub} beginbfrange\n").unwrap();
                for _ in 0..sub {
                    while range_size[i] <= 1 && i < 256 {
                        i += 1;
                    }
                    let n = range_size[i];
                    let Some(UniRendered::Numeric(code)) = gtab[i] else {
                        unreachable!()
                    };
                    write!(
                        &mut out,
                        "<{:02X}> <{:02X}> <{}>\n",
                        i,
                        i + n - 1,
                        ref_utf16be(code)
                    )
                    .unwrap();
                    i += n;
                }
                write!(&mut out, "endbfrange\n").unwrap();
                if bfrange_count == 0 {
                    break;
                }
            }
            i = 0;
            loop {
                let sub = bfchar_count.min(100);
                bfchar_count -= sub;
                write!(&mut out, "{sub} beginbfchar\n").unwrap();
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
                            write!(&mut out, "<{i:02X}> <{}>\n", String::from_utf8_lossy(digits))
                                .unwrap();
                        }
                        Some(UniRendered::Numeric(code)) => {
                            write!(&mut out, "<{i:02X}> <{}>\n", ref_utf16be(*code)).unwrap();
                        }
                        None => unreachable!(),
                    }
                    i += 1;
                }
                write!(&mut out, "endbfchar\n").unwrap();
                if bfchar_count == 0 {
                    break;
                }
            }
            write!(
                &mut out,
                "endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n"
            )
            .unwrap();
            write!(&mut out, "%%EndResource\n%%EOF\n").unwrap();
            out
        }

        // 1. Differential check on arbitrary utf16be u32 values including >= 0xA10000 and u32::MAX.
        for code in [
            0u32,
            1,
            0x0041,
            0xD7FF,
            0xD800,
            0xDFFF,
            0xE000,
            0xFFFF,
            0x10000,
            0x1F600,
            0x10FFFF,
            0xA0FFFF,
            0xA10000,
            0xA10001,
            0xA10400,
            0x1000000,
            u32::MAX - 1,
            u32::MAX,
        ] {
            assert_eq!(utf16be(code), ref_utf16be(code), "utf16be({code:#X})");
        }

        // 2. Build a raw bincode-restored map containing invalid UTF-8 RawHex,
        // arbitrary out-of-range Numeric (>= 0xA10000 and u32::MAX), Undefined
        // blockers, and TFM overrides; test BOTH Owned and Packed storage.
        let mut raw_entries: BTreeMap<Vec<u8>, GlyphUnicodeValue> = BTreeMap::new();
        raw_entries.insert(b"A".to_vec(), GlyphUnicodeValue::Numeric(0x0041));
        raw_entries.insert(b"B".to_vec(), GlyphUnicodeValue::Numeric(0x0042));
        raw_entries.insert(b"C".to_vec(), GlyphUnicodeValue::Numeric(0x0043));
        raw_entries.insert(b"badutf8".to_vec(), GlyphUnicodeValue::RawHex(vec![0xFF, b'0', 0x80, 0xFE, b'A']));
        raw_entries.insert(b"part1".to_vec(), GlyphUnicodeValue::RawHex(vec![0xC3]));
        raw_entries.insert(b"part2".to_vec(), GlyphUnicodeValue::RawHex(vec![0xA9]));
        raw_entries.insert(b"emptyraw".to_vec(), GlyphUnicodeValue::RawHex(Vec::new()));
        raw_entries.insert(b"high1".to_vec(), GlyphUnicodeValue::Numeric(0xA10000));
        raw_entries.insert(b"high2".to_vec(), GlyphUnicodeValue::Numeric(0xA10001));
        raw_entries.insert(b"maxminus1".to_vec(), GlyphUnicodeValue::Numeric(u32::MAX - 1));
        raw_entries.insert(b"maxval".to_vec(), GlyphUnicodeValue::Numeric(u32::MAX));
        raw_entries.insert(b"blocked".to_vec(), GlyphUnicodeValue::Undefined);
        raw_entries.insert(b"uni0041".to_vec(), GlyphUnicodeValue::Undefined);
        raw_entries.insert(b"tfm:edgefont/A".to_vec(), GlyphUnicodeValue::Numeric(0x1F600));
        raw_entries.insert(b"tfm:edgefont/uni0042".to_vec(), GlyphUnicodeValue::Undefined);
        raw_entries.insert(b"tfm:edgefont/badutf8".to_vec(), GlyphUnicodeValue::RawHex(vec![0x80, 0xFF]));
        let long_tfm = "longtfm_".repeat(20);
        raw_entries.insert(
            format!("tfm:{long_tfm}/B").into_bytes(),
            GlyphUnicodeValue::RawHex(b"00420043".to_vec()),
        );
        // Add > 120 distinct non-contiguous entries to exercise > 100 bfchar chunking.
        for k in 0..130u32 {
            raw_entries.insert(
                format!("m{k}").into_bytes(),
                GlyphUnicodeValue::Numeric(0x0100 + k * 2),
            );
        }

        let wire = bincode::serialize(&raw_entries).expect("serialize raw btree");
        let owned_map: GlyphToUnicode = bincode::deserialize(&wire).expect("deserialize owned");
        let mut reader = crate::dump::SliceBincodeReader::new(&wire);
        let packed_map = GlyphToUnicode::read_format(&mut reader).expect("read_format packed");

        let mut encoding: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        let samples: &[&[u8]] = &[
            b".notdef",
            b".leadingdot",
            b"A",
            b"B.sc",
            b"C.alt.2",
            b"badutf8",
            b"part1_part2",
            b"badutf8_A",
            b"emptyraw",
            b"high1",
            b"high2",
            b"maxminus1",
            b"maxval",
            b"blocked",
            b"uni0041",
            b"uni0042",
            b"uni00430044",
            b"uniD800",
            b"uni123",
            b"uniZZZZ",
            b"u0045",
            b"u1F601",
            b"u10FFFF",
            b"u110000",
            b"uD800",
            b"u123",
            b"u0000001",
            b"unknown_unknown",
            b"A_high1_maxval_badutf8",
        ];
        for (idx, &s) in samples.iter().enumerate() {
            encoding[idx] = Some(s.to_vec());
        }
        for k in 0..130usize {
            encoding[60 + k] = Some(format!("m{k}").into_bytes());
        }
        // Also test last-byte boundary run (0x00FE, 0x00FF, 0x0100) at slots 200..203.
        encoding[200] = Some(b"uni00FE".to_vec());
        encoding[201] = Some(b"uni00FF".to_vec());
        encoding[202] = Some(b"uni0100".to_vec());

        let empty_enc: [Option<Vec<u8>>; 256] = std::array::from_fn(|_| None);
        for (tfm, enc_file, enc) in [
            ("edgefont", Some(b"t1.enc".as_slice()), &encoding),
            ("edgefont", Some(b"raw\xff\xfe.enc".as_slice()), &encoding),
            ("edgefont", None, &encoding),
            ("no_overrides", Some(b"plain".as_slice()), &encoding),
            (long_tfm.as_str(), Some(b"long.enc".as_slice()), &encoding),
            ("edgefont", None, &empty_enc),
        ] {
            let expected = ref_write_tounicode(enc, tfm, enc_file, &raw_entries);
            let got_owned = write_tounicode(enc, tfm, enc_file, &owned_map);
            let got_packed = write_tounicode(enc, tfm, enc_file, &packed_map);
            assert_eq!(got_owned.as_bytes(), expected.as_slice(), "owned mismatch tfm={tfm}");
            assert_eq!(got_packed.as_bytes(), expected.as_slice(), "packed mismatch tfm={tfm}");
            for slot in enc.iter().flatten() {
                assert_eq!(
                    glyph_unicode(Some(slot), tfm, &owned_map),
                    ref_resolve(slot, tfm, &raw_entries)
                );
                assert_eq!(
                    glyph_unicode(Some(slot), tfm, &packed_map),
                    ref_resolve(slot, tfm, &raw_entries)
                );
            }
        }
    }
}
