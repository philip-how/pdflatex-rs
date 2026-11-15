//! Safe-Rust representative construction/clone/read/drop probe for TokenList
//! representations.  NOT an engine benchmark and not a wall-time claim.
//!
//! Length histograms are the measured 2026-11-15 constructor histogram on
//! arXiv:2611.14493 (buckets: 0, 1, 2, 3-4, 5-8, 9-16, 17-32, 33-64,
//! 65-128, 129-512, 513-2048, 2049+).  Representative lengths start at the
//! bucket midpoint and the last bucket is calibrated so the synthetic token
//! total equals the measured total.  `Token` is modelled as `u32` because the
//! measured `Token` is 4 bytes.
//!
//! Variants on the owning `new(Vec)` path:
//!   A      current `Rc<[Token]>`
//!   B      global `Rc<Vec<Token>>`
//!   H      hybrid enum: slice `Rc<[Token]>` / owned `Rc<Vec<Token>>`
//!   Ascr   current handle, but the scan Vec is reused (narrow seam model)
//! The borrowed `from_slice` path is measured separately; B pays an extra
//! `Vec` allocation there, H uses its slice variant.
//!
//! Build: rustc -O token_list_repr.rs -o /var/tmp/token_list_repr

use std::hint::black_box;
use std::rc::Rc;
use std::time::Instant;

const BUCKET_LEN: [usize; 12] = [0, 1, 2, 3, 6, 12, 24, 48, 96, 320, 1280, 2048];

// assign.rs:133, macro-definition bodies: 240,255 lists / 7,928,572 tokens.
const DEF: [u64; 12] = [
    0, 12135, 33450, 40069, 51094, 53494, 25682, 11157, 7838, 4140, 889, 307,
];
// assign.rs:744, toks assignment bodies: 41,281 lists / 737,216 tokens.
const TOKS: [u64; 12] = [
    5100, 5333, 2240, 2840, 11577, 8050, 2110, 1967, 1666, 298, 68, 32,
];
// expand.rs:25, brace-stripped macro arguments: 833,941 / 11,972,851.
const ARG1: [u64; 12] = [
    59362, 143962, 106002, 80246, 114940, 163480, 83508, 55024, 18843, 7952, 566, 56,
];
// expand.rs:30, whole macro arguments: 826,748 / 3,702,199.
const ARG2: [u64; 12] = [
    59686, 575128, 31021, 39545, 44212, 46625, 16576, 7258, 5110, 1292, 179, 116,
];

type A = Rc<[u32]>;
type B = Rc<Vec<u32>>;

enum H {
    Slice(Rc<[u32]>),
    Vec(Rc<Vec<u32>>),
}

#[inline]
fn tok(i: usize) -> u32 {
    (i as u32).wrapping_mul(2_654_435_761) ^ 0x9e37_79b9
}

/// Build the representative lengths, calibrating the last non-empty bucket
/// so the sum is exactly `target_tokens`.
fn expand(hist: &[u64; 12], target_tokens: u64, out: &mut Vec<usize>) {
    out.clear();
    let mut last = 0usize;
    for (bucket, &count) in hist.iter().enumerate() {
        if count > 0 {
            last = bucket;
        }
        for _ in 0..count {
            out.push(BUCKET_LEN[bucket]);
        }
    }
    let count_last = hist[last];
    let other: u64 = hist
        .iter()
        .enumerate()
        .filter(|(b, _)| *b != last)
        .map(|(b, &c)| c * BUCKET_LEN[b] as u64)
        .sum();
    let per = if count_last == 0 {
        0
    } else {
        ((target_tokens.saturating_sub(other)) / count_last) as usize
    };
    let start = out.len() - count_last as usize;
    for slot in &mut out[start..] {
        *slot = per;
    }
}

fn build_a_owned(len: usize) -> A {
    let mut v = Vec::new();
    for i in 0..len {
        v.push(tok(i));
    }
    Rc::from(v)
}

fn build_b_owned(len: usize) -> B {
    let mut v = Vec::new();
    for i in 0..len {
        v.push(tok(i));
    }
    Rc::new(v)
}

fn build_h_owned(len: usize) -> H {
    let mut v = Vec::new();
    for i in 0..len {
        v.push(tok(i));
    }
    H::Vec(Rc::new(v))
}

fn build_a_scratch(len: usize, scratch: &mut Vec<u32>) -> A {
    scratch.clear();
    for i in 0..len {
        scratch.push(tok(i));
    }
    Rc::from(&scratch[..len])
}

fn build_a_slice(src: &[u32]) -> A {
    Rc::from(src)
}

fn build_b_slice(src: &[u32]) -> B {
    Rc::new(src.to_vec())
}

fn build_h_slice(src: &[u32]) -> H {
    H::Slice(Rc::from(src))
}

fn read_a(v: &[A]) -> u64 {
    v.iter().flat_map(|l| l.iter()).fold(0u64, |s, &t| s.wrapping_add(t as u64))
}
fn read_b(v: &[B]) -> u64 {
    v.iter().flat_map(|l| l.iter()).fold(0u64, |s, &t| s.wrapping_add(t as u64))
}
fn read_h(v: &[H]) -> u64 {
    let mut s = 0u64;
    for l in v {
        match l {
            H::Slice(x) => {
                for &t in x.iter() {
                    s = s.wrapping_add(t as u64);
                }
            }
            H::Vec(x) => {
                for &t in x.iter() {
                    s = s.wrapping_add(t as u64);
                }
            }
        }
    }
    s
}

fn clone_h(v: &[H]) -> Vec<H> {
    v.iter()
        .map(|x| match x {
            H::Slice(l) => H::Slice(l.clone()),
            H::Vec(l) => H::Vec(l.clone()),
        })
        .collect()
}

fn bench_owned(name: &str, hist: &[u64; 12], target: u64, out: &mut String) {
    let mut lengths = Vec::new();
    expand(hist, target, &mut lengths);
    let tokens: usize = lengths.iter().sum();
    out.push_str(&format!(
        "workload={name}_owned lists={} tokens={tokens}\n",
        lengths.len()
    ));

    let t = Instant::now();
    let a: Vec<A> = lengths.iter().map(|&l| build_a_owned(l)).collect();
    let ca = t.elapsed().as_nanos();
    let t = Instant::now();
    let sa = black_box(read_a(&a));
    let ra = t.elapsed().as_nanos();
    let t = Instant::now();
    let a2 = a.clone();
    let la = t.elapsed().as_nanos();
    let t = Instant::now();
    drop(a2);
    drop(a);
    let da = t.elapsed().as_nanos();

    let t = Instant::now();
    let b: Vec<B> = lengths.iter().map(|&l| build_b_owned(l)).collect();
    let cb = t.elapsed().as_nanos();
    let t = Instant::now();
    let sb = black_box(read_b(&b));
    let rb = t.elapsed().as_nanos();
    let t = Instant::now();
    let b2 = b.clone();
    let lb = t.elapsed().as_nanos();
    let t = Instant::now();
    drop(b2);
    drop(b);
    let db = t.elapsed().as_nanos();

    let t = Instant::now();
    let h: Vec<H> = lengths.iter().map(|&l| build_h_owned(l)).collect();
    let ch = t.elapsed().as_nanos();
    let t = Instant::now();
    let sh = black_box(read_h(&h));
    let rh = t.elapsed().as_nanos();
    let t = Instant::now();
    let h2 = clone_h(&h);
    let lh = t.elapsed().as_nanos();
    let t = Instant::now();
    drop(h2);
    drop(h);
    let dh = t.elapsed().as_nanos();

    let mut scratch = Vec::new();
    let t = Instant::now();
    let s: Vec<A> = lengths
        .iter()
        .map(|&l| build_a_scratch(l, &mut scratch))
        .collect();
    let cs = t.elapsed().as_nanos();
    let t = Instant::now();
    let ss = black_box(read_a(&s));
    let rs = t.elapsed().as_nanos();
    drop(s);

    assert_eq!(sa, sb);
    assert_eq!(sa, sh);
    assert_eq!(sa, ss);
    out.push_str(&format!(
        "  A    construct={ca} read={ra} clone={la} drop={da} ns\n\
         \x20 B    construct={cb} read={rb} clone={lb} drop={db} ns\n\
         \x20 H    construct={ch} read={rh} clone={lh} drop={dh} ns\n\
         \x20 Ascr construct={cs} read={rs} ns\n"
    ));
}

fn bench_slice(name: &str, h1: &[u64; 12], t1: u64, h2: &[u64; 12], t2: u64, out: &mut String) {
    let mut l1 = Vec::new();
    let mut l2 = Vec::new();
    expand(h1, t1, &mut l1);
    expand(h2, t2, &mut l2);
    let mut lengths = l1;
    lengths.extend_from_slice(&l2);
    let tokens: usize = lengths.iter().sum();
    let max_len = lengths.iter().copied().max().unwrap_or(0);
    let src: Vec<u32> = (0..max_len).map(tok).collect();
    out.push_str(&format!(
        "workload={name}_from_slice lists={} tokens={tokens} max_len={max_len}\n",
        lengths.len()
    ));

    let t = Instant::now();
    let a: Vec<A> = lengths.iter().map(|&l| build_a_slice(&src[..l])).collect();
    let ca = t.elapsed().as_nanos();
    let t = Instant::now();
    let sa = black_box(read_a(&a));
    let ra = t.elapsed().as_nanos();
    let t = Instant::now();
    let a2 = a.clone();
    let la = t.elapsed().as_nanos();
    let t = Instant::now();
    drop(a2);
    drop(a);
    let da = t.elapsed().as_nanos();

    let t = Instant::now();
    let b: Vec<B> = lengths.iter().map(|&l| build_b_slice(&src[..l])).collect();
    let cb = t.elapsed().as_nanos();
    let t = Instant::now();
    let sb = black_box(read_b(&b));
    let rb = t.elapsed().as_nanos();
    let t = Instant::now();
    let b2 = b.clone();
    let lb = t.elapsed().as_nanos();
    let t = Instant::now();
    drop(b2);
    drop(b);
    let db = t.elapsed().as_nanos();

    let t = Instant::now();
    let h: Vec<H> = lengths.iter().map(|&l| build_h_slice(&src[..l])).collect();
    let ch = t.elapsed().as_nanos();
    let t = Instant::now();
    let sh = black_box(read_h(&h));
    let rh = t.elapsed().as_nanos();
    let t = Instant::now();
    let h2 = clone_h(&h);
    let lh = t.elapsed().as_nanos();
    let t = Instant::now();
    drop(h2);
    drop(h);
    let dh = t.elapsed().as_nanos();

    assert_eq!(sa, sb);
    assert_eq!(sa, sh);
    out.push_str(&format!(
        "  A    construct={ca} read={ra} clone={la} drop={da} ns\n\
         \x20 B    construct={cb} read={rb} clone={lb} drop={db} ns\n\
         \x20 H    construct={ch} read={rh} clone={lh} drop={dh} ns\n"
    ));
}

fn main() {
    let mut out = format!(
        "token_bytes={} current_handle={} global_rcvec_handle={} hybrid_handle={}\n",
        std::mem::size_of::<u32>(),
        std::mem::size_of::<A>(),
        std::mem::size_of::<B>(),
        std::mem::size_of::<H>(),
    );
    bench_owned("def", &DEF, 7_928_572, &mut out);
    bench_owned("toks", &TOKS, 737_216, &mut out);
    bench_slice("args", &ARG1, 11_972_851, &ARG2, 3_702_199, &mut out);
    print!("{out}");
}
