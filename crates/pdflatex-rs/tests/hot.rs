//! Hot-primitive micro-benchmark (track B step 5).
//!
//! Run with:
//!   cargo test -p pdflatex-rs --release --test hot -- --ignored --nocapture
//!
//! Each case drives `main_control` over a pre-built token list, so the
//! measurement covers `get_next` + expansion + the primitive handler.

use std::time::Instant;

use pdflatex_rs::Vm;
use pdflatex_rs::cmd::BATCH_MODE;
use pdflatex_rs::cmd::{CALL, RELAX, STOP};
use pdflatex_rs::eqtb::{Meaning, Payload};
use pdflatex_rs::ids::{CsId, TokenList};
use pdflatex_rs::token::Token;

const N: usize = 1_000_000;

fn new_vm() -> Vm {
    let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
    vm.selector = pdflatex_rs::NO_PRINT;
    vm
}

fn finish(vm: &mut Vm, mut tokens: Vec<Token>) {
    let end = vm.id_lookup(b"end");
    tokens.push(Token::cs(end));
    vm.begin_token_list(TokenList::new(tokens), 0);
}

fn run_csname() {
    let mut vm = new_vm();
    let csname = vm.id_lookup(b"csname");
    let endcsname = vm.id_lookup(b"endcsname");
    let mut tokens = Vec::with_capacity(N * 5);
    for _ in 0..N {
        tokens.push(Token::cs(csname));
        tokens.push(Token::letter(b'f'));
        tokens.push(Token::letter(b'o'));
        tokens.push(Token::letter(b'o'));
        tokens.push(Token::cs(endcsname));
    }
    finish(&mut vm, tokens);
    let start = Instant::now();
    vm.main_control();
    let elapsed = start.elapsed();
    let ns = elapsed.as_nanos() as f64 / N as f64;
    println!(
        "csname: {} lookups in {:?} ({:.1} ns/lookup, {:.0} lookups/s)",
        N,
        elapsed,
        ns,
        1e9 / ns
    );
}

fn run_ifx() {
    let mut vm = new_vm();
    let ifx = vm.id_lookup(b"ifx");
    let fi = vm.id_lookup(b"fi");
    let a = vm.id_lookup(b"a");
    // Give \a a one-token macro body so `\ifx` compares token lists.
    vm.eq_define(
        a,
        Meaning::new(
            CALL,
            Payload::Macro(TokenList::new(vec![Token::other(b'A')])),
        ),
    );
    let mut tokens = Vec::with_capacity(N * 4);
    for _ in 0..N {
        tokens.push(Token::cs(ifx));
        tokens.push(Token::cs(a));
        tokens.push(Token::cs(a));
        tokens.push(Token::cs(fi));
    }
    finish(&mut vm, tokens);
    let start = Instant::now();
    vm.main_control();
    let elapsed = start.elapsed();
    let ns = elapsed.as_nanos() as f64 / N as f64;
    println!(
        "ifx: {} comparisons in {:?} ({:.1} ns/comparison, {:.0} comparisons/s)",
        N,
        elapsed,
        ns,
        1e9 / ns
    );
}

#[test]
#[ignore = "micro-benchmark; run explicitly with --ignored"]
fn hot_primitives() {
    // Warm the allocator and the page tables once.
    run_csname();
    run_ifx();
    println!("--- second run ---");
    run_csname();
    run_ifx();
}

// Keep the unused-import warning away when the benchmark is ignored.
#[allow(dead_code)]
fn _cmd_codes(vm: &mut Vm) {
    let _ = (RELAX, STOP, CsId::NONE, vm);
}
