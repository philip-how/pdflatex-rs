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

#[cfg(unix)]
#[test]
fn recursive_disk_lookup_matches_kpsewhich() {
    use std::fs;
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::os::unix::fs::symlink;
    use std::process::Command;

    let Some(selfdir) = home().map(|home| home.join(".TinyTeX/bin/x86_64-linux")) else {
        return;
    };
    let oracle = selfdir.join("kpsewhich");
    if !oracle.is_file() {
        return;
    }

    let root = std::env::temp_dir().join(format!("kpse-disk-oracle-{}", std::process::id()));
    for child in ["a", "b"] {
        fs::create_dir_all(root.join(child).join("deep")).unwrap();
    }
    let dirs: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    let first = &dirs[0];
    let second = &dirs[1];
    for path in [
        first.join("deep/shared.tex"),
        second.join("shared.tex"),
        first.join("TIED.tex"),
        second.join("tied.tex"),
        second.join("Folded.tex"),
        first.join("plain"),
        second.join("plain.tex"),
        first.join("deep/suffix.tex"),
        root.join("deep/suffix.tex"),
        second
            .join(std::ffi::OsString::from_vec(b"invalid-\xff".to_vec()))
            .join("byte-path.tex"),
    ] {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }
    symlink(first.join("deep/shared.tex"), root.join("alias.tex")).unwrap();

    let mut inputs = format!("{}//", root.display());
    for names in [
        &[
            "shared.tex",
            "tied.tex",
            "folded.tex",
            "plain",
            "alias.tex",
            "byte-path.tex",
            "missing.tex",
        ][..],
        &["suffix.tex"][..],
    ] {
        let environment = [
            ("TEXINPUTS".to_string(), inputs.clone()),
            ("texmf_casefold_search".to_string(), "true".to_string()),
        ];
        let live = Kpse::with_env_at("pdftex", &selfdir, environment.clone(), &root).unwrap();
        let snapshot = live.fresh_readonly_validation_view();
        for name in names {
            let output = Command::new(&oracle)
                .args(["-progname=pdftex", "-format=tex", name])
                .envs(environment.clone())
                .current_dir(&root)
                .output()
                .unwrap();
            let expected = output.stdout.strip_suffix(b"\n").unwrap_or(&output.stdout);
            for resolver in [&live, &snapshot] {
                let actual = resolver.find(name, Format::Tex);
                assert_eq!(
                    actual
                        .as_deref()
                        .map(|path| path.as_os_str().as_bytes())
                        .unwrap_or(b""),
                    expected,
                    "TEXINPUTS={inputs}, name={name}",
                );
            }
        }
        inputs.push_str("deep");
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn recursive_live_lookup_observes_new_files_in_cached_directories() {
    use std::fs;

    let root = std::env::temp_dir().join(format!("kpse-live-disk-{}", std::process::id()));
    let child = root.join("sub");
    fs::create_dir_all(&child).unwrap();
    fs::write(child.join("shadowed.tex"), "").unwrap();
    let resolver = Kpse::with_env_at(
        "pdftex",
        &root,
        [("TEXINPUTS".to_string(), format!("{}//", root.display()))],
        &child,
    )
    .unwrap();
    assert!(resolver.find("created.tex", Format::Tex).is_none());
    assert_eq!(
        resolver.find("shadowed.tex", Format::Tex),
        Some(child.join("shadowed.tex"))
    );
    fs::write(root.join("created.tex"), "").unwrap();
    fs::write(root.join("shadowed.tex"), "").unwrap();
    assert_eq!(
        resolver.find("created.tex", Format::Tex),
        Some(root.join("created.tex"))
    );
    assert_eq!(
        resolver.find("shadowed.tex", Format::Tex),
        Some(root.join("shadowed.tex"))
    );
    fs::remove_dir_all(root).unwrap();
}
