//! Trace-suite runner.
//!
//! Every `tests/trace/*.tex` with a sibling `.log` is executed by the freshly
//! built `pdflatex-rs` in a temporary directory.  The transcript is normalized with
//! exactly the rules of `scripts/vm-normalize.py` and compared byte-for-byte
//! with the committed pdfTeX log.
//!
//! Only the tests listed in `tests/trace/PASSING` (one name per line) gate the
//! suite.  A test that is not listed but passes is reported so that the list
//! can be extended.  Tests whose first line is `%!format=latex` are skipped
//! until the LaTeX format exists.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// `\w` before a slash means the slash is not at a token boundary.
fn word_before(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '.' || c == '~' || c == '/' || c == '-'
}

/// Characters that stop a path component in the normalizer
/// (`[^\s/()\[\]{}<>]`).
fn path_component_char(c: char) -> bool {
    !(c.is_whitespace() || matches!(c, '/' | '(' | ')' | '[' | ']' | '{' | '}' | '<' | '>'))
}

/// Rule 3: `(?<![\w.~/-])/(?:[^\s/()\[\]{}<>]+/)+([^\s/()\[\]{}<>]+)` -> `\1`.
fn replace_paths(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '/' && (i == 0 || !word_before(chars[i - 1])) {
            // Try to match one or more complete components followed by a
            // final file component.
            let mut j = i + 1;
            let mut components = 0usize;
            let mut last: Option<(usize, usize)> = None;
            loop {
                let start = j;
                while j < chars.len() && path_component_char(chars[j]) {
                    j += 1;
                }
                if j == start {
                    break;
                }
                if j < chars.len() && chars[j] == '/' {
                    components += 1;
                    j += 1;
                    continue;
                }
                last = Some((start, j));
                break;
            }
            if components >= 1 {
                if let Some((start, end)) = last {
                    out.extend(&chars[start..end]);
                    i = end;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn digits(s: &str, max: usize) -> Option<usize> {
    if s.is_empty() || s.len() > max || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(s.len())
}

fn month_name(s: &str) -> bool {
    s.len() == 3 && s.bytes().all(|b| b.is_ascii_uppercase())
}

fn clock(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 5 && b.len() != 8 {
        return false;
    }
    digits(&s[..2], 2).is_some()
        && b[2] == b':'
        && digits(&s[3..5], 2).is_some()
        && (b.len() == 5 || (b[5] == b':' && digits(&s[6..], 2).is_some()))
}

/// Rule 2: a line containing nothing but a date and/or time.
fn is_date_banner(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() {
        return false;
    }
    // 1 2:34[:56]
    if let Some(colon) = t.find(':') {
        if clock(t) && t[..colon].chars().all(|c| c.is_ascii_digit()) {
            return true;
        }
    }
    // 1 Jan 2026 [2:34[:56]]
    let parts: Vec<&str> = t.split_whitespace().collect();
    if (parts.len() == 3 || parts.len() == 4)
        && digits(parts[0], 2).is_some()
        && month_name(parts[1])
        && parts[2].len() == 4
        && digits(parts[2], 4).is_some()
        && (parts.len() == 3 || clock(parts[3]))
    {
        return true;
    }
    // 2026-01-01 [T2:34[:56]]
    if t.len() >= 10 {
        let b = t.as_bytes();
        if digits(&t[..4], 4).is_some()
            && b[4] == b'-'
            && digits(&t[5..7], 2).is_some()
            && b[7] == b'-'
            && digits(&t[8..10], 2).is_some()
        {
            let rest = &t[10..];
            if rest.is_empty()
                || (rest.len() > 1
                    && (rest.starts_with(' ') || rest.starts_with('T'))
                    && clock(rest[1..].trim()))
            {
                return true;
            }
        }
    }
    // 1/2/2026 [2:34[:56]]
    let slashes: Vec<&str> = t.split('/').collect();
    if slashes.len() == 3 && !t.contains(char::is_whitespace) {
        if digits(slashes[0], 2).is_some()
            && digits(slashes[1], 2).is_some()
            && slashes[2].len() >= 4
        {
            let rest = &slashes[2];
            if digits(&rest[..4], 4).is_some()
                && (rest.len() == 4 || (rest.len() > 4 && clock(rest[4..].trim())))
            {
                return true;
            }
        }
    }
    // 1/2/2026 2:34[:56]
    if let Some(space) = t.find(' ') {
        let (date, time) = t.split_at(space);
        let date_parts: Vec<&str> = date.split('/').collect();
        if date_parts.len() == 3
            && digits(date_parts[0], 2).is_some()
            && digits(date_parts[1], 2).is_some()
            && digits(date_parts[2], 4).map(|n| n == date_parts[2].len()) == Some(true)
            && clock(time.trim())
        {
            return true;
        }
    }
    false
}

fn is_stats_start(line: &str) -> bool {
    let t = line.trim_start();
    if t.starts_with("Here is how much of TeX's memory you used:") {
        return true;
    }
    if let Some(rest) = line.strip_prefix(' ') {
        if let Some(first) = rest.split_whitespace().next() {
            if first.parse::<u64>().is_ok() && line.contains("strings out of") {
                return true;
            }
        }
    }
    false
}

/// The four normalization rules of `scripts/vm-normalize.py`.
fn normalize(text: &str) -> String {
    let mut lines: Vec<&str> = text.split('\n').collect();
    if !lines.is_empty() {
        lines.remove(0);
    }
    let mut out: Vec<String> = Vec::new();
    for line in lines {
        if is_date_banner(line) {
            continue;
        }
        if is_stats_start(line) {
            break;
        }
        out.push(replace_paths(line));
    }
    out.join("\n")
}

fn copy_trace_inputs(src: &Path, dst: &Path) {
    for entry in fs::read_dir(src).expect("read trace dir") {
        let entry = entry.expect("trace entry");
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name == "aux" {
                copy_dir(&path, &dst.join(name));
            }
        } else if path.extension().and_then(|s| s.to_str()) == Some("tex") {
            fs::copy(&path, dst.join(name)).expect("copy tex file");
        }
    }
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create dir");
    for entry in fs::read_dir(src).expect("read dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &target);
        } else {
            fs::copy(&path, &target).expect("copy file");
        }
    }
}

/// `%!max-print-line=N` lets one trace exercise the default 79-column
/// wrapping instead of the suite's usual wide lines.
fn max_print_line(tex: &Path) -> String {
    if let Ok(s) = fs::read_to_string(tex) {
        if let Some(line) = s.lines().next() {
            if let Some(v) = line.strip_prefix("%!max-print-line=") {
                if v.parse::<usize>().is_ok() {
                    return v.to_string();
                }
            }
        }
    }
    "10000".to_string()
}

fn skip_latex_format(tex: &Path) -> bool {
    match fs::read_to_string(tex) {
        Ok(s) => s.lines().next().map(str::trim_end) == Some("%!format=latex"),
        Err(_) => false,
    }
}

fn read_passing(trace_dir: &Path) -> BTreeSet<String> {
    let path = trace_dir.join("PASSING");
    let mut set = BTreeSet::new();
    if let Ok(text) = fs::read_to_string(&path) {
        for line in text.lines() {
            let name = line.trim();
            if !name.is_empty() && !name.starts_with('#') {
                set.insert(name.to_string());
            }
        }
    }
    set
}

#[test]
fn trace_logs() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let trace_dir = manifest.join("tests").join("trace");
    let bin = env!("CARGO_BIN_EXE_pdflatex-rs");
    let passing = read_passing(&trace_dir);

    let mut names: Vec<String> = Vec::new();
    for entry in fs::read_dir(&trace_dir).expect("read trace dir") {
        let path = entry.expect("trace entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("tex") {
            continue;
        }
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        if stem == "prelude" {
            continue;
        }
        if skip_latex_format(&path) {
            continue;
        }
        if !trace_dir.join(format!("{stem}.log")).is_file() {
            continue;
        }
        names.push(stem);
    }
    names.sort();

    let mut gated_failures = Vec::new();
    let mut unexpected_pass = Vec::new();
    let mut passed = 0usize;

    for stem in &names {
        let temp =
            std::env::temp_dir().join(format!("pdflatex-rs-trace-{}-{}", std::process::id(), stem));
        let _ = fs::remove_dir_all(&temp);
        fs::create_dir_all(&temp).expect("create temp dir");
        copy_trace_inputs(&trace_dir, &temp);

        let output = Command::new(bin)
            .current_dir(&temp)
            .env(
                "PDFLATEX_RS_MAX_PRINT_LINE",
                max_print_line(&trace_dir.join(format!("{stem}.tex"))),
            )
            .args([
                "-ini",
                "-etex",
                "-interaction=nonstopmode",
                &format!("{stem}.tex"),
            ])
            .output()
            .expect("run pdflatex-rs");

        let log_path = temp.join(format!("{stem}.log"));
        let mut detail = String::new();
        let mut ok = match fs::read(&log_path) {
            Ok(bytes) => {
                let actual = normalize(&String::from_utf8_lossy(&bytes));
                let expected = fs::read_to_string(trace_dir.join(format!("{stem}.log")))
                    .expect("read expected log");
                if actual == expected {
                    true
                } else {
                    let a: Vec<&str> = expected.split('\n').collect();
                    let b: Vec<&str> = actual.split('\n').collect();
                    let mut shown = 0;
                    for i in 0..a.len().max(b.len()) {
                        let ea = a.get(i).copied().unwrap_or("<missing>");
                        let ab = b.get(i).copied().unwrap_or("<missing>");
                        if ea != ab {
                            detail.push_str(&format!(
                                "  line {}:\n    expected: {ea:?}\n    actual:   {ab:?}\n",
                                i + 1
                            ));
                            shown += 1;
                            if shown >= 12 {
                                detail.push_str("  ...\n");
                                break;
                            }
                        }
                    }
                    false
                }
            }
            Err(e) => {
                detail.push_str(&format!(
                    "  no log generated ({e})\n  stdout:\n{}\n  stderr:\n{}\n",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                ));
                false
            }
        };
        // `NAME.out` is a generated data file (e.g. `\showstream` output)
        // that the log alone cannot verify.  Compare it byte-for-byte with
        // the committed pdfTeX oracle.
        let sidecar = trace_dir.join(format!("{stem}.out"));
        if ok && sidecar.is_file() {
            let expected = fs::read(&sidecar).expect("read expected output file");
            match fs::read(temp.join(format!("{stem}.out"))) {
                Ok(actual) if actual == expected => {}
                Ok(actual) => {
                    let first = actual
                        .iter()
                        .zip(expected.iter())
                        .position(|(a, b)| a != b)
                        .unwrap_or(actual.len().min(expected.len()));
                    detail.push_str(&format!(
                        "  output file {stem}.out differs at byte {first} \
                         (expected {} bytes, actual {} bytes)\n",
                        expected.len(),
                        actual.len()
                    ));
                    ok = false;
                }
                Err(e) => {
                    detail.push_str(&format!("  no output file {stem}.out ({e})\n"));
                    ok = false;
                }
            }
        }
        let _ = fs::remove_dir_all(&temp);

        if ok {
            passed += 1;
            if passing.contains(stem) {
                println!("PASS {stem}");
            } else {
                println!("PASS {stem} (add to PASSING)");
                unexpected_pass.push(stem.clone());
            }
        } else {
            println!("FAIL {stem}");
            if passing.contains(stem) {
                gated_failures.push(format!("{stem}:\n{detail}"));
            }
        }
    }

    println!("{passed}/{} trace tests passing", names.len());
    if !unexpected_pass.is_empty() {
        println!("add to PASSING: {}", unexpected_pass.join(", "));
    }
    assert!(
        gated_failures.is_empty(),
        "{} gated trace test(s) failed:\n{}",
        gated_failures.len(),
        gated_failures.join("\n")
    );
}

/// §1299-1329: a format is a snapshot of the whole interpreter state.  Build
/// one from the shared prelude plus definitions, registers, fonts and
/// catcodes, then run every gated trace twice (INITEX vs. loaded format) and
/// demand identical normalized logs.
#[test]
fn format_reload_equivalence() {
    use std::time::Instant;

    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let trace_dir = manifest.join("tests").join("trace");
    let bin = env!("CARGO_BIN_EXE_pdflatex-rs");
    let passing = read_passing(&trace_dir);
    let root = std::env::temp_dir().join(format!("pdflatex-rs-format-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create format dir");
    fs::copy(trace_dir.join("prelude.tex"), root.join("prelude.tex")).expect("copy prelude");
    fs::write(
        root.join("prelude-fmt.tex"),
        "\\input prelude\n\
         \\font\\fmtfont=cmr10\n\
         \\def\\fmtmacro{FORMAT-STATE}\n\
         \\count30001=7 \\dimen30001=3pt \\skip30001=1pt plus 2pt \\toks30001={T}\n\
         \\patterns{qz1x}\n\
         \\hyphenation{fmt-ex}\n\
         \\dump\n",
    )
    .expect("write format build file");

    let started = Instant::now();
    let build = Command::new(bin)
        .current_dir(&root)
        .args([
            "-ini",
            "-etex",
            "-interaction=nonstopmode",
            "prelude-fmt.tex",
        ])
        .output()
        .expect("run format build");
    let build_time = started.elapsed();
    assert!(
        build.status.success(),
        "format build failed:\n{}",
        String::from_utf8_lossy(&build.stdout)
    );
    let format = root.join("prelude-fmt.lfmt");
    let size = fs::metadata(&format).expect("format file").len();

    let plain_dir = root.join("plain");
    let loaded_dir = root.join("loaded");
    fs::create_dir_all(&plain_dir).expect("plain dir");
    fs::create_dir_all(&loaded_dir).expect("loaded dir");
    for dir in [&plain_dir, &loaded_dir] {
        fs::copy(trace_dir.join("prelude.tex"), dir.join("prelude.tex")).expect("prelude");
        fs::copy(&format, dir.join("prelude-fmt.lfmt")).expect("format copy");
    }

    let mut names: Vec<String> = passing.iter().cloned().collect();
    names.sort();
    let mut failures = Vec::new();
    let mut load_time = std::time::Duration::ZERO;
    for stem in &names {
        let tex = trace_dir.join(format!("{stem}.tex"));
        if !tex.is_file() || !trace_dir.join(format!("{stem}.log")).is_file() {
            continue;
        }
        // §960: only explicitly labelled INITEX-only traces are excluded.
        // Ordinary parameter checks remain separate and run after reload.
        if fs::read_to_string(&tex)
            .map(|s| s.lines().next() == Some("%!initex-only"))
            .unwrap_or(false)
        {
            continue;
        }
        copy_trace_inputs(&trace_dir, &plain_dir);
        copy_trace_inputs(&trace_dir, &loaded_dir);

        let run = |dir: &Path, ini: bool| {
            let mut cmd = Command::new(bin);
            cmd.current_dir(dir).env(
                "PDFLATEX_RS_MAX_PRINT_LINE",
                max_print_line(&trace_dir.join(format!("{stem}.tex"))),
            );
            if ini {
                cmd.arg("-ini");
            } else {
                cmd.arg("-fmt=prelude-fmt");
            }
            cmd.args(["-etex", "-interaction=nonstopmode", &format!("{stem}.tex")])
                .output()
                .expect("run pdflatex-rs")
        };
        let _ = run(&plain_dir, true);
        let load_started = Instant::now();
        let _ = run(&loaded_dir, false);
        let elapsed = load_started.elapsed();
        if stem == &names[0] {
            load_time = elapsed;
        }

        let read = |dir: &Path| {
            fs::read_to_string(dir.join(format!("{stem}.log")))
                .map(|s| normalize(&s))
                .unwrap_or_default()
        };
        let plain = read(&plain_dir);
        let loaded = read(&loaded_dir);
        if plain != loaded {
            let a: Vec<&str> = plain.split('\n').collect();
            let b: Vec<&str> = loaded.split('\n').collect();
            let mut detail = String::new();
            for i in 0..a.len().max(b.len()) {
                let ea = a.get(i).copied().unwrap_or("<missing>");
                let eb = b.get(i).copied().unwrap_or("<missing>");
                if ea != eb {
                    detail.push_str(&format!(
                        "  line {}:\n    plain:  {ea:?}\n    loaded: {eb:?}\n",
                        i + 1
                    ));
                }
            }
            failures.push(format!("{stem}:\n{detail}"));
        }
    }
    let _ = fs::remove_dir_all(&root);
    println!(
        "format dump: {:.1} ms, {} bytes; format load: {:.1} ms",
        build_time.as_secs_f64() * 1000.0,
        size,
        load_time.as_secs_f64() * 1000.0
    );
    assert!(
        failures.is_empty(),
        "{} format reload test(s) differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
