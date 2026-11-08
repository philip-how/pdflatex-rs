//! TeX's checked arithmetic (`tex.web` §453-455).
//!
//! Every routine sets `arith_error` instead of panicking; callers report the
//! error once, in the scanner's own words.  All computations are done in
//! `i64` internally so that the checks themselves cannot overflow, but the
//! accepted results and the overflow conditions are exactly those of the
//! 32-bit WEB routines.

/// `mult_and_add` (§453): `n*x+y`, with `arith_error` set if the result would
/// leave `[-max_answer,max_answer]`.
pub fn mult_and_add(n: i32, x: i32, y: i32, max_answer: i32, arith_error: &mut bool) -> i32 {
    let mut n = n as i64;
    let mut x = x as i64;
    let y = y as i64;
    let max_answer = max_answer as i64;
    if n < 0 {
        x = -x;
        n = -n;
    }
    if n == 0 {
        return y as i32;
    }
    if x <= (max_answer - y) / n && -x <= (max_answer + y) / n {
        (n * x + y) as i32
    } else {
        *arith_error = true;
        0
    }
}

/// `nx_plus_y` (§453).
pub fn nx_plus_y(n: i32, x: i32, y: i32, arith_error: &mut bool) -> i32 {
    mult_and_add(n, x, y, 0x7FFF_FFFF, arith_error)
}

/// `x_over_n` (§454).  Returns the quotient and sets `remainder` through the
/// second return value.
pub fn x_over_n(x: i32, n: i32, arith_error: &mut bool) -> (i32, i32) {
    if n == 0 {
        *arith_error = true;
        return (0, x);
    }
    let negative = n < 0;
    let n = (n as i64).abs();
    let x = x as i64;
    let (q, r) = if x >= 0 {
        (x / n, x % n)
    } else {
        (-((-x) / n), -((-x) % n))
    };
    if negative {
        (q as i32, -r as i32)
    } else {
        (q as i32, r as i32)
    }
}

/// `xn_over_d` (§455): `x*n/d` simulated in 1.5 precision.  `n <= 2^16`,
/// `d > 0` (`d <= 2^16`); the remainder is returned alongside the quotient.
pub fn xn_over_d(x: i32, n: i32, d: i32, arith_error: &mut bool) -> (i32, i32) {
    debug_assert!(n >= 0 && d > 0);
    let positive = x >= 0;
    let x = (x as i64).abs();
    let n = n as i64;
    let d = d as i64;
    let t = (x % 65536) * n;
    let mut u = (x / 65536) * n + t / 65536;
    let v = (u % d) * 65536 + t % 65536;
    if u / d >= 65536 {
        *arith_error = true;
    } else {
        u = 65536 * (u / d) + v / d;
    }
    let r = v % d;
    if positive {
        (u as i32, r as i32)
    } else {
        (-(u as i32), -(r as i32))
    }
}
