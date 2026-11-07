//! The `ls-R` filename database.
//!
//! Parsing follows the documented `ls -R` format: directory headers start
//! with `/`, `./` or `../` and end with `:`; every other line is an entry in
//! the most recent directory.  Directories whose names start with a dot are
//! ignored, as are entries that name a directory.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub(crate) struct Db {
    root: PathBuf,
    dirs: HashSet<String>,
    children: HashMap<String, Vec<String>>,
    files: HashSet<String>,
    lower_files: HashMap<String, String>,
    aliases: HashMap<String, String>,
}

impl Db {
    /// Load `<root>/ls-R` (and its optional sibling `aliases`).  Returns
    /// `None` when the database does not exist or cannot be read.
    pub fn load(root: &Path) -> Option<Db> {
        let data = std::fs::read(root.join("ls-R")).ok()?;
        let text = String::from_utf8_lossy(&data);
        let mut db = Db {
            root: root.to_path_buf(),
            dirs: HashSet::new(),
            children: HashMap::new(),
            files: HashSet::new(),
            lower_files: HashMap::new(),
            aliases: HashMap::new(),
        };
        db.dirs.insert(String::new());

        let mut headers = Vec::new();
        let mut entries: Vec<(String, String)> = Vec::new();
        let mut current: Option<String> = None;

        for physical in text.split('\n') {
            let line = physical.strip_suffix('\r').unwrap_or(physical);
            if line.is_empty() {
                continue;
            }
            if let Some(dir) = directory_header(line, root) {
                match dir {
                    Some(rel) => {
                        if hidden_path(&rel) {
                            current = None;
                        } else {
                            headers.push(rel.clone());
                            current = Some(rel);
                        }
                    }
                    None => current = None,
                }
            } else if let Some(dir) = &current {
                if line == "." || line == ".." {
                    continue;
                }
                entries.push((dir.clone(), line.to_string()));
            }
        }

        for dir in &headers {
            db.dirs.insert(dir.clone());
        }
        // Build the directory tree in header order.  ls -R emits a parent
        // before its children, so this also reproduces the readdir order in
        // which kpathsea expands `//`.
        let mut seen_child = HashSet::new();
        for dir in &headers {
            if dir.is_empty() {
                continue;
            }
            let parent = match dir.rsplit_once('/') {
                Some((parent, _)) => parent.to_string(),
                None => String::new(),
            };
            if !db.dirs.contains(&parent) {
                db.dirs.insert(parent.clone());
            }
            if seen_child.insert(dir.clone()) {
                db.children.entry(parent).or_default().push(dir.clone());
            }
        }

        for (dir, name) in entries {
            if !db.dirs.contains(&dir) {
                continue;
            }
            let full = join_rel(&dir, &name);
            if db.dirs.contains(&full) {
                continue; // a directory entry, not a file
            }
            if db.files.insert(full.clone()) {
                db.lower_files
                    .entry(full.to_lowercase())
                    .or_insert(full.clone());
            }
        }

        db.load_aliases();
        Some(db)
    }

    fn load_aliases(&mut self) {
        let Ok(data) = std::fs::read(self.root.join("aliases")) else {
            return;
        };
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

    /// All directories at or below `base`, breadth-first.  The root itself
    /// is first, then its direct subdirectories, then their children.
    pub fn dirs_under(&self, base: &str) -> Vec<String> {
        if !base.is_empty() && !self.dirs.contains(base) {
            return Vec::new();
        }
        let mut queue = VecDeque::new();
        queue.push_back(base.to_string());
        let mut out = Vec::with_capacity(64);
        while let Some(dir) = queue.pop_front() {
            out.push(dir.clone());
            if let Some(children) = self.children.get(&dir) {
                for child in children {
                    queue.push_back(child.clone());
                }
            }
        }
        out
    }

    /// Look up `name` relative to `dir` in this database.  With
    /// `casefold`, an inexact case-insensitive match is accepted.  Returns
    /// the *actual* relative path (the file name may differ in case).
    pub fn find_in_dir(&self, dir: &str, name: &str, casefold: bool) -> Option<String> {
        let full = join_rel(dir, name);
        if self.files.contains(&full) {
            return Some(full);
        }
        if let Some(real) = self.alias_target(name) {
            let aliased = join_rel(dir, &real);
            if self.files.contains(&aliased) {
                return Some(aliased);
            }
        }
        if casefold {
            if let Some(actual) = self.lower_files.get(&full.to_lowercase()) {
                return Some(actual.clone());
            }
        }
        None
    }

    fn alias_target(&self, name: &str) -> Option<String> {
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

fn directory_header(line: &str, root: &Path) -> Option<Option<String>> {
    let without_colon = line.strip_suffix(':')?;
    if without_colon == "./" || without_colon == "." {
        return Some(Some(String::new()));
    }
    if let Some(rel) = without_colon.strip_prefix("./") {
        return Some(Some(rel.trim_end_matches('/').to_string()));
    }
    if without_colon.starts_with("../") {
        return Some(None);
    }
    if without_colon.starts_with('/') {
        let path = Path::new(without_colon);
        let rel = path.strip_prefix(root).ok()?;
        return Some(Some(
            rel.to_string_lossy().trim_end_matches('/').to_string(),
        ));
    }
    None
}

fn hidden_path(rel: &str) -> bool {
    rel.split('/').any(|part| part.starts_with('.'))
}

fn join_rel(dir: &str, name: &str) -> String {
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
            "lrs-kpse-db-{tag}-{}-{}",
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
        assert_eq!(
            db.find_in_dir("tex/latex/base", "LATEX.LTX", true),
            Some("tex/latex/base/latex.ltx".to_string())
        );
        assert_eq!(db.find_in_dir("", "tex", false), None);
        assert_eq!(db.dirs_under("").len(), 4);
        assert_eq!(db.dirs_under("tex").len(), 3);
        std::fs::remove_dir_all(root).unwrap();
    }
}
