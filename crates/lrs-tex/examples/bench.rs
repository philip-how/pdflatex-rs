use lrs_tex::expander::Expander;
use lrs_tex::token::tokens_to_string;
use lrs_tex::{ParseOptions, lex, parse};
use std::time::Instant;
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let src = std::fs::read_to_string(path).unwrap();
    for _ in 0..3 {
        let t = Instant::now();
        let (tokens, _) = lex(&src);
        let lex_ms = t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        let mut ex = Expander::new(tokens.clone());
        let mut n = 0;
        while let Some(tk) = ex.next() {
            n += tokens_to_string(&[tk]).len();
        }
        let exp_ms = t.elapsed().as_secs_f64() * 1000.0;
        let t = Instant::now();
        let (doc, diags) = parse(&src, ParseOptions::default());
        let parse_ms = t.elapsed().as_secs_f64() * 1000.0;
        println!(
            "lex {lex_ms:.2} ms ({} tokens), expand {exp_ms:.2} ms ({n} bytes), parse {parse_ms:.2} ms ({} blocks, {} diags)",
            tokens.len(),
            doc.blocks.len(),
            diags.len()
        );
    }
}
