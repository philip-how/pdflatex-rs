//! The `ls-R` filename database.
//!
//! Parsing follows the documented `ls -R` format: directory headers start
//! with `/`, `./` or `../` and end with `:`; every other line is an entry in
//! the most recent directory.  Directories whose names start with a dot are
//! ignored, as are entries that name a directory.
//!
//! All directory and filename slices are stored as compact `(start, len)` byte
//! spans into a single owned `ls-R` text buffer, backed by flat open-addressed
//! index tables and intrusive linked lists.  This avoids per-entry heap
//! `String`/`Vec` allocations on cold startup and process teardown while
//! preserving exact kpathsea directory-tree and BFS ranking semantics.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

const EMPTY_SLOT: u32 = u32::MAX;
const FX_SEED: u64 = 0x517c_c1b7_2722_0a95;

#[inline]
fn fx_mix(h: u64, word: u64) -> u64 {
    (h.rotate_left(5) ^ word).wrapping_mul(FX_SEED)
}

#[inline]
fn finish_hash(h: u64) -> u64 {
    // The tables mask off the low bits. Bring higher bits of the product
    // into those bits to reduce clustering for similar filenames.
    h.rotate_left(26)
}

#[inline]
fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = bytes.len() as u64;
    let mut chunks = bytes.chunks_exact(8);
    for chunk in &mut chunks {
        let word = u64::from_ne_bytes(chunk.try_into().unwrap());
        h = fx_mix(h, word);
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut tail = 0u64;
        for (i, &b) in rem.iter().enumerate() {
            tail |= (b as u64) << (i * 8);
        }
        h = fx_mix(h, tail);
    }
    finish_hash(h)
}

#[inline]
fn hash_joined(dir: &str, name: &str) -> u64 {
    if dir.is_empty() {
        return hash_bytes(name.as_bytes());
    }
    if name.is_empty() {
        return hash_bytes(dir.as_bytes());
    }
    // Hash `dir + "/" + name` identically to `hash_bytes` without allocating.
    let total_len = dir.len() + 1 + name.len();
    let mut h = total_len as u64;
    let mut buf = [0u8; 8];
    let mut fill = 0usize;
    for part in [dir.as_bytes(), b"/" as &[u8], name.as_bytes()] {
        let mut p = part;
        if fill > 0 {
            let need = 8 - fill;
            let take = need.min(p.len());
            buf[fill..fill + take].copy_from_slice(&p[..take]);
            fill += take;
            p = &p[take..];
            if fill == 8 {
                h = fx_mix(h, u64::from_ne_bytes(buf));
                fill = 0;
            }
        }
        let mut chunks = p.chunks_exact(8);
        for chunk in &mut chunks {
            h = fx_mix(h, u64::from_ne_bytes(chunk.try_into().unwrap()));
        }
        let rem = chunks.remainder();
        if !rem.is_empty() {
            buf[..rem.len()].copy_from_slice(rem);
            fill = rem.len();
        }
    }
    if fill > 0 {
        let mut tail = 0u64;
        for (i, &b) in buf[..fill].iter().enumerate() {
            tail |= (b as u64) << (i * 8);
        }
        h = fx_mix(h, tail);
    }
    finish_hash(h)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    start: u32,
    len: u32,
}

impl Span {
    const EMPTY: Span = Span { start: 0, len: 0 };

    #[inline]
    fn as_str<'a>(self, text: &'a str) -> &'a str {
        if self.len == 0 {
            ""
        } else {
            let start = self.start as usize;
            &text[start..start + self.len as usize]
        }
    }

    #[inline]
    fn as_str_split<'a>(self, main: &'a str, extra: &'a str) -> &'a str {
        if self.len == 0 {
            ""
        } else {
            let start = self.start as usize;
            if start < main.len() {
                &main[start..start + self.len as usize]
            } else {
                let off = start - main.len();
                &extra[off..off + self.len as usize]
            }
        }
    }
}

#[derive(Clone, Copy)]
enum TempSpan {
    Main(Span),
    Extra(Span),
}

impl TempSpan {
    #[inline]
    fn resolve(self, extra_offset: u32) -> Span {
        match self {
            TempSpan::Main(s) => s,
            TempSpan::Extra(s) => Span {
                start: s.start + extra_offset,
                len: s.len,
            },
        }
    }
}

#[inline]
fn eq_joined(target: &str, dir: &str, name: &str) -> bool {
    if dir.is_empty() {
        target == name
    } else if name.is_empty() {
        target == dir
    } else {
        target.len() == dir.len() + 1 + name.len()
            && target.as_bytes().get(dir.len()) == Some(&b'/')
            && target.as_bytes().starts_with(dir.as_bytes())
            && target.as_bytes().ends_with(name.as_bytes())
    }
}

#[inline]
fn same_joined_path(dir_a: &str, name_a: &str, dir_b: &str, name_b: &str) -> bool {
    if !name_a.contains('/') && !name_b.contains('/') {
        return dir_a == dir_b && name_a == name_b;
    }
    if dir_a == dir_b && name_a == name_b {
        return true;
    }
    join_rel(dir_a, name_a) == join_rel(dir_b, name_b)
}

#[derive(Clone, Copy, Debug)]
struct DirRec {
    rel: Span,
    rank: u32,
    first_child: u32,
    last_child: u32,
    next_sibling: u32,
    added_as_child: bool,
}

impl DirRec {
    #[inline]
    fn new(rel: Span) -> Self {
        Self {
            rel,
            rank: EMPTY_SLOT,
            first_child: EMPTY_SLOT,
            last_child: EMPTY_SLOT,
            next_sibling: EMPTY_SLOT,
            added_as_child: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct NameBucket {
    base: Span,
    head: u32,
    tail: u32,
}

#[derive(Clone, Copy, Debug)]
struct FileRec {
    dir_id: u32,
    name: Span,
    next_in_bucket: u32,
}

/// Number of distinct filename queries served by direct `memmem` scanning of
/// the raw `ls-R` buffer before lazily constructing the full hash index.
/// Small compiles (like a one-page article) finish well below this threshold
/// without allocating or hashing the 35,000+ entries in `texmf-dist/ls-R`.
const LAZY_SCAN_THRESHOLD: usize = 8;

/// Minimum `ls-R` byte size where lazy `memmem` scanning beats building the
/// full hash index immediately.
const LAZY_SCAN_MIN_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug)]
pub(crate) struct CandidateRef<'a> {
    pub(crate) dir: &'a str,
    pub(crate) name: &'a str,
    pub(crate) dir_rank: Option<usize>,
}

#[derive(Debug)]
struct DbIndex {
    extra: String,
    dirs: Vec<DirRec>,
    dir_slots: Vec<u32>,
    buckets: Vec<NameBucket>,
    name_slots: Vec<u32>,
    files: Vec<FileRec>,
}

/// The actual bytes that produced one loaded database.  Bytes are retained
/// only for an opt-in observer; `tracked` distinguishes "not retained" from
/// "the optional file was absent".
#[derive(Clone, Debug)]
pub(crate) struct DbSource {
    pub(crate) tracked: bool,
    pub(crate) ls_r: Option<Arc<[u8]>>,
    pub(crate) aliases: Option<Arc<[u8]>>,
}

#[derive(Debug)]
pub(crate) struct Db {
    root: PathBuf,
    source: DbSource,
    text: String,
    index: OnceLock<DbIndex>,
    scan_cache: Mutex<HashMap<String, Vec<(String, String)>>>,
    aliases: HashMap<String, String>,
}

impl DbIndex {
    fn build(text: &str, root: &Path) -> DbIndex {
        let est_lines = (text.len() / 16).max(16);
        let mut raw_headers: Vec<TempSpan> = Vec::with_capacity((est_lines / 8).max(16));
        let mut raw_entries: Vec<(u32, Span)> = Vec::with_capacity(est_lines);
        let mut extra = String::new();
        let mut current_header_idx: Option<u32> = None;

        {
            let base_ptr = text.as_ptr() as usize;
            let span_of = |s: &str| Span {
                start: (s.as_ptr() as usize - base_ptr) as u32,
                len: s.len() as u32,
            };

            // A newline is always a UTF-8 boundary. Include the final
            // segment even when the database has no trailing newline.
            let ends =
                memchr::memchr_iter(b'\n', text.as_bytes()).chain(std::iter::once(text.len()));
            let mut start = 0;
            for end in ends {
                let physical = &text[start..end];
                start = end + 1;
                let line = physical.strip_suffix('\r').unwrap_or(physical);
                if line.is_empty() {
                    continue;
                }
                if let Some(dir) = directory_header_span(line, root, base_ptr, &mut extra) {
                    match dir {
                        Some(rel_span) => {
                            let rel_str = match rel_span {
                                TempSpan::Main(s) => s.as_str(text),
                                TempSpan::Extra(s) => s.as_str(&extra),
                            };
                            if hidden_path(rel_str) {
                                current_header_idx = None;
                            } else {
                                let idx = raw_headers.len() as u32;
                                raw_headers.push(rel_span);
                                current_header_idx = Some(idx);
                            }
                        }
                        None => current_header_idx = None,
                    }
                } else if let Some(header_idx) = current_header_idx {
                    if line == "." || line == ".." {
                        continue;
                    }
                    raw_entries.push((header_idx, span_of(line)));
                }
            }
        }

        let extra_offset = text.len() as u32;

        // Build the flat directory table and its open-addressed index.
        let mut dirs = Vec::with_capacity(raw_headers.len() + 16);
        let mut dir_slots = vec![EMPTY_SLOT; ((raw_headers.len() + 16) * 2).next_power_of_two()];
        let root_id = intern_dir(text, &extra, &mut dirs, &mut dir_slots, Span::EMPTY);
        debug_assert_eq!(root_id, 0);

        let mut header_dir_ids: Vec<u32> = Vec::with_capacity(raw_headers.len());
        for raw_hdr in raw_headers {
            let span = raw_hdr.resolve(extra_offset);
            let id = intern_dir(text, &extra, &mut dirs, &mut dir_slots, span);
            header_dir_ids.push(id);
        }

        // Build the directory tree in header order.  ls -R emits a parent
        // before its children, so this also reproduces the readdir order in
        // which kpathsea expands `//`.
        let mut has_unlinked_parents = false;
        for &dir_id in &header_dir_ids {
            let rel_span = dirs[dir_id as usize].rel;
            if rel_span.len == 0 {
                continue;
            }
            let rel_str = rel_span.as_str_split(text, &extra);
            let parent_span = match rel_str.rsplit_once('/') {
                Some((parent, _)) => Span {
                    start: rel_span.start,
                    len: parent.len() as u32,
                },
                None => Span::EMPTY,
            };
            let dirs_before = dirs.len();
            let parent_id = intern_dir(text, &extra, &mut dirs, &mut dir_slots, parent_span);
            if dirs.len() > dirs_before {
                has_unlinked_parents = true;
            }
            if !dirs[dir_id as usize].added_as_child {
                dirs[dir_id as usize].added_as_child = true;
                let prev_last = dirs[parent_id as usize].last_child;
                if prev_last == EMPTY_SLOT {
                    dirs[parent_id as usize].first_child = dir_id;
                } else {
                    dirs[prev_last as usize].next_sibling = dir_id;
                }
                dirs[parent_id as usize].last_child = dir_id;
            }
        }

        // Compact 4096-bit Bloom filter over directory name segments so
        // non-directory filenames skip `dir_index_contains_joined`.
        let mut dir_seg_bloom = [0u64; 64];
        for rec in &dirs {
            let rel = rec.rel.as_str_split(text, &extra);
            if !rel.is_empty() {
                for seg in rel.split('/') {
                    let h = hash_bytes(seg.as_bytes());
                    dir_seg_bloom[(h & 63) as usize] |= 1u64 << ((h >> 6) & 63);
                }
            }
        }

        // Rank directories in breadth-first order.  Restricting this order
        // to any subtree gives that subtree's own BFS order, which is what
        // kpathsea uses when expanding `//`.
        let mut queue = VecDeque::with_capacity(dirs.len());
        queue.push_back(0u32);
        let mut next_rank = 0u32;
        while let Some(dir_id) = queue.pop_front() {
            dirs[dir_id as usize].rank = next_rank;
            next_rank += 1;
            let mut child = dirs[dir_id as usize].first_child;
            while child != EMPTY_SLOT {
                queue.push_back(child);
                child = dirs[child as usize].next_sibling;
            }
        }

        // Index file entries by basename with inline duplicate filtering and
        // directory-entry exclusion (zero per-entry String/Vec allocations).
        let mut files: Vec<FileRec> = Vec::with_capacity(raw_entries.len());
        let mut buckets: Vec<NameBucket> = Vec::with_capacity(raw_entries.len());
        let mut name_slots =
            vec![EMPTY_SLOT; ((raw_entries.len() * 4) / 3 + 16).next_power_of_two()];

        for (header_idx, name_span) in raw_entries {
            let dir_id = header_dir_ids[header_idx as usize];
            let dir_rec = &dirs[dir_id as usize];
            let dir_str = dir_rec.rel.as_str_split(text, &extra);
            let name_str = name_span.as_str(text);
            let name_has_slash = name_str.contains('/');
            let name_hash = hash_bytes(name_str.as_bytes());
            if has_unlinked_parents || dir_rec.first_child != EMPTY_SLOT || name_has_slash {
                let maybe_dir = if name_has_slash {
                    true
                } else {
                    (dir_seg_bloom[(name_hash & 63) as usize] & (1u64 << ((name_hash >> 6) & 63)))
                        != 0
                };
                if maybe_dir
                    && dir_index_contains_joined(text, &extra, &dirs, &dir_slots, dir_str, name_str)
                {
                    continue; // a directory entry, not a file
                }
            }

            let (base_span, base_hash) = if name_has_slash {
                match name_str.rsplit_once('/') {
                    Some((_, base)) => (
                        Span {
                            start: name_span.start + (name_str.len() - base.len()) as u32,
                            len: base.len() as u32,
                        },
                        hash_bytes(base.as_bytes()),
                    ),
                    None => (name_span, name_hash),
                }
            } else {
                (name_span, name_hash)
            };
            let base_str = base_span.as_str(text);

            let bucket_idx = intern_bucket(
                text,
                &mut buckets,
                &mut name_slots,
                base_span,
                base_str,
                base_hash,
            );

            // Deduplicate against candidates already in this basename bucket.
            let mut dup = false;
            let mut cur = buckets[bucket_idx].head;
            while cur != EMPTY_SLOT {
                let existing = &files[cur as usize];
                let ex_dir = dirs[existing.dir_id as usize]
                    .rel
                    .as_str_split(text, &extra);
                let ex_name = existing.name.as_str(text);
                if same_joined_path(ex_dir, ex_name, dir_str, name_str) {
                    dup = true;
                    break;
                }
                cur = existing.next_in_bucket;
            }
            if dup {
                continue;
            }

            let file_idx = files.len() as u32;
            files.push(FileRec {
                dir_id,
                name: name_span,
                next_in_bucket: EMPTY_SLOT,
            });
            let bucket = &mut buckets[bucket_idx];
            if bucket.tail == EMPTY_SLOT {
                bucket.head = file_idx;
            } else {
                files[bucket.tail as usize].next_in_bucket = file_idx;
            }
            bucket.tail = file_idx;
        }

        DbIndex {
            extra,
            dirs,
            dir_slots,
            buckets,
            name_slots,
            files,
        }
    }

    fn for_each_candidate<'a>(
        &'a self,
        text: &'a str,
        name: &str,
        mut visit: impl FnMut(CandidateRef<'a>),
    ) {
        let mask = self.name_slots.len() - 1;
        let mut pos = (hash_bytes(name.as_bytes()) as usize) & mask;
        loop {
            let idx = self.name_slots[pos];
            if idx == EMPTY_SLOT {
                return;
            }
            let bucket = &self.buckets[idx as usize];
            if bucket.base.len as usize == name.len() && bucket.base.as_str(text) == name {
                let mut cur = bucket.head;
                while cur != EMPTY_SLOT {
                    let rec = &self.files[cur as usize];
                    cur = rec.next_in_bucket;
                    let dir_rec = &self.dirs[rec.dir_id as usize];
                    let dir_rank = (dir_rec.rank != EMPTY_SLOT).then_some(dir_rec.rank as usize);
                    visit(CandidateRef {
                        dir: dir_rec.rel.as_str_split(text, &self.extra),
                        name: rec.name.as_str(text),
                        dir_rank,
                    });
                }
                return;
            }
            pos = (pos + 1) & mask;
        }
    }
}

impl Db {
    /// Load `<root>/ls-R` (and its optional sibling `aliases`).  Returns
    /// `None` when the database does not exist or cannot be read.
    #[cfg(test)]
    pub fn load(root: &Path) -> Option<Db> {
        Self::load_with(root, false)
    }

    /// Load the database, optionally retaining the exact bytes that were
    /// parsed.  The optional `aliases` file is also captured when tracked.
    pub(crate) fn load_with(root: &Path, track_sources: bool) -> Option<Db> {
        let data = std::fs::read(root.join("ls-R")).ok()?;
        if data.len() > (u32::MAX as usize) / 2 {
            return None;
        }
        let tracked_ls_r = track_sources.then(|| Arc::from(data.as_slice()));
        // Search the same UTF-8 bytes in both paths. Searching the original
        // bytes can miss a name containing a lossy replacement character.
        let text = match String::from_utf8(data) {
            Ok(text) => text,
            Err(err) => String::from_utf8_lossy(err.as_bytes()).into_owned(),
        };
        if text.len() > (u32::MAX as usize) / 2 {
            return None;
        }
        let index = OnceLock::new();
        if text.len() < LAZY_SCAN_MIN_BYTES {
            let _ = index.set(DbIndex::build(&text, root));
        }
        let mut db = Db {
            root: root.to_path_buf(),
            source: DbSource {
                tracked: track_sources,
                ls_r: tracked_ls_r,
                aliases: None,
            },
            text,
            index,
            scan_cache: Mutex::new(HashMap::new()),
            aliases: HashMap::new(),
        };
        db.load_aliases();
        Some(db)
    }

    #[inline]
    fn ensure_index(&self) -> &DbIndex {
        self.index
            .get_or_init(|| DbIndex::build(&self.text, &self.root))
    }

    fn load_aliases(&mut self) {
        let Ok(data) = std::fs::read(self.root.join("aliases")) else {
            return;
        };
        if self.source.tracked {
            self.source.aliases = Some(Arc::from(data.as_slice()));
        }
        let text = String::from_utf8_lossy(&data);
        for physical in text.split('\n') {
            let line = physical.strip_suffix('\r').unwrap_or(physical);
            let line = line.trim();
            if line.is_empty() || line.starts_with('%') || line.starts_with('#') {
                continue;
            }
            let mut words = line.split_whitespace();
            if let (Some(real), Some(alias), None) = (words.next(), words.next(), words.next()) {
                self.aliases.insert(alias.to_string(), real.to_string());
            }
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn source(&self) -> &DbSource {
        &self.source
    }

    pub(crate) fn for_each_candidate(&self, name: &str, mut visit: impl FnMut(CandidateRef<'_>)) {
        if let Some(index) = self.index.get() {
            index.for_each_candidate(&self.text, name, visit);
            return;
        }
        if name.len() >= 2 && !name.contains(['\r', '\n']) {
            let mut cache = self.scan_cache.lock().unwrap();
            if let Some(cached) = cache.get(name) {
                for (dir, entry) in cached {
                    visit(CandidateRef {
                        dir,
                        name: entry,
                        dir_rank: None,
                    });
                }
                return;
            }
            if cache.len() < LAZY_SCAN_THRESHOLD
                && let Some(scanned) = scan_raw_candidates(&self.text, &self.root, name)
            {
                for (dir, entry) in &scanned {
                    visit(CandidateRef {
                        dir,
                        name: entry,
                        dir_rank: None,
                    });
                }
                cache.insert(name.to_string(), scanned);
                return;
            }
        }
        self.ensure_index()
            .for_each_candidate(&self.text, name, visit);
    }

    #[cfg(test)]
    pub(crate) fn candidates(&self, name: &str) -> Vec<(String, String)> {
        let mut out = Vec::new();
        self.for_each_candidate(name, |c| out.push((c.dir.to_string(), c.name.to_string())));
        out
    }

    pub fn rank(&self, dir: &str) -> Option<usize> {
        let text = &self.text;
        let index = self.ensure_index();
        let dir_id = dir_index_get(text, &index.extra, &index.dirs, &index.dir_slots, dir)?;
        let rank = index.dirs[dir_id as usize].rank;
        (rank != EMPTY_SLOT).then_some(rank as usize)
    }

    /// All directories at or below `base`, breadth-first.  The root itself
    /// is first, then its direct subdirectories, then their children.
    #[cfg(test)]
    pub fn dirs_under(&self, base: &str) -> Vec<String> {
        let text = &self.text;
        let index = self.ensure_index();
        let Some(start_id) = dir_index_get(text, &index.extra, &index.dirs, &index.dir_slots, base)
        else {
            return Vec::new();
        };
        let mut queue = VecDeque::new();
        queue.push_back(start_id);
        let mut out = Vec::with_capacity(64);
        while let Some(dir_id) = queue.pop_front() {
            let rec = &index.dirs[dir_id as usize];
            out.push(rec.rel.as_str_split(text, &index.extra).to_string());
            let mut child = rec.first_child;
            while child != EMPTY_SLOT {
                queue.push_back(child);
                child = index.dirs[child as usize].next_sibling;
            }
        }
        out
    }

    /// Look up `name` relative to `dir` in this database.  Returns the
    /// *actual* relative path (aliases point at the real file).
    #[cfg(test)]
    pub fn find_in_dir(&self, dir: &str, name: &str, _casefold: bool) -> Option<String> {
        let has_exact = |target_dir: &str, target_name: &str| -> Option<String> {
            let base = target_name.rsplit('/').next().unwrap_or(target_name);
            let mut found = None;
            self.for_each_candidate(base, |cand| {
                if found.is_none() && same_joined_path(cand.dir, cand.name, target_dir, target_name)
                {
                    found = Some(join_rel(cand.dir, cand.name));
                }
            });
            found
        };
        if let Some(found) = has_exact(dir, name) {
            return Some(found);
        }
        if let Some(real) = self.alias_target(name) {
            if let Some(found) = has_exact(dir, &real) {
                return Some(found);
            }
        }
        None
    }

    pub(crate) fn alias_target(&self, name: &str) -> Option<String> {
        if self.aliases.is_empty() {
            return None;
        }
        let (prefix, base) = match name.rsplit_once('/') {
            Some((prefix, base)) => (Some(prefix), base),
            None => (None, name),
        };
        let real = self.aliases.get(base)?;
        Some(match prefix {
            Some(prefix) if !prefix.is_empty() => format!("{prefix}/{real}"),
            _ => real.clone(),
        })
    }
}

fn dir_index_get(
    text: &str,
    extra: &str,
    dirs: &[DirRec],
    slots: &[u32],
    rel: &str,
) -> Option<u32> {
    let mask = slots.len() - 1;
    let mut pos = (hash_bytes(rel.as_bytes()) as usize) & mask;
    loop {
        let idx = slots[pos];
        if idx == EMPTY_SLOT {
            return None;
        }
        let span = dirs[idx as usize].rel;
        if span.len as usize == rel.len() && span.as_str_split(text, extra) == rel {
            return Some(idx);
        }
        pos = (pos + 1) & mask;
    }
}

fn dir_index_contains_joined(
    text: &str,
    extra: &str,
    dirs: &[DirRec],
    slots: &[u32],
    dir: &str,
    name: &str,
) -> bool {
    let expected_len = if dir.is_empty() {
        name.len()
    } else if name.is_empty() {
        dir.len()
    } else {
        dir.len() + 1 + name.len()
    };
    let mask = slots.len() - 1;
    let mut pos = (hash_joined(dir, name) as usize) & mask;
    loop {
        let idx = slots[pos];
        if idx == EMPTY_SLOT {
            return false;
        }
        let span = dirs[idx as usize].rel;
        if span.len as usize == expected_len && eq_joined(span.as_str_split(text, extra), dir, name)
        {
            return true;
        }
        pos = (pos + 1) & mask;
    }
}

fn intern_dir(
    text: &str,
    extra: &str,
    dirs: &mut Vec<DirRec>,
    slots: &mut Vec<u32>,
    rel: Span,
) -> u32 {
    if (dirs.len() + 1) * 2 >= slots.len() {
        let new_len = (slots.len() * 2).max(16);
        let mut new_slots = vec![EMPTY_SLOT; new_len];
        let mask = new_len - 1;
        for (idx, rec) in dirs.iter().enumerate() {
            let mut pos =
                (hash_bytes(rec.rel.as_str_split(text, extra).as_bytes()) as usize) & mask;
            while new_slots[pos] != EMPTY_SLOT {
                pos = (pos + 1) & mask;
            }
            new_slots[pos] = idx as u32;
        }
        *slots = new_slots;
    }
    let rel_str = rel.as_str_split(text, extra);
    let mask = slots.len() - 1;
    let mut pos = (hash_bytes(rel_str.as_bytes()) as usize) & mask;
    loop {
        let idx = slots[pos];
        if idx == EMPTY_SLOT {
            let id = dirs.len() as u32;
            dirs.push(DirRec::new(rel));
            slots[pos] = id;
            return id;
        }
        let existing = dirs[idx as usize].rel;
        if existing.len == rel.len && existing.as_str_split(text, extra) == rel_str {
            return idx;
        }
        pos = (pos + 1) & mask;
    }
}

fn intern_bucket(
    text: &str,
    buckets: &mut Vec<NameBucket>,
    slots: &mut Vec<u32>,
    base_span: Span,
    base_str: &str,
    base_hash: u64,
) -> usize {
    if (buckets.len() + 1) * 4 >= slots.len() * 3 {
        let new_len = (slots.len() * 2).max(16);
        let mut new_slots = vec![EMPTY_SLOT; new_len];
        let mask = new_len - 1;
        for (idx, bucket) in buckets.iter().enumerate() {
            let mut pos = (hash_bytes(bucket.base.as_str(text).as_bytes()) as usize) & mask;
            while new_slots[pos] != EMPTY_SLOT {
                pos = (pos + 1) & mask;
            }
            new_slots[pos] = idx as u32;
        }
        *slots = new_slots;
    }
    let mask = slots.len() - 1;
    let mut pos = (base_hash as usize) & mask;
    loop {
        let idx = slots[pos];
        if idx == EMPTY_SLOT {
            let id = buckets.len();
            buckets.push(NameBucket {
                base: base_span,
                head: EMPTY_SLOT,
                tail: EMPTY_SLOT,
            });
            slots[pos] = id as u32;
            return id;
        }
        let existing = buckets[idx as usize].base;
        if existing.len == base_span.len && existing.as_str(text) == base_str {
            return idx as usize;
        }
        pos = (pos + 1) & mask;
    }
}

// Use the full index if a possible file is also named in a directory
// header. The index accounts for implied parents and unusual header order.
fn scan_raw_candidates(text: &str, root: &Path, name: &str) -> Option<Vec<(String, String)>> {
    let bytes = text.as_bytes();
    let mut extra = String::new();
    let mut candidates: Vec<(String, String)> = Vec::new();
    let mut possible_directory = false;
    for m in memchr::memmem::find_iter(bytes, name.as_bytes()) {
        let end = m + name.len();
        if m != 0 && !matches!(bytes[m - 1], b'\n' | b'/') {
            continue;
        }
        if matches!(bytes.get(end), Some(b':' | b'/')) {
            possible_directory = true;
            continue;
        }
        if !ends_physical_line(bytes, end) {
            continue;
        }
        let line_start = memchr::memrchr(b'\n', &bytes[..m]).map_or(0, |nl| nl + 1);
        let entry = &text[line_start..end];
        if entry == ".."
            || directory_header_span(entry, root, entry.as_ptr() as usize, &mut extra).is_some()
        {
            continue;
        }
        let Some(dir) = find_enclosing_dir(text, root, line_start, &mut extra) else {
            continue;
        };
        if !candidates
            .iter()
            .any(|(d, n)| same_joined_path(d, n, &dir, entry))
        {
            candidates.push((dir, entry.to_owned()));
        }
    }
    if possible_directory && !candidates.is_empty() {
        return None;
    }
    Some(candidates)
}

fn ends_physical_line(bytes: &[u8], end: usize) -> bool {
    match bytes.get(end) {
        None | Some(b'\n') => true,
        Some(b'\r') => matches!(bytes.get(end + 1), None | Some(b'\n')),
        _ => false,
    }
}

fn find_enclosing_dir(
    text: &str,
    root: &Path,
    mut pos: usize,
    extra: &mut String,
) -> Option<String> {
    let bytes = text.as_bytes();
    while let Some(colon) = memchr::memrchr(b':', &bytes[..pos]) {
        pos = colon;
        if !ends_physical_line(bytes, colon + 1) {
            continue;
        }
        let start = memchr::memrchr(b'\n', &bytes[..colon]).map_or(0, |nl| nl + 1);
        let header = &text[start..=colon];
        extra.clear();
        if let Some(parsed) = directory_header_span(header, root, header.as_ptr() as usize, extra) {
            let rel = match parsed? {
                TempSpan::Main(s) => s.as_str(header),
                TempSpan::Extra(s) => s.as_str(extra),
            };
            return (!hidden_path(rel)).then(|| rel.to_owned());
        }
    }
    None
}

fn directory_header_span(
    line: &str,
    root: &Path,
    base_ptr: usize,
    extra: &mut String,
) -> Option<Option<TempSpan>> {
    let without_colon = line.strip_suffix(':')?;
    if without_colon == "./" || without_colon == "." {
        return Some(Some(TempSpan::Main(Span::EMPTY)));
    }
    if let Some(rel) = without_colon.strip_prefix("./") {
        let trimmed = rel.trim_end_matches('/');
        let span = if trimmed.is_empty() {
            Span::EMPTY
        } else {
            Span {
                start: (trimmed.as_ptr() as usize - base_ptr) as u32,
                len: trimmed.len() as u32,
            }
        };
        return Some(Some(TempSpan::Main(span)));
    }
    if without_colon.starts_with("../") {
        return Some(None);
    }
    if without_colon.starts_with('/') {
        let path = Path::new(without_colon);
        let rel = path.strip_prefix(root).ok()?;
        let lossy = rel.to_string_lossy();
        let trimmed = lossy.trim_end_matches('/');
        if trimmed.is_empty() {
            return Some(Some(TempSpan::Main(Span::EMPTY)));
        }
        let start = extra.len() as u32;
        extra.push_str(trimmed);
        return Some(Some(TempSpan::Extra(Span {
            start,
            len: trimmed.len() as u32,
        })));
    }
    None
}

fn hidden_path(rel: &str) -> bool {
    rel.split('/').any(|part| part.starts_with('.'))
}

pub(crate) fn join_rel(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else if name.is_empty() {
        dir.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "pdflatex-rs-kpse-db-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn cold_lookups_match_indexed_lookups_with_lossy_names_and_mixed_line_endings() {
        let root = tempdir("cold-candidates");
        let mut data = b"./:\r\nname\xff.tex\r\ntruncated.tex\rrest\nother\r:".to_vec();
        data.extend_from_slice(b"\n./sub:\r\nbare.tex\r\nSUB.TEX\n");
        data.extend_from_slice(b"\n".repeat(LAZY_SCAN_MIN_BYTES).as_slice());
        data.extend_from_slice(b"final.tex");
        std::fs::write(root.join("ls-R"), data).unwrap();

        let db = Db::load(&root).unwrap();
        let queries = [
            "name\u{fffd}.tex",
            "truncated.tex",
            "bare.tex",
            "SUB.TEX",
            "sub.tex",
            "final.tex",
        ];
        let cold: Vec<_> = queries.iter().map(|name| db.candidates(name)).collect();
        assert!(db.index.get().is_none());
        assert_eq!(
            cold[0],
            vec![("".to_owned(), "name\u{fffd}.tex".to_owned())]
        );
        assert!(cold[1].is_empty());
        assert!(cold[4].is_empty());
        assert_eq!(cold[5], vec![("sub".to_owned(), "final.tex".to_owned())]);
        db.ensure_index();
        for (name, expected) in queries.into_iter().zip(cold) {
            assert_eq!(db.candidates(name), expected, "{name}");
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cold_lookup_defers_ambiguous_directory_entry_to_index() {
        let root = tempdir("cold-directory");
        let mut data = b"./:\nbranch\n./branch/nested/leaf:\n".to_vec();
        data.extend_from_slice(b"\n".repeat(LAZY_SCAN_MIN_BYTES).as_slice());
        std::fs::write(root.join("ls-R"), data).unwrap();

        // The index infers the immediate parent "branch/nested", but a
        // grandparent with no header is still an ordinary entry.
        let db = Db::load(&root).unwrap();
        assert_eq!(
            db.candidates("branch"),
            vec![("".to_owned(), "branch".to_owned())]
        );
        assert!(db.index.get().is_some());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parses_directories_files_and_aliases() {
        let root = tempdir("parse");
        std::fs::create_dir_all(root.join("tex/latex/base")).unwrap();
        std::fs::create_dir_all(root.join(".hidden")).unwrap();
        std::fs::write(
            root.join("ls-R"),
            "% ls-R\n./:\n.:\ntex\n./tex:\nlatex\n./tex/latex:\nbase\n./tex/latex/base:\narticle.cls\nlatex.ltx\n./.hidden:\nsecret.tex\n",
        )
        .unwrap();
        std::fs::write(root.join("aliases"), "article.cls article.sty\n").unwrap();
        let db = Db::load(&root).unwrap();
        assert_eq!(
            db.find_in_dir("tex/latex/base", "article.cls", false),
            Some("tex/latex/base/article.cls".to_string())
        );
        assert_eq!(
            db.find_in_dir("tex/latex/base", "article.sty", false),
            Some("tex/latex/base/article.cls".to_string())
        );
        // kpathsea's casefolding fallback does not apply to ls-R entries.
        assert_eq!(db.find_in_dir("tex/latex/base", "LATEX.LTX", true), None);
        assert_eq!(db.find_in_dir("", "tex", false), None);
        assert_eq!(db.dirs_under("").len(), 4);
        assert_eq!(db.dirs_under("tex").len(), 3);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn handles_abs_headers_duplicates_multi_segment_and_bfs_ranks() {
        let root = tempdir("edges");
        let abs = root.display().to_string();
        let content = format!(
            "\
{abs}:\r
a\r
b\r
sub/nested.tex\r
./a:\r
sub\r
file.tex\r
file.tex\r
./b:\r
file.tex\r
./a/sub:\r
deep.tex\r
../outside:\r
ignored.tex\r
{abs}/sub:\r
nested.tex\r
last-é.tex"
        );
        std::fs::write(root.join("ls-R"), content).unwrap();
        let db = Db::load(&root).unwrap();

        // BFS rank order: "" (0), "a" (1), "b" (2), "sub" (3), "a/sub" (4).
        assert_eq!(db.rank(""), Some(0));
        assert_eq!(db.rank("a"), Some(1));
        assert_eq!(db.rank("b"), Some(2));
        assert_eq!(db.rank("sub"), Some(3));
        assert_eq!(db.rank("a/sub"), Some(4));

        // Duplicate entries (same dir and equivalent joined path across root/sub) deduplicate
        // while preserving candidate order across distinct dirs.
        let file_cands: Vec<_> = db
            .candidates("file.tex")
            .into_iter()
            .map(|(dir, name)| join_rel(&dir, &name))
            .collect();
        assert_eq!(file_cands, vec!["a/file.tex", "b/file.tex"]);

        let nested_cands: Vec<_> = db
            .candidates("nested.tex")
            .into_iter()
            .map(|(dir, name)| join_rel(&dir, &name))
            .collect();
        assert_eq!(nested_cands, vec!["sub/nested.tex"]);
        assert_eq!(
            db.find_in_dir("sub", "last-é.tex", false),
            Some("sub/last-é.tex".into())
        );

        // Outside-root headers are ignored and directory entries are excluded.
        assert_eq!(db.candidates("ignored.tex").len(), 0);
        assert_eq!(db.candidates("a").len(), 0);
        assert_eq!(db.candidates("sub").len(), 0);
        assert_eq!(
            db.find_in_dir("a/sub", "deep.tex", false),
            Some("a/sub/deep.tex".into())
        );

        // Verify hash_joined matches hash_bytes across every boundary length (0..20).
        for dir in ["", "a", "tex/latex", "fonts/tfm/public/cm"] {
            for name in ["", "x", "article.cls", "cmr10.tfm", "a/b/c.tex"] {
                let joined = join_rel(dir, name);
                assert_eq!(hash_joined(dir, name), hash_bytes(joined.as_bytes()));
            }
        }

        // Skipped intermediate parent header: `./x:` lists `y`, and `./x/y/z:` exists
        // without an explicit `./x/y:` header — `y` must still be excluded as a dir.
        let root2 = tempdir("unlinked-parent");
        std::fs::write(
            root2.join("ls-R"),
            "./:\nx\n./x:\ny\nreal.tex\n./x/y/z:\ndeep.tex\n",
        )
        .unwrap();
        let db2 = Db::load(&root2).unwrap();
        assert_eq!(db2.candidates("y").len(), 0);
        assert_eq!(
            db2.find_in_dir("x", "real.tex", false),
            Some("x/real.tex".into())
        );
        assert_eq!(
            db2.find_in_dir("x/y/z", "deep.tex", false),
            Some("x/y/z/deep.tex".into())
        );

        std::fs::remove_dir_all(root2).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
