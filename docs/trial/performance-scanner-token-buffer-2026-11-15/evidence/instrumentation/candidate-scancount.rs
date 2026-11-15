//! TEMPORARY diagnostic counters for the `scan_toks` buffer-ownership
//! experiment.  This module is evidence only; it is removed before the final
//! ordinary release build.  It changes no production behaviour.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::token::Token;

static SCANS: AtomicU64 = AtomicU64::new(0);
static MACRO_DEF_SCANS: AtomicU64 = AtomicU64::new(0);
static XPAND_SCANS: AtomicU64 = AtomicU64::new(0);
static NESTED_SCANS: AtomicU64 = AtomicU64::new(0);
static DEPTH: AtomicU64 = AtomicU64::new(0);
static MAX_DEPTH: AtomicU64 = AtomicU64::new(0);
static LIST_PUSHES: AtomicU64 = AtomicU64::new(0);
static HEAD_PUSHES: AtomicU64 = AtomicU64::new(0);
static LIST_REALLOCS: AtomicU64 = AtomicU64::new(0);
static HEAD_REALLOCS: AtomicU64 = AtomicU64::new(0);
static LIST_BYTES: AtomicU64 = AtomicU64::new(0);
static HEAD_BYTES: AtomicU64 = AtomicU64::new(0);
static THE_EXTENDS: AtomicU64 = AtomicU64::new(0);
static THE_TOKENS: AtomicU64 = AtomicU64::new(0);
static THE_LIST_REALLOCS: AtomicU64 = AtomicU64::new(0);
static THE_HEAD_REALLOCS: AtomicU64 = AtomicU64::new(0);
static THE_LIST_BYTES: AtomicU64 = AtomicU64::new(0);
static THE_HEAD_BYTES: AtomicU64 = AtomicU64::new(0);
static PATH_NORMAL: AtomicU64 = AtomicU64::new(0);
static PATH_MISSING_RBRACE: AtomicU64 = AtomicU64::new(0);
static PATH_DONE: AtomicU64 = AtomicU64::new(0);
static HASH_BRACE: AtomicU64 = AtomicU64::new(0);
static TOTAL_TOKENS: AtomicU64 = AtomicU64::new(0);

fn add(c: &AtomicU64, n: u64) {
    c.fetch_add(n, Relaxed);
}

pub struct ScanGuard {
    list_pushes: u64,
    head_pushes: u64,
    list_reallocs: u64,
    head_reallocs: u64,
    list_bytes: u64,
    head_bytes: u64,
    the_extends: u64,
    the_tokens: u64,
    the_list_reallocs: u64,
    the_head_reallocs: u64,
    the_list_bytes: u64,
    the_head_bytes: u64,
    path: u8,
    hash_brace: bool,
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
            list_pushes: 0,
            head_pushes: 0,
            list_reallocs: 0,
            head_reallocs: 0,
            list_bytes: 0,
            head_bytes: 0,
            the_extends: 0,
            the_tokens: 0,
            the_list_reallocs: 0,
            the_head_reallocs: 0,
            the_list_bytes: 0,
            the_head_bytes: 0,
            path: 0,
            hash_brace: false,
        }
    }

    #[inline]
    pub fn push_list(&mut self, v: &mut Vec<Token>, tok: Token) {
        let cap = v.capacity();
        v.push(tok);
        self.list_pushes += 1;
        if v.capacity() != cap {
            self.list_reallocs += 1;
            self.list_bytes += ((v.capacity() - cap) * 4) as u64;
        }
    }

    #[inline]
    pub fn push_head(&mut self, v: &mut Vec<Token>, tok: Token) {
        let cap = v.capacity();
        v.push(tok);
        self.head_pushes += 1;
        if v.capacity() != cap {
            self.head_reallocs += 1;
            self.head_bytes += ((v.capacity() - cap) * 4) as u64;
        }
    }

    #[inline]
    pub fn extend_list(&mut self, v: &mut Vec<Token>, toks: &[Token]) {
        let cap = v.capacity();
        v.extend_from_slice(toks);
        self.the_extends += 1;
        self.the_tokens += toks.len() as u64;
        if v.capacity() != cap {
            self.the_list_reallocs += 1;
            self.the_list_bytes += ((v.capacity() - cap) * 4) as u64;
        }
    }

    #[inline]
    pub fn extend_head(&mut self, v: &mut Vec<Token>, toks: &[Token]) {
        let cap = v.capacity();
        v.extend_from_slice(toks);
        self.the_extends += 1;
        self.the_tokens += toks.len() as u64;
        if v.capacity() != cap {
            self.the_head_reallocs += 1;
            self.the_head_bytes += ((v.capacity() - cap) * 4) as u64;
        }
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
        add(&LIST_PUSHES, self.list_pushes);
        add(&HEAD_PUSHES, self.head_pushes);
        add(&LIST_REALLOCS, self.list_reallocs);
        add(&HEAD_REALLOCS, self.head_reallocs);
        add(&LIST_BYTES, self.list_bytes);
        add(&HEAD_BYTES, self.head_bytes);
        add(&THE_EXTENDS, self.the_extends);
        add(&THE_TOKENS, self.the_tokens);
        add(&THE_LIST_REALLOCS, self.the_list_reallocs);
        add(&THE_HEAD_REALLOCS, self.the_head_reallocs);
        add(&THE_LIST_BYTES, self.the_list_bytes);
        add(&THE_HEAD_BYTES, self.the_head_bytes);
        match self.path {
            1 => add(&PATH_MISSING_RBRACE, 1),
            2 => add(&PATH_DONE, 1),
            _ => add(&PATH_NORMAL, 1),
        }
        if self.hash_brace {
            add(&HASH_BRACE, 1);
        }
        add(
            &TOTAL_TOKENS,
            self.list_pushes + self.head_pushes + self.the_tokens,
        );
    }
}

pub fn dump() {
    let get = |c: &AtomicU64| c.load(Relaxed);
    eprintln!(
        "SCANCOUNT scans={} macro_def={} xpand={} nested={} max_depth={} \
         list_pushes={} head_pushes={} list_reallocs={} head_reallocs={} \
         list_bytes={} head_bytes={} the_extends={} the_tokens={} \
         the_list_reallocs={} the_head_reallocs={} the_list_bytes={} \
         the_head_bytes={} path_normal={} path_missing_rbrace={} path_done={} \
         hash_brace={} total_tokens={}",
        get(&SCANS),
        get(&MACRO_DEF_SCANS),
        get(&XPAND_SCANS),
        get(&NESTED_SCANS),
        get(&MAX_DEPTH),
        get(&LIST_PUSHES),
        get(&HEAD_PUSHES),
        get(&LIST_REALLOCS),
        get(&HEAD_REALLOCS),
        get(&LIST_BYTES),
        get(&HEAD_BYTES),
        get(&THE_EXTENDS),
        get(&THE_TOKENS),
        get(&THE_LIST_REALLOCS),
        get(&THE_HEAD_REALLOCS),
        get(&THE_LIST_BYTES),
        get(&THE_HEAD_BYTES),
        get(&PATH_NORMAL),
        get(&PATH_MISSING_RBRACE),
        get(&PATH_DONE),
        get(&HASH_BRACE),
        get(&TOTAL_TOKENS),
    );
}
