//! Tiny debugging front end for the resolver, similar to kpsewhich.
//!
//!     cargo run -p pdflatex-rs-kpse --example kpse -- --var-value=TEXINPUTS
//!     cargo run -p pdflatex-rs-kpse --example kpse -- --format=tex latex.ltx

use std::path::PathBuf;

fn main() {
    let mut action = String::from("--format=tex");
    let mut names = Vec::new();
    for arg in std::env::args().skip(1) {
        if arg.starts_with("--") {
            action = arg;
        } else {
            names.push(arg);
        }
    }
    if names.is_empty() {
        names.push("latex.ltx".to_string());
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let selfdir = PathBuf::from(home).join(".TinyTeX/bin/x86_64-linux");
    let kpse = pdflatex_rs_kpse::Kpse::new("pdftex", selfdir).expect("resolver");
    if let Some(fmt) = action.strip_prefix("--show-path=") {
        let format = fmt.parse().expect("format");
        for element in kpse.expand_path(format) {
            println!("{}", element.display());
        }
        return;
    }
    if let Some(var) = action.strip_prefix("--var-value=") {
        match kpse.var_value(var) {
            Some(v) => println!("{v}"),
            None => std::process::exit(1),
        }
        return;
    }
    let format = action
        .strip_prefix("--format=")
        .unwrap_or("tex")
        .parse()
        .expect("format");
    for name in names {
        match kpse.find(&name, format) {
            Some(p) => println!("{}", p.display()),
            None => println!(),
        }
    }
}
