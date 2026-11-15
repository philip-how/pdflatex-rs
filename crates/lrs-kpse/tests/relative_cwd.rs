//! Cwd-bound resolver: relative `TEXMFDBS`/`!!` elements must match the
//! database root that was resolved under the bound session cwd.

use std::path::PathBuf;

use lrs_kpse::{Format, Kpse, SearchOrigin};

#[test]
fn relative_database_root_is_matched_under_bound_cwd() {
    let base =
        std::env::temp_dir().join(format!("lrs-kpse-relative-db-{}-{}", std::process::id(), 7));
    let _ = std::fs::remove_dir_all(&base);
    let texmf = base.join("texmf");
    std::fs::create_dir_all(&texmf).expect("texmf");
    std::fs::write(texmf.join("ls-R"), "./:\nfoo.tex\n").expect("ls-R");
    std::fs::write(texmf.join("foo.tex"), "relative-db\n").expect("foo");

    let env = vec![
        ("TEXMFCNF".to_string(), base.to_string_lossy().into_owned()),
        ("TEXMFDBS".to_string(), "!!./texmf".to_string()),
        ("TEXINPUTS".to_string(), "!!./texmf//".to_string()),
    ];
    let kpse = Kpse::with_env_at("pdftex", &base, env, &base).expect("resolver");
    let found = kpse.find_with_origin("foo.tex", Format::Tex);
    assert_eq!(
        found,
        Some((
            PathBuf::from(&texmf).join("foo.tex"),
            SearchOrigin::Database
        ))
    );
    let _ = std::fs::remove_dir_all(&base);
}
