//! Textual expansion of `\input` and `\include`.
//!
//! This runs before tokenization, mirroring the way LaTeX resolves file
//! inclusion at the point where the command appears.  Macro-generated
//! `\input` still has to be handled by the expander, but the overwhelmingly
//! common document-level form is covered here.

use crate::diag::Diagnostics;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn expand_inputs(source: &str, base: &Path) -> (String, Diagnostics) {
    expand_inputs_with_job(source, base, None)
}

/// Like [`expand_inputs`], and additionally resolves the job-named `.bbl`
/// when a `\bibliography` entry has no matching `<bibfile>.bbl`.
pub fn expand_inputs_with_job(
    source: &str,
    base: &Path,
    job: Option<&str>,
) -> (String, Diagnostics) {
    if !source.contains("\\input")
        && !source.contains("\\include")
        && !source.contains("\\bibliography")
    {
        return (source.to_string(), Diagnostics::new());
    }
    let mut out = String::with_capacity(source.len());
    let mut diags = Diagnostics::new();
    let mut stack = HashSet::new();
    expand(source, base, 0, job, &mut stack, &mut out, &mut diags);
    (out, diags)
}

fn expand(
    source: &str,
    base: &Path,
    depth: usize,
    job: Option<&str>,
    stack: &mut HashSet<PathBuf>,
    out: &mut String,
    diags: &mut Diagnostics,
) {
    if depth > 32 {
        diags.warning(1, 1, "\\input nesting is too deep");
        return;
    }
    let mut i = 0;
    let bytes = source.as_bytes();
    let mut line = 1u32;
    while i < source.len() {
        if bytes[i] == b'%' {
            while i < source.len() && bytes[i] != b'\n' {
                out.push(bytes[i] as char);
                i += 1;
            }
            continue;
        }
        if source[i..].starts_with("\\begin{verbatim}") {
            if let Some(end) = source[i..].find("\\end{verbatim}") {
                let stop = i + end + "\\end{verbatim}".len();
                out.push_str(&source[i..stop]);
                line += source[i..stop].matches('\n').count() as u32;
                i = stop;
                continue;
            }
        }
        if source[i..].starts_with("\\begin{lstlisting}") {
            if let Some(end) = source[i..].find("\\end{lstlisting}") {
                let stop = i + end + "\\end{lstlisting}".len();
                out.push_str(&source[i..stop]);
                line += source[i..stop].matches('\n').count() as u32;
                i = stop;
                continue;
            }
        }
        if source[i..].starts_with("\\verb") {
            let mut j = i + 5;
            if j < source.len() && bytes[j] == b'*' {
                j += 1;
            }
            if j < source.len() {
                let delim = bytes[j];
                if delim != b'\n' && delim != b' ' {
                    if let Some(end) = source[j + 1..].find(delim as char) {
                        let stop = j + 1 + end + 1;
                        out.push_str(&source[i..stop]);
                        line += source[i..stop].matches('\n').count() as u32;
                        i = stop;
                        continue;
                    }
                }
            }
        }
        if bytes[i] == b'\\' {
            let (name, after) = control_word(source, i);
            if name == "bibliography" {
                if let Some((files, next)) = read_filename(source, after) {
                    let mut missing_bib = Vec::new();
                    let mut used_job_bbl = false;
                    for file in files.split(',') {
                        let file = file.trim();
                        let stem = file.strip_suffix(".bib").unwrap_or(file);
                        let path = base.join(format!("{stem}.bbl"));
                        if path.is_file() {
                            if let Ok(text) = std::fs::read_to_string(&path) {
                                let text = clean_bbl(&text);
                                out.push('\n');
                                expand(
                                    &text,
                                    path.parent().unwrap_or(base),
                                    depth + 1,
                                    job,
                                    stack,
                                    out,
                                    diags,
                                );
                                out.push('\n');
                                continue;
                            }
                        }
                        if !used_job_bbl {
                            if let Some(job) = job {
                                let path = base.join(format!("{job}.bbl"));
                                if let Ok(text) = std::fs::read_to_string(&path) {
                                    used_job_bbl = true;
                                    let text = clean_bbl(&text);
                                    out.push('\n');
                                    expand(
                                        &text,
                                        path.parent().unwrap_or(base),
                                        depth + 1,
                                        Some(job),
                                        stack,
                                        out,
                                        diags,
                                    );
                                    out.push('\n');
                                    continue;
                                }
                            }
                        }
                        let bib = base.join(format!("{stem}.bib"));
                        if bib.is_file() {
                            missing_bib.push(file);
                        } else {
                            diags.warning(
                                line,
                                1,
                                format!("bibliography {file}.bbl/.bib not found; run BibTeX first"),
                            );
                        }
                    }
                    if !missing_bib.is_empty() {
                        out.push_str(&format!("\\bibliography{{{}}}", missing_bib.join(",")));
                    }
                    line += source[i..next].matches('\n').count() as u32;
                    i = next;
                    continue;
                }
            }
            if name == "input" || name == "include" {
                if let Some((file, next)) = read_filename(source, after) {
                    let path = resolve(base, &file);
                    if let Some(path) = path {
                        let canon = std::fs::canonicalize(&path).unwrap_or(path.clone());
                        if stack.contains(&canon) {
                            diags.warning(line, 1, format!("cyclic \\input of {}", path.display()));
                            i = next;
                            continue;
                        }
                        match std::fs::read_to_string(&path) {
                            Ok(text) => {
                                stack.insert(canon.clone());
                                if name == "include" {
                                    out.push_str("\n\\clearpage\n");
                                }
                                expand(
                                    &text,
                                    path.parent().unwrap_or(base),
                                    depth + 1,
                                    job,
                                    stack,
                                    out,
                                    diags,
                                );
                                stack.remove(&canon);
                                if name == "include" {
                                    out.push_str("\n\\clearpage\n");
                                }
                                line += source[i..next].matches('\n').count() as u32;
                                i = next;
                                continue;
                            }
                            Err(e) => {
                                diags.warning(
                                    line,
                                    1,
                                    format!("cannot read {}: {e}", path.display()),
                                );
                            }
                        }
                    } else {
                        diags.warning(line, 1, format!("included file {file} not found"));
                    }
                }
            }
            if name == "endinput" {
                break;
            }
        }
        out.push(source[i..].chars().next().unwrap());
        if bytes[i] == b'\n' {
            line += 1;
        }
        i += source[i..].chars().next().unwrap().len_utf8();
    }
}

fn control_word(source: &str, at: usize) -> (String, usize) {
    let mut i = at + 1;
    if i >= source.len() {
        return (String::new(), i);
    }
    let c = source[i..].chars().next().unwrap();
    if c.is_alphabetic() || c == '@' {
        let start = i;
        while i < source.len() {
            let c = source[i..].chars().next().unwrap();
            if c.is_alphabetic() || c == '@' {
                i += c.len_utf8();
            } else {
                break;
            }
        }
        (source[start..i].to_string(), i)
    } else {
        i += c.len_utf8();
        (c.to_string(), i)
    }
}

fn read_filename(source: &str, mut i: usize) -> Option<(String, usize)> {
    while i < source.len() && source.as_bytes()[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= source.len() {
        return None;
    }
    if source.as_bytes()[i] == b'{' {
        let mut depth = 1;
        let start = i + 1;
        i += 1;
        while i < source.len() {
            match source.as_bytes()[i] {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some((source[start..i].trim().to_string(), i + 1));
                    }
                }
                _ => {}
            }
            i += 1;
        }
        None
    } else {
        let start = i;
        while i < source.len() && !source.as_bytes()[i].is_ascii_whitespace() {
            i += 1;
        }
        Some((source[start..i].trim().to_string(), i))
    }
}

fn resolve(base: &Path, file: &str) -> Option<PathBuf> {
    let p = Path::new(file);
    let candidates = if p.is_absolute() {
        vec![p.to_path_buf()]
    } else if p.extension().is_some() {
        vec![base.join(p)]
    } else {
        vec![base.join(format!("{file}.tex")), base.join(p)]
    };
    candidates.into_iter().find(|p| p.is_file())
}

/// Extract directory arguments from `\graphicspath{{dir/}{other/}}`.
pub fn graphics_paths(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some(pos) = source.find("\\graphicspath") else {
        return out;
    };
    let mut i = pos + "\\graphicspath".len();
    while i < source.len() && source.as_bytes()[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= source.len() || source.as_bytes()[i] != b'{' {
        return out;
    }
    i += 1;
    while i < source.len() {
        while i < source.len() && source.as_bytes()[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= source.len() || source.as_bytes()[i] == b'}' {
            break;
        }
        if source.as_bytes()[i] == b'{' {
            let start = i + 1;
            let mut depth = 1;
            i += 1;
            while i < source.len() {
                match source.as_bytes()[i] {
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            out.push(source[start..i].trim().to_string());
                            i += 1;
                            break;
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    out
}

/// natbib `.bbl` files start with a TeX conditional that only defines
/// `\natexlab` when the package has not already done so.  The engine has no
/// `\ifx`/`\csname` expansion, and the definition is irrelevant for the
/// document-level bibliography, so drop this line before textual inclusion.
fn clean_bbl(text: &str) -> String {
    text.replace(
        "\\expandafter\\ifx\\csname natexlab\\endcsname\\relax\\def\\natexlab#1{#1}\\fi",
        "",
    )
}
