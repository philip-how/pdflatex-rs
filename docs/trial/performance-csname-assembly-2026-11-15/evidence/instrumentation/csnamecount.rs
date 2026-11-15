//! TEMPORARY diagnostic counters for the 2026-11-15 `do_cs_name` byte
//! assembly measurement.  Evidence only: the module is added to the
//! counter builds, removed before the ordinary release build, and never
//! used for timed numbers.  It changes no production behaviour.
//!
//! Two kinds of numbers are kept apart:
//!   * whole-run `GlobalAlloc` counters;
//!   * whole-`do_cs_name` allocation deltas (which include allocations made
//!     by `get_x_token`, error printing, `id_lookup` and `eq_define`);
//!   * exact site counters for the local vectors, derived from observed
//!     capacity changes, with capacity-added and allocator-request bytes
//!     reported separately.  A `Vec` element is 4 bytes for `Token` and 1
//!     byte for `u8` in the two variants.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::token::Token;

static ALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);
static REALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static DEALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static DEPTH: AtomicU64 = AtomicU64::new(0);

static CALLS: AtomicU64 = AtomicU64::new(0);
static ITERATIONS: AtomicU64 = AtomicU64::new(0);
static COLLECTED: AtomicU64 = AtomicU64::new(0);
static BYTE_NONE: AtomicU64 = AtomicU64::new(0);
static LEN_0: AtomicU64 = AtomicU64::new(0);
static LEN_1: AtomicU64 = AtomicU64::new(0);
static LEN_MULTI: AtomicU64 = AtomicU64::new(0);
static MULTI_BYTES: AtomicU64 = AtomicU64::new(0);
static MAX_LEN: AtomicU64 = AtomicU64::new(0);
static CHARS_PUSHES: AtomicU64 = AtomicU64::new(0);
static CHARS_GROWTH: AtomicU64 = AtomicU64::new(0);
static CHARS_CAP_ADDED: AtomicU64 = AtomicU64::new(0);
static CHARS_REQUEST: AtomicU64 = AtomicU64::new(0);
static NAME_ALLOCS: AtomicU64 = AtomicU64::new(0);
static NAME_REQUEST: AtomicU64 = AtomicU64::new(0);
static LOOKUP_EXISTING: AtomicU64 = AtomicU64::new(0);
static LOOKUP_NEW: AtomicU64 = AtomicU64::new(0);
static RESULT_DEFINED: AtomicU64 = AtomicU64::new(0);
static RESULT_UNDEFINED: AtomicU64 = AtomicU64::new(0);
static MISSING_ENDCSNAME: AtomicU64 = AtomicU64::new(0);
static MACRO_CALLS_WHILE: AtomicU64 = AtomicU64::new(0);
static ROUTINE_ALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
static ROUTINE_ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);

pub struct CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_CALLS.fetch_add(1, Relaxed);
        ALLOC_BYTES.fetch_add(layout.size() as u64, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOC_CALLS.fetch_add(1, Relaxed);
        ALLOC_BYTES.fetch_add(layout.size() as u64, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        DEALLOC_CALLS.fetch_add(1, Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        REALLOC_CALLS.fetch_add(1, Relaxed);
        ALLOC_CALLS.fetch_add(1, Relaxed);
        ALLOC_BYTES.fetch_add(new_size as u64, Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

#[inline]
fn add(c: &AtomicU64, n: u64) {
    c.fetch_add(n, Relaxed);
}

/// Called at the top of `macro_call`; counts macro expansions that occur
/// while a csname scan is active (including nested scans).
#[inline]
pub fn note_macro_call() {
    if DEPTH.load(Relaxed) > 0 {
        add(&MACRO_CALLS_WHILE, 1);
    }
}

fn max_len(n: u64) {
    let mut old = MAX_LEN.load(Relaxed);
    while n > old {
        match MAX_LEN.compare_exchange_weak(old, n, Relaxed, Relaxed) {
            Ok(_) => break,
            Err(now) => old = now,
        }
    }
}

pub struct CsNameGuard {
    iterations: u64,
    collected: u64,
    byte_none: u64,
    chars_pushes: u64,
    chars_growth: u64,
    chars_cap_added: u64,
    chars_request: u64,
    name_allocs: u64,
    name_request: u64,
    lookup_existing: u64,
    lookup_new: u64,
    routine_alloc_calls_start: u64,
    routine_alloc_bytes_start: u64,
    ended: bool,
}

impl CsNameGuard {
    pub fn enter() -> Self {
        add(&CALLS, 1);
        DEPTH.fetch_add(1, Relaxed);
        Self {
            iterations: 0,
            collected: 0,
            byte_none: 0,
            chars_pushes: 0,
            chars_growth: 0,
            chars_cap_added: 0,
            chars_request: 0,
            name_allocs: 0,
            name_request: 0,
            lookup_existing: 0,
            lookup_new: 0,
            routine_alloc_calls_start: ALLOC_CALLS.load(Relaxed),
            routine_alloc_bytes_start: ALLOC_BYTES.load(Relaxed),
            ended: false,
        }
    }

    #[inline]
    pub fn iterate(&mut self) {
        self.iterations += 1;
    }

    /// Baseline: push a `Token` into the local `Vec<Token>`.
    #[inline]
    pub fn push_token(&mut self, v: &mut Vec<Token>, tok: Token) {
        if tok.byte().is_none() {
            self.byte_none += 1;
        }
        let cap = v.capacity();
        v.push(tok);
        self.chars_pushes += 1;
        if v.capacity() != cap {
            self.chars_growth += 1;
            self.chars_cap_added += ((v.capacity() - cap) * 4) as u64;
            self.chars_request += (v.capacity() * 4) as u64;
        }
    }

    /// Candidate: push a byte into the local `Vec<u8>`.
    #[inline]
    pub fn push_byte(&mut self, v: &mut Vec<u8>, b: u8) {
        let cap = v.capacity();
        v.push(b);
        self.chars_pushes += 1;
        if v.capacity() != cap {
            self.chars_growth += 1;
            self.chars_cap_added += (v.capacity() - cap) as u64;
            self.chars_request += v.capacity() as u64;
        }
    }

    /// Baseline: the exact `Vec::with_capacity(chars.len())` allocation.
    #[inline]
    pub fn name_alloc(&mut self, len: usize) {
        self.name_allocs += 1;
        self.name_request += len as u64;
    }

    #[inline]
    pub fn lookup(&mut self, existed: bool) {
        if existed {
            self.lookup_existing += 1;
        } else {
            self.lookup_new += 1;
        }
    }

    #[inline]
    pub fn collected(&mut self, len: usize) {
        self.collected = len as u64;
        max_len(len as u64);
        match len {
            0 => add(&LEN_0, 1),
            1 => add(&LEN_1, 1),
            _ => {
                add(&LEN_MULTI, 1);
                add(&MULTI_BYTES, len as u64);
            }
        }
    }

    #[inline]
    pub fn result(&mut self, undefined: bool) {
        if undefined {
            add(&RESULT_UNDEFINED, 1);
        } else {
            add(&RESULT_DEFINED, 1);
        }
    }

    #[inline]
    pub fn missing_endcsname(&mut self) {
        add(&MISSING_ENDCSNAME, 1);
    }

    pub fn finish(&mut self) {
        if self.ended {
            return;
        }
        self.ended = true;
        DEPTH.fetch_sub(1, Relaxed);
        add(&ITERATIONS, self.iterations);
        add(&COLLECTED, self.collected);
        add(&BYTE_NONE, self.byte_none);
        add(&CHARS_PUSHES, self.chars_pushes);
        add(&CHARS_GROWTH, self.chars_growth);
        add(&CHARS_CAP_ADDED, self.chars_cap_added);
        add(&CHARS_REQUEST, self.chars_request);
        add(&NAME_ALLOCS, self.name_allocs);
        add(&NAME_REQUEST, self.name_request);
        add(&LOOKUP_EXISTING, self.lookup_existing);
        add(&LOOKUP_NEW, self.lookup_new);
        let now_calls = ALLOC_CALLS.load(Relaxed);
        let now_bytes = ALLOC_BYTES.load(Relaxed);
        add(
            &ROUTINE_ALLOC_CALLS,
            now_calls.saturating_sub(self.routine_alloc_calls_start),
        );
        add(
            &ROUTINE_ALLOC_BYTES,
            now_bytes.saturating_sub(self.routine_alloc_bytes_start),
        );
    }
}

impl Drop for CsNameGuard {
    fn drop(&mut self) {
        self.finish();
    }
}

pub fn dump() {
    let get = |c: &AtomicU64| c.load(Relaxed);
    eprintln!(
        "CSNAMECOUNT calls={} iterations={} collected_tokens={} byte_none={} \
         len0={} len1={} multi={} multi_bytes={} max_len={} \
         chars_pushes={} chars_growth={} chars_cap_added={} chars_request={} \
         name_allocs={} name_request={} lookup_existing={} lookup_new={} \
         result_defined={} result_undefined={} missing_endcsname={} \
         macro_calls_while={} routine_alloc_calls={} routine_alloc_bytes={}",
        get(&CALLS),
        get(&ITERATIONS),
        get(&COLLECTED),
        get(&BYTE_NONE),
        get(&LEN_0),
        get(&LEN_1),
        get(&LEN_MULTI),
        get(&MULTI_BYTES),
        get(&MAX_LEN),
        get(&CHARS_PUSHES),
        get(&CHARS_GROWTH),
        get(&CHARS_CAP_ADDED),
        get(&CHARS_REQUEST),
        get(&NAME_ALLOCS),
        get(&NAME_REQUEST),
        get(&LOOKUP_EXISTING),
        get(&LOOKUP_NEW),
        get(&RESULT_DEFINED),
        get(&RESULT_UNDEFINED),
        get(&MISSING_ENDCSNAME),
        get(&MACRO_CALLS_WHILE),
        get(&ROUTINE_ALLOC_CALLS),
        get(&ROUTINE_ALLOC_BYTES),
    );
    eprintln!(
        "ALLOCGLOBAL alloc_calls={} alloc_bytes={} realloc_calls={} dealloc_calls={}",
        get(&ALLOC_CALLS),
        get(&ALLOC_BYTES),
        get(&REALLOC_CALLS),
        get(&DEALLOC_CALLS),
    );
}
