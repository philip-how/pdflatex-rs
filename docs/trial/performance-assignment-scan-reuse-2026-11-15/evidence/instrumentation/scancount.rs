//! TEMPORARY diagnostic counters for the assignment-scan reuse experiment.
//! Evidence only: never part of the ordinary source.  Counts capacity-change
//! events on the scan working vector (growth events, not allocator-call
//! counts) and accumulates the exact emitted token-sequence digest/count.
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

use crate::token::Token;

static SCANS: AtomicU64 = AtomicU64::new(0);
static MACRO_DEF_SCANS: AtomicU64 = AtomicU64::new(0);
static XPAND_SCANS: AtomicU64 = AtomicU64::new(0);
static NESTED_SCANS: AtomicU64 = AtomicU64::new(0);
static DEPTH: AtomicU64 = AtomicU64::new(0);
static MAX_DEPTH: AtomicU64 = AtomicU64::new(0);
static PUSHES: AtomicU64 = AtomicU64::new(0);
static EXTENDS: AtomicU64 = AtomicU64::new(0);
static EXT_TOKENS: AtomicU64 = AtomicU64::new(0);
static GROWTHS: AtomicU64 = AtomicU64::new(0);
static CAPACITY_BYTES: AtomicU64 = AtomicU64::new(0);
static DEF_GROWTHS: AtomicU64 = AtomicU64::new(0);
static DEF_CAPACITY_BYTES: AtomicU64 = AtomicU64::new(0);
static ABS_GROWTHS: AtomicU64 = AtomicU64::new(0);
static ABS_CAPACITY_BYTES: AtomicU64 = AtomicU64::new(0);
static OUT_TOKENS: AtomicU64 = AtomicU64::new(0);
static OUT_SCANS: AtomicU64 = AtomicU64::new(0);
static PATH_NORMAL: AtomicU64 = AtomicU64::new(0);
static PATH_MISSING_RBRACE: AtomicU64 = AtomicU64::new(0);
static PATH_DONE: AtomicU64 = AtomicU64::new(0);
static HASH_BRACE: AtomicU64 = AtomicU64::new(0);
static DIGEST: Mutex<u64> = Mutex::new(0xcbf2_9ce4_8422_2325);

fn add(c: &AtomicU64, n: u64) {
    c.fetch_add(n, Relaxed);
}

/// FNV-1a 64 over the `Hash` contribution of every emitted token.
struct TokenDigest(u64);

impl TokenDigest {
    fn token(&mut self, token: Token) {
        token.hash(self);
    }
}

impl Hasher for TokenDigest {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn write_u32(&mut self, n: u32) {
        self.write(&n.to_le_bytes());
    }
}

pub struct ScanGuard {
    growths: u64,
    capacity_bytes: u64,
    pushes: u64,
    extends: u64,
    ext_tokens: u64,
    macro_def: bool,
    path: u8,
    hash_brace: bool,
    finished: bool,
}

impl ScanGuard {
    pub fn enter(macro_def: bool, xpand: bool) -> Self {
        add(&SCANS, 1);
        if macro_def {
            add(&MACRO_DEF_SCANS, 1);
        }
        if xpand {
            add(&XPAND_SCANS, 1);
        }
        let depth = DEPTH.fetch_add(1, Relaxed);
        if depth > 0 {
            add(&NESTED_SCANS, 1);
        }
        let mut max = MAX_DEPTH.load(Relaxed);
        while depth + 1 > max {
            match MAX_DEPTH.compare_exchange_weak(max, depth + 1, Relaxed, Relaxed) {
                Ok(_) => break,
                Err(now) => max = now,
            }
        }
        Self {
            growths: 0,
            capacity_bytes: 0,
            pushes: 0,
            extends: 0,
            ext_tokens: 0,
            macro_def,
            path: 0,
            hash_brace: false,
            finished: false,
        }
    }

    fn note_capacity(&mut self, before: usize, after: usize) {
        if after != before {
            let bytes = ((after - before) * std::mem::size_of::<Token>()) as u64;
            self.growths += 1;
            self.capacity_bytes += bytes;
            if self.macro_def {
                add(&DEF_GROWTHS, 1);
                add(&DEF_CAPACITY_BYTES, bytes);
            } else {
                add(&ABS_GROWTHS, 1);
                add(&ABS_CAPACITY_BYTES, bytes);
            }
        }
    }

    #[inline]
    pub fn push(&mut self, v: &mut Vec<Token>, token: Token) {
        let before = v.capacity();
        v.push(token);
        self.note_capacity(before, v.capacity());
        self.pushes += 1;
    }

    #[inline]
    pub fn extend(&mut self, v: &mut Vec<Token>, tokens: &[Token]) {
        let before = v.capacity();
        v.extend_from_slice(tokens);
        self.note_capacity(before, v.capacity());
        self.extends += 1;
        self.ext_tokens += tokens.len() as u64;
    }

    /// Called once with the list actually returned by this scan, including
    /// the empty `done` returns and the missing-right-brace recovery list.
    pub fn finish(&mut self, list: &[Token]) {
        debug_assert!(!self.finished);
        self.finished = true;
        let mut global = DIGEST.lock().expect("digest lock");
        let mut digest = TokenDigest(*global);
        for &token in list {
            digest.token(token);
        }
        *global = digest.0;
        add(&OUT_TOKENS, list.len() as u64);
        add(&OUT_SCANS, 1);
    }

    pub fn missing_rbrace(&mut self) {
        self.path = 1;
    }

    pub fn done(&mut self) {
        self.path = 2;
    }

    pub fn hash_brace(&mut self) {
        self.hash_brace = true;
    }
}

impl Drop for ScanGuard {
    fn drop(&mut self) {
        DEPTH.fetch_sub(1, Relaxed);
        add(&GROWTHS, self.growths);
        add(&CAPACITY_BYTES, self.capacity_bytes);
        add(&PUSHES, self.pushes);
        add(&EXTENDS, self.extends);
        add(&EXT_TOKENS, self.ext_tokens);
        match self.path {
            1 => add(&PATH_MISSING_RBRACE, 1),
            2 => add(&PATH_DONE, 1),
            _ => add(&PATH_NORMAL, 1),
        }
        if self.hash_brace {
            add(&HASH_BRACE, 1);
        }
    }
}

pub fn dump() {
    let get = |c: &AtomicU64| c.load(Relaxed);
    eprintln!(
        "SCANASSIGN scans={} macro_def={} xpand={} nested={} max_depth={} \
         pushes={} extends={} ext_tokens={} growths={} capacity_bytes={} \
         def_growths={} def_capacity_bytes={} abs_growths={} \
         abs_capacity_bytes={} out_scans={} out_tokens={} digest={:016x} \
         path_normal={} path_missing_rbrace={} path_done={} hash_brace={}",
        get(&SCANS),
        get(&MACRO_DEF_SCANS),
        get(&XPAND_SCANS),
        get(&NESTED_SCANS),
        get(&MAX_DEPTH),
        get(&PUSHES),
        get(&EXTENDS),
        get(&EXT_TOKENS),
        get(&GROWTHS),
        get(&CAPACITY_BYTES),
        get(&DEF_GROWTHS),
        get(&DEF_CAPACITY_BYTES),
        get(&ABS_GROWTHS),
        get(&ABS_CAPACITY_BYTES),
        get(&OUT_SCANS),
        get(&OUT_TOKENS),
        *DIGEST.lock().expect("digest lock"),
        get(&PATH_NORMAL),
        get(&PATH_MISSING_RBRACE),
        get(&PATH_DONE),
        get(&HASH_BRACE),
    );
}
