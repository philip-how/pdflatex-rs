//! TEMPORARY evidence-only counters for the token-list `get_next` fast path.
//!
//! Built only into a separate untimed diagnostic binary; never part of the
//! production candidate.  Names are stable so the reproduction helper can
//! parse `TC name value` lines from stderr.

pub static COUNTERS: [std::sync::atomic::AtomicU64; 13] =
    [const { std::sync::atomic::AtomicU64::new(0) }; 13];

pub const NAMES: [&str; 13] = [
    "get_next_calls",
    "restart_iterations",
    "token_list_iterations",
    "fast_char",
    "fast_cs",
    "fallback_backed_up",
    "fallback_end",
    "fallback_param",
    "fallback_other",
    "fallback_cs_outer",
    "fallback_dont_expand",
    "fallback_general",
    "alignment_template",
];

#[inline]
pub fn bump(index: usize) {
    COUNTERS[index].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

pub fn dump() {
    for (name, counter) in NAMES.iter().zip(COUNTERS.iter()) {
        eprintln!(
            "TC {} {}",
            name,
            counter.load(std::sync::atomic::Ordering::Relaxed)
        );
    }
}
