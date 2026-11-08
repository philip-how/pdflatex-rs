//! Integer PDF coordinates and page-content emission (§7).
//!
//! Every dimension here is TeX `scaled` (sp).  Conversion to big points is
//! `pdfTeX`'s `pdf_print_bp`: `divide_scaled(s, 6_578_176, digits+2)` then
//! `pdf_print_real(..., digits)`.  No floating point touches a dimension;
//! `zround` is the only floating-point rounding and is used exactly for glue
//! setting, as in `pdftex.web` §18775/§18931.

pub const ONE_BP: i32 = 65_782; // 65781.76 rounded, pdftex.web §one_bp
pub const ONE_HUNDRED_BP: i32 = 6_578_176;

const BILLION: f64 = 1_000_000_000.0;

/// `divide_scaled` (`pdftex.web:15825`).  Returns `(result, scaled_out)`;
/// `scaled_out` is the amount of `s` that the printed value represents and
/// is used to advance `pdf_origin_h`/`pdf_origin_v`.
pub fn divide_scaled(s: i32, m: i32, dd: u32) -> (i32, i32) {
    assert!(m > 0, "divide_scaled by non-positive modulus");
    assert!(dd <= 9, "divide_scaled digit count out of range");
    let sign = if s < 0 { -1i64 } else { 1i64 };
    let s_abs = (s as i64).abs();
    let m64 = m as i64;
    let mut q = s_abs / m64;
    let mut r = s_abs % m64;
    for _ in 0..dd {
        q = 10 * q + (10 * r) / m64;
        r = (10 * r) % m64;
    }
    if 2 * r >= m64 {
        q += 1;
        r -= m64;
    }
    let ten_pow = 10i64.pow(dd);
    let scaled_out = sign * (s_abs - r / ten_pow);
    ((sign * q) as i32, scaled_out as i32)
}

/// `round_xn_over_d` (`pdftex.web:15856`): round `x*n/d`, halves away from
/// zero, in integer arithmetic.
pub fn round_xn_over_d(x: i32, n: i32, d: i32) -> i32 {
    assert!(d > 0, "round_xn_over_d by non-positive denominator");
    let negative = x < 0;
    let u = (x as i128).abs() * n as i128;
    let d = d as i128;
    let mut q = u / d;
    let r = u % d;
    if 2 * r >= d {
        q += 1;
    }
    let value = i32::try_from(q).unwrap_or(i32::MAX);
    if negative { -value } else { value }
}

/// `zround.c`: nearest integer with halves away from zero, saturated to
/// TeX's integer range.  Glue products are clamped to ±1e9 before this.
pub fn zround(r: f64) -> i32 {
    if r > 2_147_483_647.0 {
        2_147_483_647
    } else if r < -2_147_483_647.0 {
        -2_147_483_647
    } else if r >= 0.0 {
        (r + 0.5) as i32
    } else {
        (r - 0.5) as i32
    }
}

/// `vet_glue`: clamp the product before rounding.
pub fn vet_glue(value: f64) -> f64 {
    if value > BILLION {
        BILLION
    } else if value < -BILLION {
        -BILLION
    } else {
        value
    }
}

/// `pdf_print_real` (`pdftex.web:15935`) without a trailing newline.
pub fn format_real(m: i32, d: u32) -> String {
    let mut out = String::new();
    let mut m = m as i64;
    if m < 0 {
        out.push('-');
        m = -m;
    }
    let ten_pow = |k: u32| 10i64.pow(k);
    out.push_str(&(m / ten_pow(d)).to_string());
    m %= ten_pow(d);
    if m > 0 {
        out.push('.');
        let mut d = d;
        if d == 0 {
            // `m` can only be zero here when d == 0.
            return out;
        }
        d -= 1;
        while m < ten_pow(d) {
            out.push('0');
            d -= 1;
        }
        while m % 10 == 0 {
            m /= 10;
        }
        out.push_str(&m.to_string());
    }
    out
}

/// `pdf_print_bp` at a fixed decimal-digit setting.
pub fn format_bp(s: i32, digits: u32) -> String {
    let (m, _) = divide_scaled(s, ONE_HUNDRED_BP, digits + 2);
    format_real(m, digits)
}

/// `pdf_print_mag_bp`: apply `\mag` to a media dimension before printing.
pub fn format_mag_bp(s: i32, mag: i32, digits: u32) -> String {
    let s = if mag != 1000 {
        round_xn_over_d(s, mag, 1000)
    } else {
        s
    };
    format_bp(s, digits)
}

/// `min_bp_val`: one output unit in sp, rounded.
pub fn min_bp_val(digits: u32) -> i32 {
    divide_scaled(ONE_HUNDRED_BP, 10i32.pow(digits + 2), 0).0
}

/// Page-content bytes plus the origin state `pdf_set_origin_temp` compares
/// against.  This builder emits rules only; text is M3.2.
pub struct ContentBuilder {
    out: Vec<u8>,
    origin_h: i32,
    origin_v: i32,
    digits: u32,
    min_bp: i32,
}

impl ContentBuilder {
    pub fn new(digits: u32, origin_v: i32) -> ContentBuilder {
        ContentBuilder {
            out: Vec::new(),
            origin_h: 0,
            origin_v,
            digits,
            min_bp: min_bp_val(digits),
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.out
    }

    pub fn push_str(&mut self, s: &str) {
        self.out.extend_from_slice(s.as_bytes());
    }

    pub fn print_bp(&mut self, s: i32) {
        let text = format_bp(s, self.digits);
        self.push_str(&text);
    }

    pub fn print_real(&mut self, m: i32, d: u32) {
        let text = format_real(m, d);
        self.push_str(&text);
    }

    /// `pdf_set_origin_temp` (`pdftex.web:16029`).  It never updates the
    /// stored origin; only `pdf_set_origin` (text, M3.2) does.
    fn set_origin_temp(&mut self, h: i32, v: i32) -> Result<(), ()> {
        let dh = h as i64 - self.origin_h as i64;
        let dv = self.origin_v as i64 - v as i64;
        if dh.abs() >= self.min_bp as i64 || dv.abs() >= self.min_bp as i64 {
            let dh = i32::try_from(dh).map_err(|_| ())?;
            let dv = i32::try_from(dv).map_err(|_| ())?;
            self.push_str("1 0 0 1 ");
            self.print_bp(dh);
            self.push_str(" ");
            self.print_bp(dv);
            self.push_str(" cm\n");
        }
        Ok(())
    }

    /// `pdf_set_rule` (`pdftex.web:16381`), including the thin-rule strokes.
    pub fn set_rule(&mut self, x: i64, y: i64, w: i64, h: i64) -> Result<(), ()> {
        let x = i32::try_from(x).map_err(|_| ())?;
        let y = i32::try_from(y).map_err(|_| ())?;
        let w = i32::try_from(w).map_err(|_| ())?;
        let h = i32::try_from(h).map_err(|_| ())?;
        self.push_str("q\n");
        if h <= ONE_BP {
            self.set_origin_temp(x, y - (h + 1) / 2)?;
            self.push_str("[]0 d 0 J ");
            self.print_bp(h);
            self.push_str(" w 0 0 m ");
            self.print_bp(w);
            self.push_str(" 0 l S\n");
        } else if w <= ONE_BP {
            self.set_origin_temp(x + (w + 1) / 2, y)?;
            self.push_str("[]0 d 0 J ");
            self.print_bp(w);
            self.push_str(" w 0 0 m 0 ");
            self.print_bp(h);
            self.push_str(" l S\n");
        } else {
            self.set_origin_temp(x, y)?;
            self.push_str("0 0 ");
            self.print_bp(w);
            self.push_str(" ");
            self.print_bp(h);
            self.push_str(" re f\n");
        }
        self.push_str("Q\n");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zround_halves_go_away_from_zero() {
        assert_eq!(zround(2.5), 3);
        assert_eq!(zround(-2.5), -3);
        assert_eq!(zround(2.4), 2);
        assert_eq!(zround(-2.4), -2);
        assert_eq!(zround(-0.5), -1);
        assert_eq!(zround(0.5), 1);
    }

    #[test]
    fn glue_is_clamped_before_rounding() {
        assert_eq!(vet_glue(2.0e9), 1.0e9);
        assert_eq!(vet_glue(-2.0e9), -1.0e9);
        assert_eq!(zround(vet_glue(-1.5e9)), -1_000_000_000);
    }

    #[test]
    fn divide_scaled_matches_pdftex_examples() {
        // 10pt = 655360sp -> 9.963bp at three digits; scaled_out is the
        // integer-sp amount that the printed value represents.
        assert_eq!(format_bp(655_360, 3), "9.963");
        assert_eq!(format_bp(6_578_176, 3), "100");
        // Half-up rounding of the output unit.
        assert_eq!(divide_scaled(1, 2, 0).0, 1);
        // Negative values are printed with the same magnitude rounding.
        assert_eq!(format_bp(-655_360, 3), "-9.963");
    }

    #[test]
    fn configured_decimal_digits_change_only_output_rounding() {
        // 10pt in sp, the same value pdfTeX prints at each legal setting.
        assert_eq!(format_bp(655_360, 0), "10");
        assert_eq!(format_bp(655_360, 1), "10");
        assert_eq!(format_bp(655_360, 2), "9.96");
        assert_eq!(format_bp(655_360, 3), "9.963");
        assert_eq!(format_bp(655_360, 4), "9.9626");
        assert_eq!(min_bp_val(4), divide_scaled(ONE_HUNDRED_BP, 1_000_000, 0).0);
    }

    #[test]
    fn rule_bytes_follow_pdftex_shape() {
        let mut b = ContentBuilder::new(3, 6_553_600); // 100pt page height
        b.set_rule(655_360, 1_507_328, 1_966_080, 196_608).unwrap();
        let text = String::from_utf8(b.into_bytes()).unwrap();
        assert_eq!(
            text,
            "q\n1 0 0 1 9.963 76.712 cm\n0 0 29.888 2.989 re f\nQ\n"
        );
    }

    #[test]
    fn thin_rules_use_stroked_lines() {
        let mut b = ContentBuilder::new(3, 6_553_600);
        b.set_rule(655_360, 1_507_328, 98_304, 65_536).unwrap();
        let text = String::from_utf8(b.into_bytes()).unwrap();
        assert!(text.contains("[]0 d 0 J 0.996 w 0 0 m 1.494 0 l S"));
    }
}
