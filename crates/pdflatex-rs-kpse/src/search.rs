//! Search-path evaluation and file lookup.
//!
//! A search path is expanded to elements (see `config`), and each element is
//! resolved either through a loaded `ls-R` database or by walking the disk.
//! `!!` elements only use the database; elements in a tree with a loaded
//! database never fall back to the disk, matching `kpsearch`'s behaviour.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{display_candidate, Format, Kpse};

#[derive(Clone, Debug)]
pub(crate) struct DiskEntry {
    pub name: OsString,
    pub lower_name: String,
    pub is_dir: bool,
    pub is_file: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct DiskListing {
    pub readable: bool,
    pub entries: Vec<DiskEntry>,
    pub exact_files: HashSet<OsString>,
}

/// Cached directories in kpathsea search order, with optional read-only indexes.
#[derive(Clone, Debug)]
pub(crate) struct DiskTree {
    pub dirs: Vec<PathBuf>,
    pub all_readable: bool,
    /// Exact filename -> sorted indices into `dirs` where that file exists.
    pub by_name: HashMap<OsString, Vec<usize>>,
    /// Lowercased filename -> `(dir_idx, actual_name)` for casefold lookups.
    pub by_lower: HashMap<String, Vec<(usize, OsString)>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct DiskTreeKey {
    root: PathBuf,
    tokens: Vec<Token>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Token {
    Dir(String),
    Recurse,
}

#[derive(Clone, Debug)]
struct Element {
    db_only: bool,
    base: String,
    tokens: Vec<Token>,
}

#[derive(Clone, Debug)]
pub(crate) struct ParsedElement {
    db_only: bool,
    display_base: String,
    resolved_base: PathBuf,
    tokens: Vec<Token>,
    db_match: Option<(usize, String)>,
}

pub(crate) fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().chars().next()?.to_ascii_lowercase() {
        't' | 'y' | '1' => Some(true),
        'f' | 'n' | '0' => Some(false),
        _ => None,
    }
}

impl Kpse {
    /// Expand a format's search path to its path elements (as
    /// `kpsewhich --show-path` prints them, including `!!` and `//`).
    pub fn expand_path(&self, format: Format) -> Vec<PathBuf> {
        self.elements(format).iter().map(PathBuf::from).collect()
    }

    pub(crate) fn elements(&self, format: Format) -> Arc<Vec<String>> {
        if let Some(found) = self.elements_cache.lock().unwrap().get(&format) {
            return found.clone();
        }
        let spec = format.spec();
        let mut chain = Vec::new();
        for (index, var) in spec.vars.iter().enumerate() {
            chain = self.cfg.var_chain(var, index == 0);
            if !chain.is_empty() {
                break;
            }
        }
        let elements = if chain.is_empty() {
            match format.default_path() {
                Some(default) => self.cfg.expand_path_string(default, &[]),
                None => Vec::new(),
            }
        } else {
            self.cfg.expand_path_string(&chain[0], &chain[1..])
        };
        let elements = Arc::new(elements);
        self.elements_cache
            .lock()
            .unwrap()
            .insert(format, elements.clone());
        elements
    }

    pub(crate) fn parsed_elements(&self, format: Format) -> Arc<Vec<ParsedElement>> {
        if let Some(found) = self.parsed_elements_cache.lock().unwrap().get(&format) {
            return found.clone();
        }
        let raw_elements = self.elements(format);
        let mut parsed = Vec::with_capacity(raw_elements.len());
        for raw in raw_elements.iter() {
            let Some(element) = parse_element(raw) else {
                continue;
            };
            let resolved_base = crate::self_absolute(self.cwd.as_deref(), Path::new(&element.base));
            let db_match = self.database_for(&resolved_base.to_string_lossy());
            parsed.push(ParsedElement {
                db_only: element.db_only,
                display_base: element.base,
                resolved_base,
                tokens: element.tokens,
                db_match,
            });
        }
        let parsed = Arc::new(parsed);
        self.parsed_elements_cache
            .lock()
            .unwrap()
            .insert(format, parsed.clone());
        parsed
    }

    pub(crate) fn search(
        &self,
        _name: &str,
        format: Format,
        variants: &[String],
        casefold: bool,
        overlay: Option<&dyn Fn(&Path) -> bool>,
        overlay_paths: Option<&dyn Fn() -> Vec<PathBuf>>,
    ) -> Option<(PathBuf, crate::SearchOrigin)> {
        let elements = self.parsed_elements(format);
        for element in elements.iter() {
            if let Some((db_index, base_rel)) = &element.db_match {
                if let Some(found) = self.search_database(
                    *db_index,
                    base_rel,
                    &element.tokens,
                    variants,
                    casefold,
                ) {
                    let display =
                        display_candidate(&element.display_base, &element.resolved_base, &found);
                    return Some((display, crate::SearchOrigin::Database));
                }
                continue;
            }
            if element.db_only {
                continue;
            }
            if let Some(found) = self.search_disk(
                &element.display_base,
                &element.resolved_base,
                &element.tokens,
                variants,
                casefold,
                overlay,
                overlay_paths,
            ) {
                return Some((found, crate::SearchOrigin::Disk));
            }
        }
        None
    }

    /// Bitmap glyph lookup: `name.dpipk` then `dpidpi/name.pk` in the PK
    /// search path.  kpsewhich applies this even when the requested name
    /// already contains the resolution.
    pub(crate) fn find_glyph(
        &self,
        name: &str,
        overlay: Option<&dyn Fn(&Path) -> bool>,
        overlay_paths: Option<&dyn Fn() -> Vec<PathBuf>>,
    ) -> Option<(PathBuf, crate::SearchOrigin)> {
        let (font, dpi) = split_glyph(name);
        for candidate in [format!("{font}.{dpi}pk"), format!("dpi{dpi}/{font}.pk")] {
            if let Some(found) = self.search(
                name,
                Format::Pk,
                &[candidate],
                false,
                overlay,
                overlay_paths,
            ) {
                return Some(found);
            }
        }
        None
    }

    fn database_for(&self, base: &str) -> Option<(usize, String)> {
        let mut best: Option<(usize, String, usize)> = None;
        for (index, db) in self.dbs.iter().enumerate() {
            let root = db.root().to_string_lossy();
            let root = root.trim_end_matches('/');
            if base == root {
                best = Some((index, String::new(), root.len()));
            } else if let Some(rel) = base.strip_prefix(root).and_then(|r| r.strip_prefix('/')) {
                let len = root.len();
                if best.as_ref().is_none_or(|(_, _, best_len)| len > *best_len) {
                    best = Some((index, rel.to_string(), len));
                }
            }
        }
        best.map(|(index, rel, _)| (index, rel))
    }

    fn search_database(
        &self,
        db_index: usize,
        base_rel: &str,
        tokens: &[Token],
        variants: &[String],
        _casefold: bool,
    ) -> Option<PathBuf> {
        let db = &self.dbs[db_index];
        // Candidate files are indexed by basename, so a missing name costs
        // one hash lookup per path element instead of a walk of the tree.
        // Pick by (directory BFS rank, variant index) to preserve kpathsea's
        // directory-major search order.
        let mut best: Option<BestCandidate> = None;
        for (variant_index, variant) in variants.iter().enumerate() {
            let base_name = variant.rsplit('/').next().unwrap_or(variant);
            db.for_each_candidate(base_name, |candidate| {
                consider_candidate(
                    db,
                    candidate,
                    variant,
                    base_rel,
                    tokens,
                    variant_index,
                    &mut best,
                );
            });
            if let Some(real) = db.alias_target(variant) {
                let real_base = real.rsplit('/').next().unwrap_or(&real);
                db.for_each_candidate(real_base, |candidate| {
                    consider_candidate(
                        db,
                        candidate,
                        &real,
                        base_rel,
                        tokens,
                        variant_index,
                        &mut best,
                    );
                });
            }
        }
        best.map(|b| db.root().join(b.full))
    }

    fn search_disk(
        &self,
        display_base: &str,
        resolved_base: &Path,
        tokens: &[Token],
        variants: &[String],
        casefold: bool,
        overlay: Option<&dyn Fn(&Path) -> bool>,
        overlay_paths: Option<&dyn Fn() -> Vec<PathBuf>>,
    ) -> Option<PathBuf> {
        let present = |path: &Path| path.is_file() || overlay.is_some_and(|probe| probe(path));
        if tokens.is_empty() {
            if self.snapshot_disk_listings
                && overlay.is_none()
                && variants
                    .iter()
                    .all(|v| !v.is_empty() && !v.contains('/') && v != "." && v != "..")
            {
                let listing = self.read_dir(resolved_base);
                if listing.readable {
                    for variant in variants {
                        let exact = OsStr::new(variant);
                        if listing.exact_files.contains(exact) {
                            let path = resolved_base.join(exact);
                            return Some(display_candidate(display_base, resolved_base, &path));
                        }
                        if casefold {
                            let lower = variant.to_lowercase();
                            if let Some(entry) = listing
                                .entries
                                .iter()
                                .find(|entry| entry.is_file && entry.lower_name == lower)
                            {
                                let path = resolved_base.join(&entry.name);
                                return Some(display_candidate(display_base, resolved_base, &path));
                            }
                        }
                    }
                    return None;
                }
            }
            for variant in variants {
                let path = resolved_base.join(variant);
                if present(&path) {
                    return Some(display_candidate(display_base, resolved_base, &path));
                }
                if casefold {
                    if let Some(found) = self.casefold_path(&path) {
                        return Some(display_candidate(display_base, resolved_base, &found));
                    }
                    if let Some(found) = overlay_casefold(overlay, overlay_paths, &path) {
                        return Some(display_candidate(display_base, resolved_base, &found));
                    }
                }
            }
            return None;
        }

        let tree = self.disk_tree(resolved_base, tokens);
        let indexed = self.snapshot_disk_listings
            && overlay.is_none()
            && tree.all_readable
            && variants
                .iter()
                .all(|v| !v.is_empty() && !v.contains('/') && v != "." && v != "..");
        if indexed {
            // Find the lowest `(dir_idx, variant_idx, is_casefold)` match
            // using the prebuilt filename index—zero syscalls on misses.
            let mut best: Option<(usize, usize, bool, PathBuf)> = None;
            for (v_idx, variant) in variants.iter().enumerate() {
                if let Some(dir_indices) = tree.by_name.get(OsStr::new(variant)) {
                    for &d_idx in dir_indices {
                        if best
                            .as_ref()
                            .is_some_and(|(bd, bv, bf, _)| (d_idx, v_idx, false) >= (*bd, *bv, *bf))
                        {
                            continue;
                        }
                        let path = tree.dirs[d_idx].join(variant);
                        if path.is_file() {
                            best = Some((d_idx, v_idx, false, path));
                            break;
                        }
                    }
                }
                if casefold {
                    let lower = variant.to_lowercase();
                    if let Some(hits) = tree.by_lower.get(&lower) {
                        for (d_idx, actual_name) in hits {
                            let d_idx = *d_idx;
                            if best.as_ref().is_some_and(|(bd, bv, bf, _)| {
                                (d_idx, v_idx, true) >= (*bd, *bv, *bf)
                            }) {
                                continue;
                            }
                            let path = tree.dirs[d_idx].join(actual_name);
                            if path.is_file() {
                                best = Some((d_idx, v_idx, true, path));
                                break;
                            }
                        }
                    }
                }
            }
            return best.map(|(_, _, _, path)| display_candidate(display_base, resolved_base, &path));
        }

        for dir in &tree.dirs {
            for variant in variants {
                let path = dir.join(variant);
                if present(&path) {
                    return Some(display_candidate(display_base, resolved_base, &path));
                }
                if casefold {
                    if let Some(found) = self.casefold_path(&path) {
                        return Some(display_candidate(display_base, resolved_base, &found));
                    }
                    if let Some(found) = overlay_casefold(overlay, overlay_paths, &path) {
                        return Some(display_candidate(display_base, resolved_base, &found));
                    }
                }
            }
        }
        None
    }

    fn disk_tree(&self, root: &Path, tokens: &[Token]) -> Arc<DiskTree> {
        let key = DiskTreeKey {
            root: root.to_owned(),
            tokens: tokens.to_vec(),
        };
        if let Some(found) = self.disk_scan_cache.lock().unwrap().get(&key) {
            return found.clone();
        }
        let mut dirs = Vec::new();
        let mut all_readable = true;
        let mut by_name: HashMap<OsString, Vec<usize>> = HashMap::new();
        let mut by_lower: HashMap<String, Vec<(usize, OsString)>> = HashMap::new();
        if root.is_dir() {
            let mut pending = vec![(root.to_path_buf(), tokens)];
            let mut seen = HashSet::new();
            while let Some((dir, remaining)) = pending.pop() {
                if !seen.insert((dir.clone(), remaining.len())) {
                    continue;
                }
                match remaining {
                    [Token::Recurse, rest @ ..] => {
                        // Kpathsea expands the suffix at this directory first,
                        // then descends depth-first in read_dir order.
                        let listing = self.read_dir(&dir);
                        pending.extend(listing.entries.iter().rev().filter_map(|entry| {
                            (entry.is_dir && !entry.name.to_string_lossy().starts_with('.'))
                                .then(|| (dir.join(&entry.name), remaining))
                        }));
                        pending.push((dir, rest));
                    }
                    [Token::Dir(name), rest @ ..] => {
                        let child = dir.join(name);
                        if child.is_dir() {
                            pending.push((child, rest));
                        }
                    }
                    [] => {
                        if self.snapshot_disk_listings {
                            let listing = self.read_dir(&dir);
                            all_readable &= listing.readable;
                            let d_idx = dirs.len();
                            for entry in listing.entries.iter().filter(|entry| entry.is_file) {
                                by_name.entry(entry.name.clone()).or_default().push(d_idx);
                                if self.casefold {
                                    by_lower
                                        .entry(entry.lower_name.clone())
                                        .or_default()
                                        .push((d_idx, entry.name.clone()));
                                }
                            }
                        }
                        dirs.push(dir);
                    }
                }
            }
        }
        let out = Arc::new(DiskTree {
            dirs,
            all_readable,
            by_name,
            by_lower,
        });
        self.disk_scan_cache
            .lock()
            .unwrap()
            .insert(key, out.clone());
        out
    }

    pub(crate) fn read_dir(&self, path: &Path) -> Arc<DiskListing> {
        if let Some(found) = self.listings.lock().unwrap().get(path) {
            return found.clone();
        }
        let mut entries = Vec::new();
        let mut exact_files = HashSet::new();
        let readable = match std::fs::read_dir(path) {
            Ok(iter) => {
                for entry in iter.flatten() {
                    let name = entry.file_name();
                    let lower_name = name.to_string_lossy().to_lowercase();
                    // Use `d_type` from `getdents64` when available; only fall
                    // back to `statx` (`fs::metadata`) for symlinks or filesystems
                    // that report `DT_UNKNOWN`.
                    let (is_dir, is_file) = match entry.file_type() {
                        Ok(ft) if ft.is_file() => (false, true),
                        Ok(ft) if ft.is_dir() => (true, false),
                        _ => match std::fs::metadata(entry.path()) {
                            Ok(meta) => (meta.is_dir(), meta.is_file()),
                            Err(_) => (false, false),
                        },
                    };
                    if is_file && self.snapshot_disk_listings {
                        exact_files.insert(name.clone());
                    }
                    entries.push(DiskEntry {
                        name,
                        lower_name,
                        is_dir,
                        is_file,
                    });
                }
                true
            }
            Err(_) => false,
        };
        let listing = Arc::new(DiskListing {
            readable,
            entries,
            exact_files,
        });
        self.listings
            .lock()
            .unwrap()
            .insert(path.to_path_buf(), listing.clone());
        listing
    }

    pub(crate) fn casefold_path(&self, path: &Path) -> Option<PathBuf> {
        let parent = path.parent()?;
        let base = path.file_name()?.to_string_lossy().to_lowercase();
        for entry in self.read_dir(parent).entries.iter() {
            if entry.is_file && entry.lower_name == base {
                return Some(parent.join(&entry.name));
            }
        }
        None
    }
}

fn split_glyph(name: &str) -> (String, u32) {
    if let Some((font, suffix)) = name.rsplit_once('.') {
        let dpi = suffix
            .strip_suffix("pk")
            .or_else(|| suffix.strip_suffix("gf"));
        if let Some(dpi) = dpi {
            if let Ok(dpi) = dpi.parse::<u32>() {
                return (font.to_string(), dpi);
            }
        }
    }
    (name.to_string(), 600)
}

fn parse_element(raw: &str) -> Option<Element> {
    let (db_only, raw) = match raw.strip_prefix("!!") {
        Some(rest) => (true, rest),
        None => (false, raw),
    };
    if raw.is_empty() {
        return None;
    }
    let absolute = raw.starts_with('/');
    let (mut base, rest) = match raw.find("//") {
        Some(pos) => (&raw[..pos], &raw[pos..]),
        None => (raw, ""),
    };
    base = base.trim_end_matches('/');
    let mut base = base.to_string();
    if base.is_empty() {
        if absolute {
            base.push('/');
        } else {
            base.push('.');
        }
    }
    let tokens = parse_tokens(rest);
    Some(Element {
        db_only,
        base,
        tokens,
    })
}

fn parse_tokens(rest: &str) -> Vec<Token> {
    let bytes = rest.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let mut slashes = 0;
        while i < bytes.len() && bytes[i] == b'/' {
            slashes += 1;
            i += 1;
        }
        if slashes >= 2 {
            tokens.push(Token::Recurse);
        }
        let start = i;
        while i < bytes.len() && bytes[i] != b'/' {
            i += 1;
        }
        if i > start {
            tokens.push(Token::Dir(rest[start..i].to_string()));
        }
    }
    tokens
}

fn search_dir_for<'a>(full: &'a str, variant: &str) -> Option<&'a str> {
    let prefix = full.strip_suffix(variant)?;
    Some(prefix.strip_suffix('/').unwrap_or(prefix))
}

struct BestCandidate {
    dir: String,
    rank: Option<usize>,
    variant: usize,
    full: String,
}

fn consider_candidate(
    db: &crate::db::Db,
    candidate: crate::db::CandidateRef<'_>,
    variant: &str,
    base_rel: &str,
    tokens: &[Token],
    variant_index: usize,
    best: &mut Option<BestCandidate>,
) {
    if !variant.contains('/') && !candidate.name.contains('/') {
        if candidate.name != variant {
            return;
        }
        if !dir_matches(candidate.dir, base_rel, tokens) {
            return;
        }
        let full = crate::db::join_rel(candidate.dir, candidate.name);
        consider_with_rank(
            db,
            candidate.dir,
            candidate.dir_rank,
            &full,
            variant_index,
            best,
        );
    } else {
        let full = crate::db::join_rel(candidate.dir, candidate.name);
        let Some(search_dir) = search_dir_for(&full, variant) else {
            return;
        };
        if !dir_matches(search_dir, base_rel, tokens) {
            return;
        }
        consider_with_rank(db, search_dir, None, &full, variant_index, best);
    }
}

fn consider_with_rank(
    db: &crate::db::Db,
    dir: &str,
    known_rank: Option<usize>,
    full: &str,
    variant_index: usize,
    best: &mut Option<BestCandidate>,
) {
    match best {
        None => {
            *best = Some(BestCandidate {
                dir: dir.to_string(),
                rank: known_rank,
                variant: variant_index,
                full: full.to_string(),
            });
        }
        Some(prev) => {
            let prev_rank = *prev
                .rank
                .get_or_insert_with(|| db.rank(&prev.dir).unwrap_or(usize::MAX));
            let rank = known_rank.unwrap_or_else(|| db.rank(dir).unwrap_or(usize::MAX));
            if (rank, variant_index) < (prev_rank, prev.variant) {
                *prev = BestCandidate {
                    dir: dir.to_string(),
                    rank: Some(rank),
                    variant: variant_index,
                    full: full.to_string(),
                };
            }
        }
    }
}

fn dir_matches(dir: &str, base: &str, tokens: &[Token]) -> bool {
    if tokens.is_empty() {
        return dir == base;
    }
    if dir == base {
        return glob_match("", tokens);
    }
    let rel = if base.is_empty() {
        Some(dir)
    } else {
        dir.strip_prefix(base).and_then(|r| r.strip_prefix('/'))
    };
    match rel {
        Some(rel) => glob_match(rel, tokens),
        None => false,
    }
}

fn glob_match(rel: &str, tokens: &[Token]) -> bool {
    let components: Vec<&str> = if rel.is_empty() {
        Vec::new()
    } else {
        rel.split('/').collect()
    };
    fn go(components: &[&str], tokens: &[Token]) -> bool {
        match tokens.first() {
            None => components.is_empty(),
            Some(Token::Dir(expected)) => {
                !components.is_empty()
                    && components[0] == expected
                    && go(&components[1..], &tokens[1..])
            }
            Some(Token::Recurse) => {
                for skip in 0..=components.len() {
                    if go(&components[skip..], &tokens[1..]) {
                        return true;
                    }
                }
                false
            }
        }
    }
    go(&components, tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_recursive_elements() {
        let e = parse_element("!!/a/b//c//").unwrap();
        assert!(e.db_only);
        assert_eq!(e.base, "/a/b");
        assert_eq!(e.tokens.len(), 3);
        let e = parse_element("/a/tex///").unwrap();
        assert_eq!(e.base, "/a/tex");
        assert_eq!(e.tokens.len(), 1);
    }

    #[test]
    fn glob_semantics() {
        let glob = |rel: &str, pat: &str| glob_match(rel, &parse_tokens(pat));
        assert!(glob("", "//"));
        assert!(glob("a/b", "//"));
        assert!(glob("b", "//b"));
        assert!(glob("a/b", "//b"));
        assert!(!glob("b/c", "//b"));
        assert!(glob("a/x/b/y", "//b//"));
        assert!(glob("a/x/pk/modeless", "//pk//"));
        assert!(!glob("a/x/pk/modeless", "//pk"));
    }

    #[test]
    fn find_with_overlay_preserves_predicate_authority_callback_order_and_casefold_reprobe() {
        use std::cell::{Cell, RefCell};

        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "pdflatex-rs-kpse-overlay-contract-{}-{stamp}",
            std::process::id()
        ));
        for dir in ["a", "b"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("a/noext"), b"disk").unwrap();

        let make_resolver = |paths: &str, casefold: bool| {
            Kpse::with_env_at(
                "pdflatex",
                &root,
                [
                    ("TEXINPUTS".to_string(), paths.to_string()),
                    ("PKFONTS".to_string(), "a:b".to_string()),
                    (
                        "texmf_casefold_search".to_string(),
                        if casefold { "1" } else { "0" }.to_string(),
                    ),
                ],
                &root,
            )
            .unwrap()
        };

        // Predicate retains exact authority even with empty overlay enumeration
        // across Direct, Disk, and PK lookups.
        let empty = Vec::<PathBuf>::new;
        let only_direct = |p: &Path| p == root.join("a/virtual.tex");
        let r = make_resolver("a:b", false);
        assert_eq!(
            r.find_with_overlay("./a/virtual.tex", Format::Tex, &only_direct, &empty),
            Some((PathBuf::from("./a/virtual.tex"), crate::SearchOrigin::Direct))
        );
        assert_eq!(
            r.find_with_overlay("virtual.tex", Format::Tex, &only_direct, &empty),
            Some((PathBuf::from("a/virtual.tex"), crate::SearchOrigin::Disk))
        );
        assert_eq!(
            r.find_with_overlay(
                "pk-only.600pk",
                Format::Pk,
                &|p| p == root.join("b/pk-only.600pk"),
                &empty
            ),
            Some((PathBuf::from("b/pk-only.600pk"), crate::SearchOrigin::Disk))
        );

        // Explicit existing disk input preserves original overlay callback count.
        let calls = Cell::new(0usize);
        assert_eq!(
            r.find_with_overlay(
                "./a/noext",
                Format::Tex,
                &|_| {
                    calls.set(calls.get() + 1);
                    false
                },
                &empty
            ),
            Some((PathBuf::from("./a/noext"), crate::SearchOrigin::Direct))
        );
        assert_eq!(calls.get(), 2);

        // Live enumeration: predicate mutation during first pass is observed by overlay_paths.
        let r = make_resolver("a:b", true);
        let target = root.join("a/LATE.tex");
        let visible = Cell::new(false);
        let probe = |p: &Path| {
            if p.starts_with(root.join("b")) {
                visible.set(true);
            }
            visible.get() && p == target
        };
        let list = || {
            if visible.get() {
                vec![target.clone()]
            } else {
                Vec::new()
            }
        };
        assert_eq!(
            r.find_with_overlay("late.tex", Format::Tex, &probe, &list),
            Some((PathBuf::from("a/LATE.tex"), crate::SearchOrigin::Disk))
        );
        assert!(visible.get());

        // Preloaded negative listing of `a` + first-pass creation of `a/fresh.tex`
        // during probe of `b/fresh.tex`: second exact probe during casefold fallback finds it.
        let r = make_resolver("a:b", true);
        assert!(r.find("warmup-nonexistent.tex", Format::Tex).is_none());
        let created = root.join("a/fresh.tex");
        let keys = || vec![root.join("b/fresh.tex")];
        let create_earlier = |p: &Path| {
            if p == root.join("b/fresh.tex") {
                std::fs::write(&created, b"new").unwrap();
            }
            false
        };
        assert_eq!(
            r.find_with_overlay("fresh.tex", Format::Tex, &create_earlier, &keys),
            Some((PathBuf::from("a/fresh.tex"), crate::SearchOrigin::Disk))
        );

        // Stateful exact predicate sees the second exact pass during casefold fallback.
        let r = make_resolver("a:b", true);
        let seen = RefCell::new(Vec::new());
        let stateful_exact = |path: &Path| {
            if path == root.join("a/stateful.tex") {
                seen.borrow_mut().push(path.to_path_buf());
            }
            seen.borrow().len() >= 2 && path == root.join("a/stateful.tex")
        };
        let potential = || vec![root.join("a/stateful.tex")];
        assert_eq!(
            r.find_with_overlay("stateful.tex", Format::Tex, &stateful_exact, &potential),
            Some((PathBuf::from("a/stateful.tex"), crate::SearchOrigin::Disk))
        );
        assert_eq!(seen.borrow().len(), 2);

        // Candidate parent identity is captured BEFORE any matching overlay callback
        // runs (so retargeting a symlinked search dir inside the callback does not
        // break subsequent canonical parent matches), and matching overlay parents
        // are resolved live without caching.
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;

            // 1) Live canonicalization of matching overlay parent after callback retarget.
            let r = make_resolver("a:b", true);
            let movable_parent = root.join("dynamic");
            symlink("a", &movable_parent).unwrap();
            let alias = movable_parent.join("FOLD.TEX");
            let mutation_trigger = root.join("a/FOLD.TEX");
            let overlay_keys = || vec![alias.clone(), mutation_trigger.clone()];
            let move_parent = |p: &Path| {
                if p == mutation_trigger {
                    std::fs::remove_file(&movable_parent).unwrap();
                    symlink("b", &movable_parent).unwrap();
                }
                p == alias && std::fs::canonicalize(&movable_parent).unwrap() == root.join("b")
            };
            assert_eq!(
                r.find_with_overlay("fold.tex", Format::Tex, &move_parent, &overlay_keys),
                Some((PathBuf::from("b/FOLD.TEX"), crate::SearchOrigin::Disk))
            );

            // 2) Candidate parent symlink retargeted during first matching overlay callback.
            for name in ["old", "new"] {
                std::fs::create_dir(root.join(name)).unwrap();
            }
            let search_parent = root.join("search-link");
            symlink("old", &search_parent).unwrap();
            let r = make_resolver("search-link", true);
            let first = search_parent.join("SWITCH.TEX");
            let second = root.join("old/SWITCH.TEX");
            let switch_keys = || vec![first.clone(), second.clone()];
            let retarget_search_parent = |p: &Path| {
                if p == first {
                    std::fs::remove_file(&search_parent).unwrap();
                    symlink("new", &search_parent).unwrap();
                }
                p == second
            };
            assert_eq!(
                r.find_with_overlay(
                    "switch.tex",
                    Format::Tex,
                    &retarget_search_parent,
                    &switch_keys
                ),
                Some((
                    PathBuf::from("search-link/SWITCH.TEX"),
                    crate::SearchOrigin::Disk
                ))
            );
            assert_eq!(
                std::fs::read_link(&search_parent).unwrap(),
                Path::new("new")
            );
        }

        let _ = std::fs::remove_dir_all(&root);
    }
}

fn casefold_name_matches(name: &OsStr, wanted_lower: &str) -> bool {
    let lossy = name.to_string_lossy();
    if lossy.is_ascii() && wanted_lower.is_ascii() {
        lossy.eq_ignore_ascii_case(wanted_lower)
    } else {
        lossy.to_lowercase() == wanted_lower
    }
}

pub(crate) fn overlay_casefold(
    overlay: Option<&dyn Fn(&Path) -> bool>,
    overlay_paths: Option<&dyn Fn() -> Vec<PathBuf>>,
    candidate: &Path,
) -> Option<PathBuf> {
    let paths = overlay_paths?();
    if paths.is_empty() {
        return None;
    }
    let parent = candidate.parent()?;
    let wanted = candidate.file_name()?.to_string_lossy().to_lowercase();
    if !paths.iter().any(|path| {
        path.file_name()
            .is_some_and(|name| casefold_name_matches(name, &wanted))
    }) {
        return None;
    }
    let parent_identity = std::fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
    for path in paths {
        let Some(file_name) = path.file_name() else {
            continue;
        };
        if !casefold_name_matches(file_name, &wanted) {
            continue;
        }
        let Some(overlay_parent) = path.parent() else {
            continue;
        };
        if overlay_parent != parent
            && std::fs::canonicalize(overlay_parent).ok().as_deref() != Some(&parent_identity)
        {
            continue;
        }
        if path.is_file() || overlay.is_some_and(|probe| probe(&path)) {
            return Some(candidate.with_file_name(file_name));
        }
    }
    None
}
