//! A small BibTeX database reader.
//!
//! This is not a BibTeX interpreter.  It reads the common `.bib` syntax
//! (braced/quoted values, `@string` macros and concatenation) and turns the
//! cited entries into a `thebibliography` environment.  The result is fed back
//! through the normal LaTeX parser, so citations and formatting behave exactly
//! like a hand-written bibliography.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

#[derive(Clone, Debug)]
struct Entry {
    key: String,
    kind: String,
    fields: BTreeMap<String, String>,
}

/// Replace unresolved `\bibliography{...}` commands with a generated
/// `thebibliography` environment.  `.bbl` files are handled earlier by the
/// textual include pass; this is the fallback for sources that only ship a
/// `.bib` file.
pub fn resolve_bibliographies(source: &str, base: &Path) -> String {
    resolve_bibliographies_with_job(source, base, None)
}

/// Like [`resolve_bibliographies`], but prefers the preprocessed `.bbl` for
/// the given job name (as LaTeX's `\bibliography` does).
pub fn resolve_bibliographies_with_job(source: &str, base: &Path, job: Option<&str>) -> String {
    if !source.contains("\\bibliography") {
        return source.to_string();
    }
    let bbl = job.and_then(|job| {
        let path = base.join(format!("{job}.bbl"));
        std::fs::read_to_string(path).ok()
    });
    let cited = cited_keys(source);
    let all = cited.is_empty() || has_nocite_all(source);
    let mut out = String::with_capacity(source.len());
    let mut last = 0;
    let mut search = 0;
    while let Some((start, files, end)) = find_bibliography(source, search) {
        out.push_str(&source[last..start]);
        if let Some(bbl) = &bbl {
            out.push_str(bbl);
            last = end;
            search = end;
            continue;
        }
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        for file in files.split(',') {
            let file = file.trim();
            let path = base.join(format!("{file}.bib"));
            if let Ok(text) = std::fs::read_to_string(&path) {
                for entry in parse_entries(&text) {
                    if seen.insert(entry.key.clone()) {
                        entries.push(entry);
                    }
                }
            }
        }
        if entries.is_empty() {
            out.push_str(&source[start..end]);
        } else {
            let order = if all {
                entries.iter().map(|e| e.key.clone()).collect::<Vec<_>>()
            } else {
                cited.clone()
            };
            let by_key: HashMap<&str, &Entry> =
                entries.iter().map(|e| (e.key.as_str(), e)).collect();
            let mut used = HashSet::new();
            let mut selected = Vec::new();
            for key in order {
                if used.contains(key.as_str()) {
                    continue;
                }
                if let Some(entry) = by_key.get(key.as_str()) {
                    used.insert(key.clone());
                    selected.push((*entry).clone());
                }
            }
            if selected.is_empty() {
                out.push_str(&source[start..end]);
            } else {
                selected.sort_by(|a, b| plain_sort_key(a).cmp(&plain_sort_key(b)));
                out.push_str(&render(&selected));
            }
        }
        last = end;
        search = end;
    }
    out.push_str(&source[last..]);
    out
}

fn find_bibliography(source: &str, from: usize) -> Option<(usize, String, usize)> {
    let mut i = from;
    let bytes = source.as_bytes();
    while i < source.len() {
        if bytes[i] == b'%' && (i == 0 || bytes[i - 1] != b'\\') {
            while i < source.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if source[i..].starts_with("\\bibliography") {
            let after = i + "\\bibliography".len();
            let mut j = after;
            while j < source.len() && source.as_bytes()[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < source.len() && source.as_bytes()[j] == b'{' {
                if let Some((body, end)) = read_braced(source, j) {
                    return Some((i, body, end));
                }
            }
        }
        i += char_len(source, i);
    }
    None
}

fn cited_keys(source: &str) -> Vec<String> {
    let names = [
        "\\cite",
        "\\citep",
        "\\citet",
        "\\newcite",
        "\\shortcite",
        "\\parencite",
        "\\textcite",
        "\\autocite",
        "\\citeauthor",
        "\\citeyear",
    ];
    let mut keys = Vec::new();
    let mut i = 0;
    while i < source.len() {
        if source.as_bytes()[i] == b'%' && (i == 0 || source.as_bytes()[i - 1] != b'\\') {
            while i < source.len() && source.as_bytes()[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let mut found = false;
        for name in names {
            if source[i..].starts_with(name) {
                let mut j = i + name.len();
                // Optional arguments: \cite[see][p. 2]{key}
                while let Some(k) = next_non_space(source, j) {
                    if source.as_bytes()[k] == b'[' {
                        if let Some((_, end)) = read_bracketed(source, k) {
                            j = end;
                            continue;
                        }
                    }
                    break;
                }
                if let Some(k) = next_non_space(source, j) {
                    if source.as_bytes()[k] == b'{' {
                        if let Some((body, end)) = read_braced(source, k) {
                            for key in body.split(',') {
                                let key = key.trim();
                                if !key.is_empty() {
                                    keys.push(key.to_string());
                                }
                            }
                            i = end;
                            found = true;
                            break;
                        }
                    }
                }
            }
        }
        if found {
            continue;
        }
        i += char_len(source, i);
    }
    keys
}

fn has_nocite_all(source: &str) -> bool {
    let mut i = 0;
    while let Some(pos) = source[i..].find("\\nocite") {
        let j = i + pos + "\\nocite".len();
        if let Some(k) = next_non_space(source, j) {
            if let Some((body, _)) = read_braced(source, k) {
                if body.trim() == "*" {
                    return true;
                }
            }
        }
        i = (j + 1).min(source.len());
        while i < source.len() && !source.is_char_boundary(i) {
            i += 1;
        }
    }
    false
}

fn next_non_space(source: &str, mut i: usize) -> Option<usize> {
    while i < source.len() && source.as_bytes()[i].is_ascii_whitespace() {
        i += 1;
    }
    (i < source.len()).then_some(i)
}

fn char_len(source: &str, i: usize) -> usize {
    source[i..].chars().next().map_or(1, |c| c.len_utf8())
}

fn read_braced(source: &str, open: usize) -> Option<(String, usize)> {
    let mut depth = 0i32;
    let mut i = open;
    while i < source.len() {
        match source.as_bytes()[i] {
            b'\\' => {
                i += 1;
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((source[open + 1..i].to_string(), i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn read_bracketed(source: &str, open: usize) -> Option<(String, usize)> {
    let mut depth = 0i32;
    let mut i = open;
    while i < source.len() {
        match source.as_bytes()[i] {
            b'\\' => i += 1,
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some((source[open + 1..i].to_string(), i + 1));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn parse_entries(text: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut macros: HashMap<String, String> = standard_macros();
    let mut i = 0;
    while let Some(pos) = text[i..].find('@') {
        i += pos + 1;
        let Some(start) = next_non_space(text, i) else {
            break;
        };
        let mut j = start;
        while j < text.len() && text.as_bytes()[j].is_ascii_alphabetic() {
            j += 1;
        }
        let kind = text[start..j].to_ascii_lowercase();
        if kind.is_empty() {
            continue;
        }
        let Some(open) = next_non_space(text, j) else {
            break;
        };
        if text.as_bytes()[open] != b'{' {
            i = open;
            continue;
        }
        let Some((body, end)) = read_braced(text, open) else {
            break;
        };
        i = end;
        match kind.as_str() {
            "comment" | "preamble" => {}
            "string" => parse_string(&body, &mut macros),
            _ => {
                if let Some(entry) = parse_entry(&kind, &body, &macros) {
                    entries.push(entry);
                }
            }
        }
    }
    entries
}

fn parse_string(body: &str, macros: &mut HashMap<String, String>) {
    for part in body.split(',') {
        let Some(eq) = part.find('=') else { continue };
        let name = part[..eq].trim().to_ascii_lowercase();
        let value = unquote(part[eq + 1..].trim());
        if !name.is_empty() {
            macros.insert(name, value);
        }
    }
}

fn parse_entry(kind: &str, body: &str, macros: &HashMap<String, String>) -> Option<Entry> {
    let comma = body.find(',')?;
    let key = body[..comma].trim().to_string();
    if key.is_empty() {
        return None;
    }
    let mut fields = BTreeMap::new();
    let mut i = comma + 1;
    while i < body.len() {
        while i < body.len()
            && (body.as_bytes()[i].is_ascii_whitespace() || body.as_bytes()[i] == b',')
        {
            i += 1;
        }
        if i >= body.len() {
            break;
        }
        let name_start = i;
        while i < body.len()
            && (body.as_bytes()[i].is_ascii_alphanumeric()
                || matches!(body.as_bytes()[i], b'_' | b'-' | b':'))
        {
            i += 1;
        }
        let name = body[name_start..i].trim().to_ascii_lowercase();
        while i < body.len() && body.as_bytes()[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= body.len() || body.as_bytes()[i] != b'=' {
            continue;
        }
        i += 1;
        let (value, next) = parse_value(body, i, macros);
        i = next;
        if !name.is_empty() {
            fields.insert(name, value.trim().to_string());
        }
    }
    Some(Entry {
        key,
        kind: kind.to_string(),
        fields,
    })
}

fn parse_value(text: &str, mut i: usize, macros: &HashMap<String, String>) -> (String, usize) {
    let mut out = String::new();
    loop {
        while i < text.len() && text.as_bytes()[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= text.len() {
            break;
        }
        let c = text.as_bytes()[i];
        if c == b'{' {
            if let Some((body, end)) = read_braced(text, i) {
                out.push_str(&body);
                i = end;
            } else {
                break;
            }
        } else if c == b'"' {
            let start = i + 1;
            i += 1;
            while i < text.len() {
                if text.as_bytes()[i] == b'\\' {
                    i = (i + 2).min(text.len());
                    continue;
                }
                if text.as_bytes()[i] == b'"' {
                    break;
                }
                i += char_len(text, i);
            }
            out.push_str(&text[start..i.min(text.len())]);
            i = (i + 1).min(text.len());
        } else {
            let start = i;
            while i < text.len() && !matches!(text.as_bytes()[i], b',' | b'}' | b'#' | b'\n') {
                i += 1;
            }
            let token = text[start..i].trim();
            if let Some(value) = macros.get(&token.to_ascii_lowercase()) {
                out.push_str(value);
            } else {
                out.push_str(token);
            }
        }
        while i < text.len() && text.as_bytes()[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < text.len() && text.as_bytes()[i] == b'#' {
            i += 1;
            continue;
        }
        break;
    }
    (out, i)
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('{') && s.ends_with('}') {
        s[1..s.len() - 1].to_string()
    } else if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

fn standard_macros() -> HashMap<String, String> {
    let months = [
        ("jan", "January"),
        ("feb", "February"),
        ("mar", "March"),
        ("apr", "April"),
        ("may", "May"),
        ("jun", "June"),
        ("jul", "July"),
        ("aug", "August"),
        ("sep", "September"),
        ("oct", "October"),
        ("nov", "November"),
        ("dec", "December"),
    ];
    months
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn render(entries: &[Entry]) -> String {
    let mut out = format!(
        "\\begin{{thebibliography}}{{{}}}\n",
        (entries.len() + 1).max(9)
    );
    for entry in entries {
        out.push_str(&format!("\\bibitem{{{}}}\n", entry.key));
        out.push_str(&format_entry(entry));
        out.push_str("\n\n");
    }
    out.push_str("\\end{thebibliography}\n");
    out
}

fn format_entry(entry: &Entry) -> String {
    let mut parts = Vec::new();
    let authors = entry
        .fields
        .get("author")
        .or_else(|| entry.fields.get("editor"));
    if let Some(author) = authors {
        parts.push(format!("{}.", trim_period(&format_names(author))));
    }
    let title = entry.fields.get("title").map(|t| title_case(t));
    let year = entry
        .fields
        .get("year")
        .or_else(|| entry.fields.get("date"))
        .map(|s| s.trim().to_string());
    match entry.kind.as_str() {
        "article" => {
            if let Some(title) = &title {
                parts.push(format!("{}.", trim_period(title)));
            }
            if let Some(journal) = entry.fields.get("journal") {
                let mut venue = format!("\\emph{{{}}}", trim_period(journal));
                if let Some(volume) = entry.fields.get("volume") {
                    venue.push_str(&format!(" {volume}"));
                    if let Some(number) = entry.fields.get("number") {
                        venue.push_str(&format!("({number})"));
                    }
                }
                if let Some(pages) = entry.fields.get("pages") {
                    venue.push_str(&format!(":{}", pages.replace('-', "--")));
                }
                if let Some(year) = &year {
                    venue.push_str(&format!(", {year}."));
                } else {
                    venue.push('.');
                }
                parts.push(venue);
            } else if let Some(year) = &year {
                parts.push(format!("{year}."));
            }
        }
        "inproceedings" | "conference" => {
            if let Some(title) = &title {
                parts.push(format!("{}.", trim_period(title)));
            }
            if let Some(book) = entry.fields.get("booktitle") {
                let mut venue = format!("In \\emph{{{}}}", trim_period(book));
                if let Some(pages) = entry.fields.get("pages") {
                    venue.push_str(&format!(", pages {}", pages.replace('-', "--")));
                }
                if let Some(year) = &year {
                    venue.push_str(&format!(", {year}."));
                } else {
                    venue.push('.');
                }
                parts.push(venue);
            } else if let Some(year) = &year {
                parts.push(format!("{year}."));
            }
        }
        "book" => {
            if let Some(title) = &title {
                parts.push(format!("\\emph{{{}}}.", trim_period(title)));
            }
            if let Some(publisher) = entry.fields.get("publisher") {
                let mut place = trim_period(publisher).to_string();
                if let Some(year) = &year {
                    place.push_str(&format!(", {year}"));
                }
                parts.push(format!("{place}."));
            } else if let Some(year) = &year {
                parts.push(format!("{year}."));
            }
        }
        "phdthesis" => {
            if let Some(title) = &title {
                parts.push(format!("\\emph{{{}}}.", trim_period(title)));
            }
            parts.push("PhD thesis.".to_string());
            if let Some(year) = &year {
                parts.push(format!("{year}."));
            }
        }
        "mastersthesis" => {
            if let Some(title) = &title {
                parts.push(format!("\\emph{{{}}}.", trim_period(title)));
            }
            parts.push("Master's thesis.".to_string());
            if let Some(year) = &year {
                parts.push(format!("{year}."));
            }
        }
        "techreport" => {
            if let Some(title) = &title {
                parts.push(format!("{}.", trim_period(title)));
            }
            if let Some(institution) = entry.fields.get("institution") {
                parts.push(format!("{}.", trim_period(institution)));
            }
            if let Some(year) = &year {
                parts.push(format!("{year}."));
            }
        }
        _ => {
            if let Some(title) = &title {
                parts.push(format!("{}.", trim_period(title)));
            }
            if let Some(year) = &year {
                parts.push(format!("{year}."));
            }
        }
    }
    if parts.is_empty() {
        entry
            .fields
            .iter()
            .map(|(k, v)| format!("{}: {}", k, v))
            .collect::<Vec<_>>()
            .join(", ")
    } else {
        parts.join(" \\LRSnewblock ")
    }
}

fn plain_sort_key(entry: &Entry) -> (String, String, String) {
    let author = entry
        .fields
        .get("author")
        .or_else(|| entry.fields.get("editor"))
        .map(|s| {
            split_names(s)
                .first()
                .map(|n| {
                    n.split(',')
                        .next()
                        .unwrap_or(n)
                        .split_whitespace()
                        .last()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let year = entry
        .fields
        .get("year")
        .or_else(|| entry.fields.get("date"))
        .cloned()
        .unwrap_or_default();
    let title = entry
        .fields
        .get("title")
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    (author, year, title)
}

fn split_names(raw: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => {
                depth += 1;
                current.push(c);
            }
            '}' => {
                depth -= 1;
                current.push(c);
            }
            ' ' if depth == 0 && current.to_ascii_lowercase().ends_with("and") => {
                let trimmed = current.trim_end();
                let cut = trimmed.len().saturating_sub(3);
                names.push(trimmed[..cut].trim().to_string());
                current.clear();
            }
            _ => current.push(c),
        }
    }
    if !current.trim().is_empty() {
        names.push(current.trim().to_string());
    }
    names.retain(|n| !n.is_empty());
    names
}

fn format_names(raw: &str) -> String {
    let names = split_names(raw);
    let total = names.len();
    let others = names
        .iter()
        .any(|n| n.trim().eq_ignore_ascii_case("others"));
    let keep = if total > 3 { 3 } else { total };
    let formatted: Vec<String> = names
        .iter()
        .filter(|n| !n.trim().eq_ignore_ascii_case("others"))
        .take(keep)
        .map(|n| format_name(n))
        .collect();
    let mut out = match formatted.len() {
        0 => String::new(),
        1 => formatted[0].clone(),
        2 => format!("{} and {}", formatted[0], formatted[1]),
        _ => format!("{}, {}, and {}", formatted[0], formatted[1], formatted[2]),
    };
    if total > 3 || others {
        if formatted.len() > 1 {
            out = formatted.join(", ");
        } else if let Some(first) = formatted.first() {
            out = first.clone();
        }
        out.push_str(", et al.");
        return out;
    }
    out
}

fn format_name(name: &str) -> String {
    let name = name.trim().trim_matches(|c| c == '{' || c == '}');
    if let Some((last, first)) = name.split_once(',') {
        format!("{} {}", first.trim(), last.trim())
    } else {
        name.to_string()
    }
}

fn title_case(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut capitalize = true;
    let mut chars = title.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '{' {
            // Braced groups protect their spelling (e.g. {TeX}, {BERT}).
            let mut depth = 1;
            out.push(c);
            while let Some(&inner) = chars.peek() {
                chars.next();
                out.push(inner);
                if inner == '{' {
                    depth += 1;
                } else if inner == '}' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            capitalize = false;
            continue;
        }
        if capitalize && c.is_alphabetic() {
            out.push(c.to_ascii_uppercase());
            capitalize = false;
        } else {
            out.push(c.to_ascii_lowercase());
            if c == ':' {
                capitalize = true;
            } else if capitalize && c.is_whitespace() {
                capitalize = true;
            }
        }
    }
    out
}

fn trim_period(s: &str) -> &str {
    s.trim().trim_end_matches('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_renders_cited_entries() {
        let dir = std::env::temp_dir().join(format!("loom-bib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("refs.bib"),
            r#"@article{knuth,
  author = {Donald E. Knuth},
  title = {The {TeX}book},
  journal = {Addison-Wesley},
  year = {1984}
}
@book{lamport,
  author = {Leslie Lamport},
  title = {LaTeX: A Document Preparation System},
  publisher = {Addison-Wesley},
  year = {1994}
}
"#,
        )
        .unwrap();
        let src = r#"\documentclass{article}
\begin{document}
See \cite{knuth}. \bibliography{refs}
\end{document}"#;
        let out = resolve_bibliographies(src, &dir);
        assert!(out.contains("\\bibitem{knuth}"), "{out}");
        assert!(!out.contains("\\bibitem{lamport}"), "{out}");
        assert!(out.contains("The {TeX}book"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
