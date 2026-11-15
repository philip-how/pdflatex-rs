//! Temporary diagnostic counters for the 2026-11-15 macro-argument
//! ownership measurement.  Removed before the evidence commit; never used
//! for timed numbers.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub static ALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
pub static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);
pub static DEALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
pub static DEALLOC_BYTES: AtomicU64 = AtomicU64::new(0);
pub static REALLOC_CALLS: AtomicU64 = AtomicU64::new(0);
pub static MACRO_CALLS: AtomicU64 = AtomicU64::new(0);
pub static MACRO_ARGS: AtomicU64 = AtomicU64::new(0);
pub static PARAM_TOKENS: AtomicU64 = AtomicU64::new(0);
pub static PSTACK_PUSHES: AtomicU64 = AtomicU64::new(0);
pub static ARG_LISTS: AtomicU64 = AtomicU64::new(0);
pub static ARG_ALLOCS: AtomicU64 = AtomicU64::new(0);
pub static ARG_BYTES: AtomicU64 = AtomicU64::new(0);
pub static TOKEN_LIST_NEW_CALLS: AtomicU64 = AtomicU64::new(0);
pub static TOKEN_LIST_NEW_ALLOCS: AtomicU64 = AtomicU64::new(0);
pub static TOKEN_LIST_NEW_BYTES: AtomicU64 = AtomicU64::new(0);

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
        DEALLOC_BYTES.fetch_add(layout.size() as u64, Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        REALLOC_CALLS.fetch_add(1, Relaxed);
        ALLOC_CALLS.fetch_add(1, Relaxed);
        ALLOC_BYTES.fetch_add(new_size as u64, Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[inline]
pub fn snapshot() -> (u64, u64) {
    (ALLOC_CALLS.load(Relaxed), ALLOC_BYTES.load(Relaxed))
}

#[inline]
pub fn record(
    start: (u64, u64),
    calls: &AtomicU64,
    alloc_calls: &AtomicU64,
    alloc_bytes: &AtomicU64,
) {
    let now = snapshot();
    calls.fetch_add(1, Relaxed);
    alloc_calls.fetch_add(now.0.saturating_sub(start.0), Relaxed);
    alloc_bytes.fetch_add(now.1.saturating_sub(start.1), Relaxed);
}

pub struct DumpOnDrop;

impl Drop for DumpOnDrop {
    fn drop(&mut self) {
        let rows: &[(&str, &AtomicU64)] = &[
            ("ALLOC_CALLS", &ALLOC_CALLS),
            ("ALLOC_BYTES", &ALLOC_BYTES),
            ("DEALLOC_CALLS", &DEALLOC_CALLS),
            ("DEALLOC_BYTES", &DEALLOC_BYTES),
            ("REALLOC_CALLS", &REALLOC_CALLS),
            ("MACRO_CALLS", &MACRO_CALLS),
            ("MACRO_ARGS", &MACRO_ARGS),
            ("PARAM_TOKENS", &PARAM_TOKENS),
            ("PSTACK_PUSHES", &PSTACK_PUSHES),
            ("ARG_LISTS", &ARG_LISTS),
            ("ARG_ALLOCS", &ARG_ALLOCS),
            ("ARG_BYTES", &ARG_BYTES),
            ("TOKEN_LIST_NEW_CALLS", &TOKEN_LIST_NEW_CALLS),
            ("TOKEN_LIST_NEW_ALLOCS", &TOKEN_LIST_NEW_ALLOCS),
            ("TOKEN_LIST_NEW_BYTES", &TOKEN_LIST_NEW_BYTES),
        ];
        for (name, value) in rows {
            eprintln!("PERFCOUNTER {name}={}", value.load(Relaxed));
        }
    }
}
