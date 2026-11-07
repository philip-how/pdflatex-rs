//! Trace-suite runner: every `tests/trace/*.tex` with a sibling `.log` is
//! executed by the freshly built `lrs-vm` in a temporary directory.  The
//! resulting transcript is normalized with exactly the same rules used by
//! `scripts/vm-normalize.py` and compared byte-for-byte with the committed
//! log.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn replace_paths(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '/'
            && (i == 0 || chars[i - 1] == ' ' || chars[i - 1] == '(' || chars[i - 1] == '\t')
        {
            let mut j = i;
            while j < chars.len() && !matches!(chars[j], ' ' | '(' | ')' | '\t') {
                j += 1;
            }
            let seg: String = chars[i..j].iter().collect();
            if seg.chars().count() > 1 {
                let base = seg.rsplit('/').next().unwrap_or(&seg);
                out.push_str(base);
                i = j;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

fn is_date_banner(line: &str) -> bool {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() != 4 {
        return false;
    }
    let day_ok = parts[0].parse::<u32>().is_ok() && parts[0].len() <= 2;
    let month_ok = parts[1].len() == 3
        && parts[1].chars().all(|c| c.is_ascii_uppercase());
    let year_ok = parts[2].len() == 4 && parts[2].parse::<u32>().is_ok();
    let time = parts[3];
    let time_ok = time.len() == 5
        && time.as_bytes()[2] == b':'
        && time[..2].parse::<u32>().is_ok()
        && time[3..].parse::<u32>().is_ok();
    day_ok && month_ok && year_ok && time_ok
}

fn is_stats_start(line: &str) -> bool {
    if line.starts_with("Here is how much of TeX's memory you used:") {
        return true;
    }
    if let Some(rest) = line.strip_prefix(' ') {
        if let Some(first) = rest.split_whitespace().next() {
            if first.parse::<u64>().is_ok() && rest.contains(" strings out of") {
                return true;
            }
        }
    }
    false
}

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

fn copy_tex_files(src: &Path, dst: &Path) {
    for entry in fs::read_dir(src).expect("read trace dir") {
        let entry = entry.expect("trace entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("tex") {
            let name = path.file_name().unwrap();
            fs::copy(&path, dst.join(name)).expect("copy tex file");
        }
    }
}

#[test]
fn trace_logs() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let trace_dir = manifest.join("tests").join("trace");
    let bin = env!("CARGO_BIN_EXE_lrs-vm");

    let mut names: Vec<String> = Vec::new();
    for entry in fs::read_dir(&trace_dir).expect("read trace dir") {
        let path = entry.expect("trace entry").path();
        if path.extension().and_then(|s| s.to_str()) != Some("tex") {
            continue;
        }
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        if !trace_dir.join(format!("{stem}.log")).is_file() {
            continue;
        }
        names.push(stem);
    }
    names.sort();
    assert!(!names.is_empty(), "no trace tests found");

    let mut failures = String::new();
    for stem in &names {
        let temp = std::env::temp_dir().join(format!(
            "lrs-vm-trace-{}-{}",
            std::process::id(),
            stem
        ));
        let _ = fs::remove_dir_all(&temp);
        fs::create_dir_all(&temp).expect("create temp dir");
        copy_tex_files(&trace_dir, &temp);

        let output = Command::new(bin)
            .current_dir(&temp)
            .env("LRS_MAX_PRINT_LINE", "10000")
            .args([
                "-ini",
                "-etex",
                "-interaction=nonstopmode",
                &format!("{stem}.tex"),
            ])
            .output()
            .expect("run lrs-vm");

        let log_path = temp.join(format!("{stem}.log"));
        let actual_raw = match fs::read(&log_path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
            Err(e) => {
                failures.push_str(&format!(
                    "\n=== {stem}: no log generated ({e}) ===\nstdout:\n{}\nstderr:\n{}\n",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr)
                ));
                let _ = fs::remove_dir_all(&temp);
                continue;
            }
        };
        let actual = normalize(&actual_raw);
        let expected =
            fs::read_to_string(trace_dir.join(format!("{stem}.log"))).expect("read expected log");

        if actual != expected {
            failures.push_str(&format!("\n=== {stem} ===\n"));
            let a: Vec<&str> = expected.split('\n').collect();
            let b: Vec<&str> = actual.split('\n').collect();
            let mut shown = 0;
            for i in 0..a.len().max(b.len()) {
                let ea = a.get(i).copied().unwrap_or("<missing>");
                let ab = b.get(i).copied().unwrap_or("<missing>");
                if ea != ab {
                    failures.push_str(&format!(
                        "line {}:\n  expected: {ea:?}\n  actual:   {ab:?}\n",
                        i + 1
                    ));
                    shown += 1;
                    if shown >= 12 {
                        failures.push_str("  ...\n");
                        break;
                    }
                }
            }
        }
        let _ = fs::remove_dir_all(&temp);
    }
    assert!(
        failures.is_empty(),
        "trace log mismatches:{failures}"
    );
}

/// The trace corpus uses nonstopmode, but batchmode has different selector
/// bookkeeping; check one of the error cases against a pdfTeX batch log.
#[test]
fn trace_batchmode() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let trace_dir = manifest.join("tests").join("trace");
    let bin = env!("CARGO_BIN_EXE_lrs-vm");
    let stem = "12-errors";
    let temp = std::env::temp_dir().join(format!("lrs-vm-batch-{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp);
    fs::create_dir_all(&temp).expect("create temp dir");
    copy_tex_files(&trace_dir, &temp);
    let output = Command::new(bin)
        .current_dir(&temp)
        .env("LRS_MAX_PRINT_LINE", "10000")
        .args([
            "-ini",
            "-etex",
            "-interaction=batchmode",
            &format!("{stem}.tex"),
        ])
        .output()
        .expect("run lrs-vm");
    let raw = fs::read_to_string(temp.join(format!("{stem}.log"))).unwrap_or_default();
    let actual = normalize(&raw);
    let expected = fs::read_to_string(trace_dir.join(format!("{stem}.batch.log")))
        .expect("read batch expected log");
    let _ = fs::remove_dir_all(&temp);
    assert!(
        actual == expected,
        "batchmode log mismatch (stdout {:?})\nexpected:\n{expected}\nactual:\n{actual}",
        String::from_utf8_lossy(&output.stdout)
    );
}
