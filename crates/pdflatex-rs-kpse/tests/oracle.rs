//! Differential test against `scripts/kpse-oracle.sh`: every answer in
//! `oracle.tsv` must match kpsewhich's, byte for byte.

use std::path::PathBuf;

use pdflatex_rs_kpse::{Format, Kpse};

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[test]
fn oracle_matches_kpsewhich() {
    let Some(home) = home() else {
        eprintln!("oracle: HOME is not set; skipping");
        return;
    };
    let selfdir = home.join(".TinyTeX/bin/x86_64-linux");
    if !selfdir.is_dir() {
        eprintln!("oracle: {} not found; skipping", selfdir.display());
        return;
    }
    // Match the environment used by scripts/kpse-oracle.sh.
    let kpse = Kpse::with_env(
        "pdftex",
        &selfdir,
        [("HOME".to_string(), home.to_string_lossy().into_owned())],
    )
    .expect("resolver construction");

    let mut total = 0usize;
    let mut mismatches = Vec::new();
    for line in include_str!("oracle.tsv").lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let mut fields = line.splitn(4, '\t');
        let kind = fields.next().unwrap_or("");
        let format = fields.next().unwrap_or("");
        let name = fields.next().unwrap_or("");
        let expected = fields.next().unwrap_or("");
        let actual = match kind {
            "format" => {
                let format: Format = format.parse().expect("known format in oracle.tsv");
                kpse.find(name, format)
                    .map(|path| path.to_string_lossy().into_owned())
                    .unwrap_or_default()
            }
            "var" => kpse.var_value(name).unwrap_or_default(),
            other => panic!("unknown oracle row kind {other:?}"),
        };
        total += 1;
        if actual != expected {
            mismatches.push(format!(
                "{kind}\t{format}\t{name}\n  expected {expected:?}\n  got      {actual:?}"
            ));
        }
    }

    assert!(total >= 600, "oracle unexpectedly small: {total} rows");
    if !mismatches.is_empty() {
        panic!(
            "{} of {total} oracle answers differ:\n{}",
            mismatches.len(),
            mismatches.join("\n")
        );
    }
    println!("oracle: {total}/{total} answers match");
}
