//! Reading and expanding `texmf.cnf`, plus the path-expansion primitives
//! kpathsea applies to search paths.
//!
//! Implemented from the kpathsea manual (path sources, config files and
//! path expansion chapters) and verified against `kpsewhich`; no kpathsea
//! source is translated here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) type EnvMap = HashMap<String, String>;

/// The four `SELFAUTO*` variables kpathsea derives from the executable
/// location.  The names are kpathsea's (its "parent" is the TeX Live root,
/// not the binary directory's parent).
#[derive(Clone, Debug)]
pub(crate) struct SelfAuto {
    pub loc: PathBuf,
    pub dir: PathBuf,
    pub parent: PathBuf,
    pub grandparent: PathBuf,
}

impl SelfAuto {
    fn from_selfdir(selfdir: &Path) -> SelfAuto {
        fn up(p: &Path) -> PathBuf {
            p.parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("/"))
        }
        let loc = normalize_dir(selfdir);
        let dir = up(&loc);
        let parent = up(&dir);
        let grandparent = up(&parent);
        SelfAuto {
            loc,
            dir,
            parent,
            grandparent,
        }
    }
}

fn normalize_dir(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    let trimmed = s.trim_end_matches('/');
    if trimmed.is_empty() {
        PathBuf::from("/")
    } else {
        PathBuf::from(trimmed)
    }
}

/// The compile-time `TEXMFCNF` value of this kpathsea build (TeX Live
/// 2026), as reported by `kpsewhich --help-formats`.  It is expressed with
/// the `SELFAUTO*` variables so it adapts to the binary's location.
pub(crate) const TEXMFCNF_DEFAULT: &str = "{$SELFAUTOLOC,$SELFAUTOLOC/share/texmf-local/web2c,$SELFAUTOLOC/share/texmf-dist/web2c,$SELFAUTOLOC/share/texmf/web2c,$SELFAUTOLOC/texmf-local/web2c,$SELFAUTOLOC/texmf-dist/web2c,$SELFAUTOLOC/texmf/web2c,$SELFAUTODIR,$SELFAUTODIR/share/texmf-local/web2c,$SELFAUTODIR/share/texmf-dist/web2c,$SELFAUTODIR/share/texmf/web2c,$SELFAUTODIR/texmf-local/web2c,$SELFAUTODIR/texmf-dist/web2c,$SELFAUTODIR/texmf/web2c,$SELFAUTOGRANDPARENT/texmf-local/web2c,$SELFAUTOPARENT,$SELFAUTOPARENT/share/texmf-local/web2c,$SELFAUTOPARENT/share/texmf-dist/web2c,$SELFAUTOPARENT/share/texmf/web2c,$SELFAUTOPARENT/texmf-local/web2c,$SELFAUTOPARENT/texmf-dist/web2c,$SELFAUTOPARENT/texmf/web2c}";

pub(crate) fn compile_default(var: &str) -> Option<&'static str> {
    Some(match var {
        "TEXMFCNF" => TEXMFCNF_DEFAULT,

        // The defaults printed by `kpsewhich --help-formats`.  They are
        // only reached when neither the environment nor texmf.cnf defines
        // the variable (or for default expansion of an extra colon).
        "TEXMFROOT" => "$SELFAUTOPARENT",
        "TEXMFDIST" => "$TEXMFROOT/texmf-dist",
        "TEXMFMAIN" => "$TEXMFDIST",
        "TEXMFLOCAL" => "$SELFAUTOGRANDPARENT/texmf-local",
        "TEXMFSYSVAR" => "$TEXMFROOT/texmf-var",
        "TEXMFSYSCONFIG" => "$TEXMFROOT/texmf-config",
        "TEXMFHOME" => "~/texmf",
        "TEXMFVAR" => "~/.texlive2026/texmf-var",
        "TEXMFCONFIG" => "~/.texlive2026/texmf-config",
        "TEXMF" => {
            "{$TEXMFCONFIG,$TEXMFVAR,$TEXMFHOME,!!$TEXMFLOCAL,!!$TEXMFSYSCONFIG,!!$TEXMFSYSVAR,!!$TEXMFDIST}"
        }
        "TEXMFDBS" => "{!!$TEXMFLOCAL,!!$TEXMFSYSCONFIG,!!$TEXMFSYSVAR,!!$TEXMFDIST}",
        "TEXMFDOTDIR" => ".",
        "VARTEXFONTS" => "$TEXMFVAR/fonts",
        "WEB2C" => "$TEXMF/web2c",

        "TEXINPUTS" => "$TEXMFDOTDIR:$TEXMF/tex/{$progname,generic,latex,}//",
        "TFMFONTS" => "$TEXMFDOTDIR:{$TEXMF/fonts,$VARTEXFONTS}/tfm//",
        "VFFONTS" => "$TEXMFDOTDIR:$TEXMF/fonts/vf//",
        "T1FONTS" => "$TEXMFDOTDIR:$TEXMF/fonts/type1//:$OSFONTDIR//",
        "ENCFONTS" => "$TEXMFDOTDIR:$TEXMF/fonts/enc//",
        "TEXFONTMAPS" => "$TEXMFDOTDIR:$TEXMF/fonts/map/{$progname,pdftex,dvips,}//",
        "TEXFORMATS" => "$TEXMFDOTDIR:$TEXMF/web2c{/$engine,}",
        "BIBINPUTS" => "$TEXMFDOTDIR:$TEXMF/bibtex/bib//",
        "BSTINPUTS" => "$TEXMFDOTDIR:$TEXMF/bibtex/{bst,csf}//",
        "OPENTYPEFONTS" => "$TEXMFDOTDIR:$TEXMF/fonts/{opentype,truetype}//:$OSFONTDIR//",
        "TTFONTS" => "$TEXMFDOTDIR:$TEXMF/fonts/{truetype,opentype}//:$OSFONTDIR//",
        "PKFONTS" => "$TEXMFDOTDIR:{$TEXMF/fonts,$VARTEXFONTS}/pk/{$MAKETEX_MODE,modeless}//",
        "GFFONTS" => "$TEXMFDOTDIR:$TEXMF/fonts/gf/$MAKETEX_MODE//",
        "GLYPHFONTS" => "$TEXMFDOTDIR:$TEXMF/fonts",
        "MISCFONTS" => "$TEXMFDOTDIR:$TEXMF/fonts/misc//",
        "AFMFONTS" => "$TEXMFDOTDIR:$TEXMF/fonts/afm//:$OSFONTDIR//",
        "MFBASES" => "$TEXMFDOTDIR:$TEXMF/web2c{/$engine,}",
        "MPMEMS" => "$TEXMFDOTDIR:$TEXMF/web2c{/$engine,}",
        "MFINPUTS" => "$TEXMFDOTDIR:$TEXMF/metafont//:{$TEXMF/fonts,$VARTEXFONTS}/source//",
        "MPINPUTS" => "$TEXMFDOTDIR:$TEXMF/metapost//",
        "MFTINPUTS" => "$TEXMFDOTDIR:$TEXMF/mft//",
        "TEXPSHEADERS" => "$TEXMFDOTDIR:$TEXMF/{dvips,fonts/{enc,type1,type42,type3}}//",
        "TEXCONFIG" => "$TEXMF/dvips//",
        "INDEXSTYLE" => "$TEXMFDOTDIR:$TEXMF/makeindex//",
        "TEXDOCS" => "$TEXMF/doc//",
        "TEXSOURCES" => "$TEXMFDOTDIR:$TEXMF/source//",
        "TEXMFSCRIPTS" => "$TEXMF/scripts/{$progname,$engine,}//",
        "PDFTEXCONFIG" => "$TEXMFDOTDIR:$TEXMF/pdftex/{$progname,}//",
        _ => return None,
    })
}

/// A `texmf.cnf` file that was actually read while building the resolver.
/// The bytes are retained only when an opt-in observer asks for source
/// provenance; ordinary callers keep the historical parse-and-drop behaviour.
#[derive(Clone, Debug)]
pub(crate) struct ConfigSource {
    pub(crate) path: PathBuf,
    pub(crate) bytes: Option<Arc<[u8]>>,
}

/// All configuration known to the resolver.  Variables from the
/// environment override texmf.cnf; earlier texmf.cnf files (and earlier
/// lines in one file) override later ones.
#[derive(Clone, Debug)]
pub(crate) struct Config {
    pub progname: String,
    pub engine: String,
    pub env: EnvMap,
    pub cnf: HashMap<String, String>,
    pub cnf_files: Vec<PathBuf>,
    /// Actual bytes of the files in `cnf_files`, in the same order, when the
    /// caller requested source provenance.
    pub(crate) sources: Vec<ConfigSource>,
    pub sel: SelfAuto,
}

impl Config {
    /// Relative `TEXMFCNF` elements are resolved under `cwd` instead of the
    /// process working directory.  With `track_sources`, a copy of each
    /// loaded configuration file is taken from the same read that is parsed,
    /// never a later independent re-read.
    pub fn load_in(
        progname: &str,
        engine: &str,
        selfdir: &Path,
        env: EnvMap,
        cwd: Option<&Path>,
        track_sources: bool,
    ) -> Config {
        let progname = progname.rsplit('/').next().unwrap_or(progname).to_string();
        let mut cfg = Config {
            progname,
            engine: engine.to_string(),
            env,
            cnf: HashMap::new(),
            cnf_files: Vec::new(),
            sources: Vec::new(),
            sel: SelfAuto::from_selfdir(selfdir),
        };

        let raw = cfg
            .lookup_raw("TEXMFCNF", true)
            .unwrap_or_else(|| TEXMFCNF_DEFAULT.to_string());
        let elements = cfg.expand_path_string(&raw, &[TEXMFCNF_DEFAULT.to_string()]);

        for element in elements {
            if element.is_empty() {
                continue;
            }
            let dir = crate::self_absolute(cwd, Path::new(&element));
            let file = dir.join("texmf.cnf");
            if file.is_file() {
                if let Ok(data) = std::fs::read(&file) {
                    parse_cnf(&data, &mut cfg.cnf);
                    if track_sources {
                        cfg.sources.push(ConfigSource {
                            path: file.clone(),
                            bytes: Some(Arc::from(data.as_slice())),
                        });
                    }
                    cfg.cnf_files.push(file);
                }
            }
        }
        cfg
    }

    fn env_get(&self, key: &str) -> Option<&str> {
        self.env
            .get(key)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    }

    fn builtin(&self, name: &str) -> Option<String> {
        match name {
            "progname" => Some(self.progname.clone()),
            "engine" => Some(self.engine.clone()),
            "MAKETEX_MODE" => Some("/".to_string()),
            "SELFAUTOLOC" => Some(self.sel.loc.to_string_lossy().into_owned()),
            "SELFAUTODIR" => Some(self.sel.dir.to_string_lossy().into_owned()),
            "SELFAUTOPARENT" => Some(self.sel.parent.to_string_lossy().into_owned()),
            "SELFAUTOGRANDPARENT" => Some(self.sel.grandparent.to_string_lossy().into_owned()),
            _ => None,
        }
    }

    /// Raw value, before variable expansion.  `qualified` selects the
    /// `VAR_progname` environment name and `VAR.progname` config line.
    pub fn lookup_raw(&self, name: &str, qualified: bool) -> Option<String> {
        if qualified {
            let env_name = format!("{name}_{}", self.progname);
            if let Some(v) = self.env_get(&env_name) {
                return Some(v.to_string());
            }
        }
        if let Some(v) = self.env_get(name) {
            return Some(v.to_string());
        }
        if let Some(v) = self.builtin(name) {
            return Some(v);
        }
        if qualified {
            let key = format!("{name}.{}", self.progname);
            if let Some(v) = self.cnf.get(&key) {
                return Some(v.clone());
            }
        }
        if let Some(v) = self.cnf.get(name) {
            return Some(v.clone());
        }
        compile_default(name).map(str::to_string)
    }

    pub fn var_value(&self, name: &str) -> Option<String> {
        let raw = self.lookup_raw(name, true)?;
        Some(self.expand_vars(&raw, 0))
    }

    /// The priority chain for a search-path variable: environment with the
    /// program suffix, plain environment, qualified texmf.cnf, plain
    /// texmf.cnf, then (optionally) the compile-time default.  Empty values
    /// are treated as undefined, as kpathsea does for empty environment
    /// variables.
    pub fn var_chain(&self, name: &str, include_default: bool) -> Vec<String> {
        let mut out = Vec::new();
        let env_name = format!("{name}_{}", self.progname);
        let mut push = |v: Option<&String>| {
            if let Some(v) = v {
                if !v.is_empty() {
                    out.push(v.clone());
                }
            }
        };
        push(self.env.get(&env_name));
        push(self.env.get(name));
        let key = format!("{name}.{}", self.progname);
        push(self.cnf.get(&key));
        push(self.cnf.get(name));
        if include_default {
            if let Some(default) = compile_default(name) {
                out.push(default.to_string());
            }
        }
        out
    }

    pub fn expand_vars(&self, s: &str, depth: usize) -> String {
        if depth > 64 {
            return s.to_string();
        }
        let bytes = s.as_bytes();
        let mut out = String::with_capacity(s.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] != b'$' {
                let ch = s[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
                continue;
            }
            let start = i;
            i += 1;
            let (name, end) = if i < bytes.len() && bytes[i] == b'{' {
                match s[i + 1..].find('}') {
                    Some(off) => (s[i + 1..i + 1 + off].to_string(), i + 2 + off),
                    None => {
                        out.push('$');
                        continue;
                    }
                }
            } else {
                let mut j = i;
                while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                    j += 1;
                }
                if j == i {
                    out.push('$');
                    continue;
                }
                (s[i..j].to_string(), j)
            };
            match self.lookup_raw(&name, false) {
                Some(value) => out.push_str(&self.expand_vars(&value, depth + 1)),
                None => out.push_str(&s[start..end]),
            }
            i = end;
        }
        out
    }

    /// Full path expansion: default expansion, variable expansion, tilde,
    /// braces, KPSE_DOT.  Returns the individual path elements; `//` and
    /// `!!` are preserved for the caller.
    pub fn expand_path_string(&self, raw: &str, fallbacks: &[String]) -> Vec<String> {
        let defaulted = expand_default(raw, fallbacks);
        let expanded = self.expand_vars(&defaulted, 0);
        let mut out = Vec::new();
        // Split the path before brace expansion so a brace in a later
        // element does not repeat earlier elements (`.:{a,b}` is `.`, `a`,
        // `b`, not `.:a:.:b`).  Colons inside braces are alternative
        // separators, so the split must respect nesting.
        for element in split_path_elements(&expanded) {
            if element.is_empty() {
                continue;
            }
            let braced = brace_expand(element);
            for alternative in braced.split(':') {
                if alternative.is_empty() {
                    continue;
                }
                let element = self.tilde_expand(alternative);
                out.push(self.kpse_dot(element));
            }
        }
        out
    }

    fn kpse_dot(&self, element: String) -> String {
        if element == "." {
            if let Some(dot) = self.env_get("KPSE_DOT") {
                return dot.to_string();
            }
        }
        element
    }

    fn tilde_expand(&self, element: &str) -> String {
        if !element.starts_with('~') {
            return element.to_string();
        }
        let (user, rest) = match element[1..].find('/') {
            Some(slash) => (&element[1..1 + slash], &element[1 + slash..]),
            None => (&element[1..], ""),
        };
        let home = if user.is_empty() {
            self.env_get("HOME").map(str::to_string)
        } else {
            passwd_home(user)
        };
        let Some(mut home) = home else {
            return element.to_string();
        };
        while home.len() > 1 && home.ends_with('/') {
            home.pop();
        }
        if home.is_empty() {
            home.push('.');
        }
        format!("{home}{rest}")
    }
}

fn passwd_home(user: &str) -> Option<String> {
    let data = std::fs::read_to_string("/etc/passwd").ok()?;
    for line in data.lines() {
        let mut fields = line.split(':');
        if fields.next() == Some(user) {
            let _password = fields.next()?;
            let _uid = fields.next()?;
            let _gid = fields.next()?;
            let _gecos = fields.next()?;
            return fields.next().map(str::to_string);
        }
    }
    None
}

/// Parse one texmf.cnf file.  First definition wins, including within the
/// same file; `;` is a path separator on Unix and becomes `:`.
pub(crate) fn parse_cnf(data: &[u8], out: &mut HashMap<String, String>) {
    let text = String::from_utf8_lossy(data);
    let mut logical = String::new();
    for physical in text.split('\n') {
        let physical = physical.strip_suffix('\r').unwrap_or(physical);
        logical.push_str(physical);
        if logical.ends_with('\\') {
            logical.pop();
            continue;
        }
        parse_cnf_line(&logical, out);
        logical.clear();
    }
    if !logical.is_empty() {
        parse_cnf_line(&logical, out);
    }
}

fn strip_comment(line: &str) -> &str {
    let mut prev_ws = true;
    for (i, ch) in line.char_indices() {
        if (ch == '%' || ch == '#') && prev_ws {
            return &line[..i];
        }
        prev_ws = ch.is_whitespace();
    }
    line
}

fn parse_cnf_line(line: &str, out: &mut HashMap<String, String>) {
    let line = strip_comment(line);
    let line = line.trim_end();
    if line.trim().is_empty() {
        return;
    }
    let line = line.trim_start();
    let mut split = line.len();
    for (i, ch) in line.char_indices() {
        if ch.is_whitespace() || ch == '=' {
            split = i;
            break;
        }
    }
    let name = &line[..split];
    if name.is_empty() {
        return;
    }
    let mut rest = &line[split..];
    rest = rest.trim_start();
    if let Some(after) = rest.strip_prefix('=') {
        rest = after.trim_start();
    } else if rest.starts_with('.') {
        // `var .;/some/path` is parsed by kpathsea as an empty value with a
        // program qualifier.  None of the distributed files use it; leave
        // the line alone rather than inventing a value.
        return;
    }
    let value = rest.trim_end().replace(';', ":");
    out.entry(name.to_string()).or_insert(value);
}

/// Insert the next-highest-priority path at one extra colon: leading first,
/// then trailing, then the first doubled colon.  Only one colon is changed.
pub(crate) fn expand_default(value: &str, fallbacks: &[String]) -> String {
    let fallback = if fallbacks.is_empty() {
        String::new()
    } else {
        expand_default(&fallbacks[0], &fallbacks[1..])
    };

    if let Some(rest) = value.strip_prefix(':') {
        if rest.is_empty() {
            return fallback;
        }
        return format!("{fallback}:{rest}");
    }
    if value.len() > 1 && value.ends_with(':') {
        return format!("{}:{fallback}", &value[..value.len() - 1]);
    }
    if let Some(pos) = value.find("::") {
        return format!("{}:{fallback}:{}", &value[..pos], &value[pos + 2..]);
    }
    value.to_string()
}

/// Brace expansion, right-to-left as kpathsea does it.  An empty pair of
/// braces expands to one empty alternative; elements inside a brace list
/// may be separated by `,` or by the path separator (`:`).
pub(crate) fn brace_expand(s: &str) -> String {
    // Find the rightmost *top-level* opening brace.  Non-nested braces are
    // expanded right to left, while braces nested inside an alternative are
    // handled when that alternative is recursed into.
    let bytes = s.as_bytes();
    let mut open = None;
    let mut depth = 0usize;
    for i in 0..bytes.len() {
        match bytes[i] {
            b'{' => {
                if depth == 0 {
                    if let Some(close) = matching_brace(s, i + 1) {
                        open = Some((i, close));
                    }
                }
                depth += 1;
            }
            b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    let Some((start, end)) = open else {
        return s.to_string();
    };
    let body = &s[start + 1..end];
    let alts = split_brace_alts(body);
    let prefix = &s[..start];
    let suffix = &s[end + 1..];
    let mut results = Vec::with_capacity(alts.len());
    for alt in alts {
        let replaced = format!("{prefix}{alt}{suffix}");
        results.push(brace_expand(&replaced));
    }
    results.join(":")
}

fn split_path_elements(path: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut last = 0usize;
    for (i, ch) in path.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => {
                out.push(&path[last..i]);
                last = i + 1;
            }
            _ => {}
        }
    }
    out.push(&path[last..]);
    out
}

fn matching_brace(s: &str, from: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    for i in from..bytes.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' if depth == 0 => return Some(i),
            b'}' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn split_brace_alts(body: &str) -> Vec<&str> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut last = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(&body[last..i]);
                last = i + 1;
            }
            b':' if depth == 0 => {
                out.push(&body[last..i]);
                last = i + 1;
            }
            _ => {}
        }
    }
    out.push(&body[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn braces_match_kpathsea() {
        assert_eq!(brace_expand("x{}y"), "xy");
        assert_eq!(brace_expand("x{,}y"), "xy:xy");
        assert_eq!(brace_expand("x{a,b}y"), "xay:xby");
        assert_eq!(brace_expand("x{A,B{1,2}}y"), "xAy:xB1y:xB2y");
        assert_eq!(brace_expand("x{A,B}{1,2}y"), "xA1y:xB1y:xA2y:xB2y");
        assert_eq!(brace_expand("{a:b}c"), "ac:bc");
        assert_eq!(brace_expand("x{a,}"), "xa:x");
    }

    #[test]
    fn defaults_expand_one_colon() {
        let fallback = vec!["D".to_string()];
        assert_eq!(expand_default("/a:", &fallback), "/a:D");
        assert_eq!(expand_default(":/a", &fallback), "D:/a");
        assert_eq!(expand_default("/a::/b", &fallback), "/a:D:/b");
        assert_eq!(expand_default(":", &fallback), "D");
        assert_eq!(expand_default("/a", &fallback), "/a");
    }

    #[test]
    fn cnf_first_wins_and_qualifiers() {
        let mut map = HashMap::new();
        parse_cnf(
            b"% c\nA = one\nA = two\nA.pdftex = program\nB = x;y\nC = a%b  % trailing\n",
            &mut map,
        );
        assert_eq!(map["A"], "one");
        assert_eq!(map["A.pdftex"], "program");
        assert_eq!(map["B"], "x:y");
        assert_eq!(map["C"], "a%b");
    }

    #[test]
    fn cnf_continuation_keeps_indentation() {
        let mut map = HashMap::new();
        parse_cnf(b"A = one\\\n  two\n", &mut map);
        assert_eq!(map["A"], "one  two");
    }
}
