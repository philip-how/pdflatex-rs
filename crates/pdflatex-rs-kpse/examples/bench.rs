//! Time warm lookups after construction.  Compare with one `kpsewhich`
//! process in the hand-off notes (the shell timing is not part of this
//! example because the resolver itself must never spawn one).

use std::time::Instant;

use pdflatex_rs_kpse::{Format, Kpse};

fn main() {
    let selfdir = pdflatex_rs_kpse::default_selfdir().expect("TinyTeX binary directory");
    let start = Instant::now();
    let kpse = Kpse::new("pdftex", selfdir).expect("resolver");
    let construction = start.elapsed();

    let queries = [
        ("latex.ltx", Format::Tex),
        ("article.cls", Format::Tex),
        ("language.dat", Format::Tex),
        ("nonexistent-package.sty", Format::Tex),
        ("cmr10", Format::Tfm),
        ("ec-lmr10.tfm", Format::Tfm),
        ("lmb10.pfb", Format::Type1),
        ("ec.enc", Format::Enc),
        ("pdftex.map", Format::Map),
        ("latex", Format::Fmt),
    ];

    // Warm the caches, as a format build does.
    for _ in 0..10 {
        for (name, format) in queries {
            let _ = kpse.find(name, format);
        }
    }

    let count = 1000usize;
    let start = Instant::now();
    let mut found = 0usize;
    for i in 0..count {
        let (name, format) = queries[i % queries.len()];
        if kpse.find(name, format).is_some() {
            found += 1;
        }
    }
    let elapsed = start.elapsed();
    println!("construction: {construction:?}");
    println!(
        "{count} lookups: {elapsed:?} ({:.3} us/lookup), {found} found",
        elapsed.as_secs_f64() * 1e6 / count as f64
    );
}
