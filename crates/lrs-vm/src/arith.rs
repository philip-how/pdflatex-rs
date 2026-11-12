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
/// second return value.  When `n` is negative the source negates the dividend
/// as well as the divisor, keeping the quotient's sign; only `remainder` is
/// negated again at the end.
pub fn x_over_n(x: i32, n: i32, arith_error: &mut bool) -> (i32, i32) {
    if n == 0 {
        *arith_error = true;
        return (0, x);
    }
    let mut x = x as i64;
    let mut n = n as i64;
    let negative = n < 0;
    if negative {
        x = -x;
        n = -n;
    }
    let (q, mut r) = if x >= 0 {
        (x / n, x % n)
    } else {
        (-((-x) / n), -((-x) % n))
    };
    if negative {
        r = -r;
    }
    (q as i32, r as i32)
}

/// §108: `inf_bad`, the infinitely bad value.
pub const INF_BAD: i32 = 10_000;

/// `badness` (§108): `floor(100*(t/s)^3 + 1/2)` in TeX's exact integer
/// approximation, capped at [`INF_BAD`].  `t` is the excess (never negative
/// at the call sites); `s` the total stretchability or shrinkability.
pub fn badness(t: i32, s: i32) -> i32 {
    if t == 0 {
        0
    } else if s <= 0 {
        INF_BAD
    } else {
        let r: i64 = if t <= 7_230_584 {
            t as i64 * 297 / s as i64
        } else if s >= 1_663_497 {
            t as i64 / (s as i64 / 297)
        } else {
            t as i64
        };
        if r > 1290 {
            INF_BAD
        } else {
            // (r^3 + 2^17) / 2^18, rounded to the nearest integer.
            ((r * r * r + 131_072) / 262_144) as i32
        }
    }
}

/// `xn_over_d` (§455): `x*n/d` simulated in 1.5 precision.  `n <= 2^16`,
/// `d > 0` (`d <= 2^16`); the remainder is returned alongside the quotient.
/// pdfTeX `ext_xn_over_d(x, n, d)`: the same `x*n/d` scaling as
/// `round_xn_over_d`, but evaluated in a wider intermediate so image
/// resolutions and `one_hundred_bp` conversions cannot overflow.
pub fn ext_xn_over_d(x: i32, n: i32, d: i32) -> i32 {
    let num = (x as i128) * (n as i128);
    let den = d as i128;
    debug_assert!(den != 0);
    let mut q = num / den;
    let r = num % den;
    if 2 * r.abs() >= den.abs() {
        q += if (num < 0) ^ (den < 0) { -1 } else { 1 };
    }
    q as i32
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x_over_n_matches_tex_vectors() {
        // §454: a negative divisor first negates the dividend, so the
        // quotient keeps its sign and only the remainder is negated again.
        let mut e = false;
        assert_eq!(x_over_n(7, 2, &mut e), (3, 1));
        assert_eq!(x_over_n(-7, 2, &mut e), (-3, -1));
        assert_eq!(x_over_n(7, -2, &mut e), (-3, 1));
        assert_eq!(x_over_n(-7, -2, &mut e), (3, -1));
        assert_eq!(x_over_n(1, -1, &mut e), (-1, 0));
        assert_eq!(x_over_n(-1, -1, &mut e), (1, 0));
        assert_eq!(x_over_n(0, -3, &mut e), (0, 0));
        assert!(!e);
        assert_eq!(x_over_n(1, 0, &mut e), (0, 1));
        assert!(e);
    }

    #[test]
    fn badness_matches_tex_vectors() {
        assert_eq!(badness(0, 0), 0);
        assert_eq!(badness(1, 0), INF_BAD);
        assert_eq!(badness(1, 1), 100);
        assert_eq!(badness(1, 2), 12); // 12.37 rounded down
        assert_eq!(badness(10, 10), 100);
        assert_eq!(badness(20, 10), 800);
        assert_eq!(badness(100, 10), INF_BAD);
        assert_eq!(badness(1_000_000, 1), INF_BAD);
        // The two overflow-avoiding branches of §108.
        assert_eq!(badness(7_230_584, 1_000_000), INF_BAD);
        assert_eq!(badness(7_230_585, 1_663_497), 8189);
    }
}
