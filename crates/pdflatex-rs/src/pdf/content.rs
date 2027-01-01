//! Integer PDF coordinates and page-content emission (§7).
//!
//! Every dimension here is TeX `scaled` (sp).  Conversion to big points is
//! `pdfTeX`'s `pdf_print_bp`: `divide_scaled(s, 6_578_176, digits+2)` then
//! `pdf_print_real(..., digits)`.  No floating point touches a dimension;
//! `zround` is the only floating-point rounding and is used exactly for glue
//! setting, as in `pdftex.web` §18775/§18931.

pub const ONE_BP: i32 = 65_782; // 65781.76 rounded, pdftex.web §one_bp
pub const ONE_HUNDRED_BP: i32 = 6_578_176;

/// `pdftex.web` §16291 compares `abs(s)` against `@'100000`.  WEB integer
/// constants starting with `@'` are octal (`tex.web`, "An integer number can
/// be preceded ... an octal constant"), so the TJ flush threshold is 32768
/// thousandths of an em, not decimal 100000.
const TJ_FLUSH_THRESHOLD: i32 = 0o100_000;

const BILLION: f64 = 1_000_000_000.0;

const TEN_POW: [i64; 10] = [
    1,
    10,
    100,
    1_000,
    10_000,
    100_000,
    1_000_000,
    10_000_000,
    100_000_000,
    1_000_000_000,
];

#[inline]
fn ten_pow(k: u32) -> i64 {
    if (k as usize) < TEN_POW.len() {
        TEN_POW[k as usize]
    } else {
        10i64.pow(k)
    }
}

#[inline]
fn push_u64(out: &mut Vec<u8>, mut value: u64) {
    let mut buf = [0u8; 20];
    let mut i = buf.len();
    loop {
        i -= 1;
        buf[i] = b'0' + (value % 10) as u8;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    out.extend_from_slice(&buf[i..]);
}

#[inline]
fn push_i64(out: &mut Vec<u8>, value: i64) {
    if value < 0 {
        out.push(b'-');
        push_u64(out, value.unsigned_abs());
    } else {
        push_u64(out, value as u64);
    }
}

#[inline]
fn push_real_bytes(out: &mut Vec<u8>, m: i32, d: u32) {
    let mut m = m as i64;
    if m < 0 {
        out.push(b'-');
        m = -m;
    }
    let scale = ten_pow(d);
    push_u64(out, (m / scale) as u64);
    m %= scale;
    if m > 0 {
        out.push(b'.');
        if d == 0 {
            return;
        }
        let mut d = d - 1;
        while m < ten_pow(d) {
            out.push(b'0');
            d -= 1;
        }
        while m % 10 == 0 {
            m /= 10;
        }
        push_u64(out, m as u64);
    }
}

/// `divide_scaled` (`pdftex.web:15825`).  Returns `(result, scaled_out)`;
/// `scaled_out` is the amount of `s` that the printed value represents and
/// is used to advance `pdf_origin_h`/`pdf_origin_v`.
#[inline]
pub fn divide_scaled(s: i32, m: i32, dd: u32) -> (i32, i32) {
    assert!(m > 0, "divide_scaled by non-positive modulus");
    assert!(dd <= 9, "divide_scaled digit count out of range");
    if s == 0 {
        return (0, 0);
    }
    let sign = if s < 0 { -1i64 } else { 1i64 };
    let s_abs = (s as i64).abs();
    let m64 = m as i64;
    let ten_pow = TEN_POW[dd as usize];
    // `s_abs <= 2^31` and `ten_pow <= 10^9`, so `s_abs * ten_pow <= 2.15e18 < i64::MAX`.
    let num = s_abs * ten_pow;
    let mut q = num / m64;
    let mut r = num % m64;
    if 2 * r >= m64 {
        q += 1;
        r -= m64;
    }
    let scaled_out = sign * (s_abs - r / ten_pow);
    ((sign * q) as i32, scaled_out as i32)
}

/// `round_xn_over_d` (`pdftex.web:15856`): round `x*n/d`, halves away from
/// zero, in integer arithmetic.
pub fn round_xn_over_d(x: i32, n: i32, d: i32) -> i32 {
    assert!(d > 0, "round_xn_over_d by non-positive denominator");
    let negative = x < 0;
    let u = (x as i64).abs() * n as i64;
    let d = d as i64;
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
    let mut out = Vec::with_capacity(16);
    push_real_bytes(&mut out, m, d);
    // `push_real_bytes` only emits ASCII '-', '.', and '0'..='9'.
    String::from_utf8(out).expect("ASCII decimal real")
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
/// against.  Text follows `pdftex.web`'s PDF string state: positions are in
/// scaled points, `/F<canonical> <size> Tf` switches fonts, `Td` moves the
/// text position, and inter-character spacing is a `TJ` adjustment.  No
/// floating point is used for any position.
pub struct ContentBuilder {
    out: Vec<u8>,
    origin_h: i32,
    origin_v: i32,
    /// The source `pdf_xform_height + pdf_xform_depth` (forms) or
    /// `cur_page_height` (pages), used by `\pdfsavepos` and by form
    /// placement.
    page_height: i32,
    /// The runtime C global `cur_page_height` read by `pdf_begin_text`
    /// (`pdftex.web:16208`).  For a form this is the enclosing page height,
    /// not the form's own BBox height; when an immediate form is written
    /// before any page it is still zero.
    text_page_height: i32,
    digits: u32,
    min_bp: i32,
    doing_text: bool,
    doing_string: bool,
    /// `pdf_f`: the internal font number of the last character.  This is
    /// distinct from the canonical `/F<resource>` number: pdfTeX shares one
    /// font object between all sizes and between the base and every
    /// automatically expanded variant of a TFM name, yet `pdf_begin_string`
    /// still ends the TJ array whenever `pdf_f` changes.  The PDF `Tf`
    /// operator only changes when the canonical resource or raw size does.
    internal_font: Option<crate::ids::FontId>,
    /// `get_font_auto_expand_ratio(pdf_f)`: the expansion ratio of the last
    /// internal font, compared against the incoming font by
    /// `pdf_begin_string` (`pdftex.web:16293`).
    internal_ratio: i32,
    font: Option<u32>,
    font_size6: i32,
    /// Raw `font_size[f]` of the current text font.  pdfTeX's `pdf_f` is a
    /// distinct internal font per size, so the text font identity must carry
    /// the size even when two fonts share one canonical PDF resource.
    font_size_sp: i32,
    last_font: Option<u32>,
    last_size6: i32,
    /// Current text origin in sp (origin_h) and upward page coordinate.
    h: i32,
    v: i32,
    tj_start_h: i32,
    delta_h: i32,
    /// `pdf_cur_Tm_a` (`pdftex.web:16079`): the `a` component of the
    /// current text matrix in thousandths above 1000, or 0 for the identity
    /// `1 0 0 1` matrix.  Automatically expanded fonts select a horizontal
    /// scale; switching back resets it to 1.
    cur_tm_a: i32,
    /// True while every raw literal appended to this content stream consists
    /// strictly of DeviceGray `g`/`G` color settings in `[0, 1]`.
    monochrome_literals: bool,
}

/// Truncate `coord - (n/2)` toward zero, where `n = dimension + 1` and the
/// source evaluates `(dimension + 1)/2` as a real before the integer
/// conversion (`pdftex.web:16386`).  Integer magnitudes stay exact.
fn trunc_half_sub(coord: i64, n: i64) -> i64 {
    debug_assert!(n > 0);
    let k = n / 2;
    if n % 2 == 0 {
        coord - k
    } else {
        let d = coord - k;
        if d > 0 { d - 1 } else { d }
    }
}

/// Truncate `coord + (n/2)` toward zero (`pdftex.web:16392`).
fn trunc_half_add(coord: i64, n: i64) -> i64 {
    debug_assert!(n > 0);
    let k = n / 2;
    if n % 2 == 0 {
        coord + k
    } else {
        let d = coord + k;
        if d < 0 { d + 1 } else { d }
    }
}

impl ContentBuilder {
    /// The page height in sp used by shipout traversal.
    pub(crate) fn page_height(&self) -> i32 {
        self.page_height
    }

    /// The live `pdf_origin_h`/`pdf_origin_v` CTM origin.  `pdf_x`/`pdf_y`
    /// and `out_form` measure their printed coordinates against this pair.
    pub(crate) fn origin(&self) -> (i32, i32) {
        (self.origin_h, self.origin_v)
    }

    pub fn new(digits: u32, origin_v: i32) -> ContentBuilder {
        let mut builder = ContentBuilder::new_with_text_page_height(digits, origin_v, origin_v);
        builder.out.reserve(4096);
        builder
    }

    /// Page traversal supplies the frozen media height.  Form traversal has
    /// a form-local origin/`page_height` but text origin uses the live
    /// enclosing `cur_page_height` exactly as the source does.
    pub(crate) fn new_with_text_page_height(
        digits: u32,
        origin_v: i32,
        text_page_height: i32,
    ) -> ContentBuilder {
        ContentBuilder {
            out: Vec::new(),
            origin_h: 0,
            origin_v,
            page_height: origin_v,
            text_page_height,
            digits,
            min_bp: min_bp_val(digits),
            doing_text: false,
            doing_string: false,
            internal_font: None,
            internal_ratio: 0,
            font: None,
            font_size6: 0,
            font_size_sp: 0,
            last_font: None,
            last_size6: 0,
            h: 0,
            v: origin_v,
            tj_start_h: 0,
            delta_h: 0,
            cur_tm_a: 0,
            monochrome_literals: true,
        }
    }

    /// True when every literal appended to this stream is strictly a sequence
    /// of DeviceGray `<gray> g` / `<gray> G` operations in `[0, 1]`.
    pub(crate) fn is_monochrome_only(&self) -> bool {
        self.monochrome_literals
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.out
    }

    pub fn push_str(&mut self, s: &str) {
        self.out.extend_from_slice(s.as_bytes());
    }

    /// `pdf_end_string`: close the current TJ array without a newline.
    fn end_string(&mut self) {
        if self.doing_string {
            self.push_str(")]TJ");
            self.doing_string = false;
        }
    }

    fn end_string_nl(&mut self) {
        if self.doing_string {
            self.push_str(")]TJ\n");
            self.doing_string = false;
        }
    }

    /// `pdf_begin_text`: begin a text section at the page origin.  pdfTeX
    /// calls `pdf_set_origin(0, cur_page_height)` first, so a literal that
    /// moved the origin emits the compensating `cm` before `BT`.
    fn begin_text(&mut self) {
        let text_page_height = self.text_page_height;
        // `pdf_begin_text`: pdf_set_origin(0, cur_page_height).  In a form
        // this uses the enclosing page's height, not the form BBox.
        let _ = self.set_origin(0, text_page_height as i64);
        self.push_str("BT\n");
        self.doing_text = true;
        self.internal_font = None;
        self.internal_ratio = 0;
        self.font = None;
        self.font_size_sp = 0;
        self.last_font = None;
        self.last_size6 = 0;
        self.doing_string = false;
        self.h = self.origin_h;
        self.tj_start_h = self.h;
        self.v = self.origin_v;
        self.delta_h = 0;
        self.cur_tm_a = 0;
    }

    /// `pdf_end_text`: finish the current text section.
    pub fn end_text(&mut self) {
        if self.doing_text {
            self.end_string_nl();
            self.push_str("ET\n");
            self.doing_text = false;
        }
    }

    /// `pdf_set_origin` (`pdftex.web:16012`): set the origin to `h`, `v`,
    /// updating the stored integer-sp origin by the printed `scaled_out`.
    /// Used by text start and by `set_origin` literals.
    pub fn set_origin(&mut self, h: i64, v: i64) -> Result<(), ()> {
        let dh = h - self.origin_h as i64;
        let dv = self.origin_v as i64 - v;
        if dh.abs() >= self.min_bp as i64 || dv.abs() >= self.min_bp as i64 {
            let dh = i32::try_from(dh).map_err(|_| ())?;
            let dv = i32::try_from(dv).map_err(|_| ())?;
            self.push_str("1 0 0 1 ");
            let (units, out) = divide_scaled(dh, ONE_HUNDRED_BP, self.digits + 2);
            push_real_bytes(&mut self.out, units, self.digits);
            self.origin_h += out;
            self.out.push(b' ');
            let (units, out) = divide_scaled(dv, ONE_HUNDRED_BP, self.digits + 2);
            push_real_bytes(&mut self.out, units, self.digits);
            self.origin_v -= out;
            self.push_str(" cm\n");
        }
        self.h = self.origin_h;
        self.tj_start_h = self.h;
        self.v = self.origin_v;
        self.delta_h = 0;
        Ok(())
    }

    /// `literal` (`pdftex.web:16431`): apply the mode transition, append the
    /// literal bytes verbatim, then terminate with a newline.  The bytes are
    /// never normalized or escaped.
    pub fn literal(
        &mut self,
        data: &[u8],
        mode: crate::nodes::LiteralMode,
        h: i64,
        v: i64,
    ) -> Result<(), ()> {
        use crate::nodes::LiteralMode;
        match mode {
            LiteralMode::SetOrigin => {
                self.end_text();
                self.set_origin(h, v)?;
            }
            LiteralMode::DirectPage => self.end_text(),
            LiteralMode::DirectAlways => self.end_string_nl(),
        }
        if self.monochrome_literals && !is_strictly_device_gray_literal(data) {
            self.monochrome_literals = false;
        }
        self.out.extend_from_slice(data);
        self.out.push(b'\n');
        Ok(())
    }

    /// `pdf_set_font`: emit Tf only when resource/size changes.  `size_sp`
    /// is the TFM size in scaled points; the printed size is that value in
    /// bp at four decimals (`pdf_font_size` uses `scaled_out`).
    fn set_font(&mut self, font: u32, size_sp: i32) {
        if self.last_font == Some(font) && self.last_size6 == size_sp {
            if self.font == Some(font) && self.font_size_sp == size_sp {
                return;
            }
            self.font = Some(font);
            self.font_size_sp = size_sp;
            let (_, size_out) = divide_scaled(size_sp, ONE_HUNDRED_BP, 6);
            self.font_size6 = size_out;
            return;
        }
        self.font = Some(font);
        self.font_size_sp = size_sp;
        // pdfTeX compares the raw `font_size` (sp), not the printed value,
        // but advances and TJ adjustments use `pdf_font_size := scaled_out`
        // (the printed bp value projected back into sp).
        let (printed, size_out) = divide_scaled(size_sp, ONE_HUNDRED_BP, 6);
        self.font_size6 = size_out;
        self.push_str("/F");
        push_u64(&mut self.out, font as u64);
        self.out.push(b' ');
        push_real_bytes(&mut self.out, printed, 4);
        self.push_str(" Tf");
        self.last_font = Some(font);
        self.last_size6 = size_sp;
    }

    /// `pdf_set_text_pos` (`pdftex.web:16084`): move to `cur_h` and the
    /// downward `cur_v`.  An expanded font installs the horizontal scaling
    /// in the text matrix (`Tm`); leaving it emits the identity scale again.
    fn set_text_pos(&mut self, cur_h: i64, cur_v: i64, tm_a: i32) -> Result<(), ()> {
        let cur_h = i32::try_from(cur_h).map_err(|_| ())?;
        let cur_v = i32::try_from(cur_v).map_err(|_| ())?;
        self.out.push(b' ');
        if tm_a != 0 || self.cur_tm_a != 0 {
            push_real_bytes(&mut self.out, 1000 + tm_a, 3);
            self.push_str(" 0 0 1 ");
            let (x_units, x_out) =
                divide_scaled(cur_h - self.origin_h, ONE_HUNDRED_BP, self.digits + 2);
            push_real_bytes(&mut self.out, x_units, self.digits);
            self.h = self.origin_h + x_out;
            self.out.push(b' ');
            let (v_units, v_out) =
                divide_scaled(self.origin_v - cur_v, ONE_HUNDRED_BP, self.digits + 2);
            push_real_bytes(&mut self.out, v_units, self.digits);
            self.v = self.origin_v - v_out;
            self.push_str(" Tm");
            self.cur_tm_a = tm_a;
            debug_assert!(self.cur_tm_a > -1000);
        } else {
            let x = cur_h - self.tj_start_h;
            let (x_units, x_out) = divide_scaled(x, ONE_HUNDRED_BP, self.digits + 2);
            let delta_v = self.v as i64 - cur_v as i64;
            let (v_units, v_out) = if delta_v.unsigned_abs() >= self.min_bp as u64 {
                let delta_v = i32::try_from(delta_v).map_err(|_| ())?;
                divide_scaled(delta_v, ONE_HUNDRED_BP, self.digits + 2)
            } else {
                (0, 0)
            };
            push_real_bytes(&mut self.out, x_units, self.digits);
            self.out.push(b' ');
            push_real_bytes(&mut self.out, v_units, self.digits);
            self.push_str(" Td");
            self.h = self.tj_start_h + x_out;
            self.v -= v_out;
        }
        self.tj_start_h = self.h;
        self.delta_h = 0;
        Ok(())
    }

    /// `pdf_begin_string(f)`: start or continue the TJ array for a character
    /// at `cur_h`/`cur_v` (downward sp coordinates).  `internal` is the
    /// source's internal font number `f`, `resource` the canonical
    /// `/F<number>` shared by every size and automatically expanded variant
    /// of the same TFM name, and `tm_a` the source's
    /// `get_font_auto_expand_ratio(f)` for this internal font.
    pub fn begin_string(
        &mut self,
        cur_h: i64,
        cur_v: i64,
        internal: crate::ids::FontId,
        resource: u32,
        size_sp: i32,
        tm_a: i32,
    ) -> Result<(), ()> {
        let started_text = !self.doing_text;
        if started_text {
            self.begin_text();
        }
        // pdf_begin_string switches when pdf_f <> f (`pdftex.web:16256`).
        // pdf_f is the internal font number, not the shared PDF resource
        // object: auto-expanded variants and equal-name sizes that print no
        // Tf still start a fresh TJ array.  pdf_set_font then emits Tf only
        // when the canonical resource or the raw size actually changed.
        if self.internal_font != Some(internal) {
            self.end_string();
            self.set_font(resource, size_sp);
        }
        self.internal_font = Some(internal);
        let cur_h = i32::try_from(cur_h).map_err(|_| ())?;
        let cur_v = i32::try_from(cur_v).map_err(|_| ())?;
        let diff = cur_h as i64 - (self.tj_start_h as i64 + self.delta_h as i64);
        let diff = i32::try_from(diff).map_err(|_| ())?;
        let (s, s_out) = if diff == 0 {
            (0, 0)
        } else if self.cur_tm_a == 0 {
            divide_scaled(diff, self.font_size6, 3)
        } else {
            // `pdftex.web:16266-16276`: the TJ adjustment and its cursor
            // projection are expressed in the unscaled text space, so the
            // reader's `Tm a` scaling cancels exactly.
            let s = divide_scaled(
                round_xn_over_d(diff, 1000, 1000 + self.cur_tm_a),
                self.font_size6,
                3,
            )
            .0;
            let mut s_out = 0;
            if s.unsigned_abs() < TJ_FLUSH_THRESHOLD as u32 {
                s_out = round_xn_over_d(
                    round_xn_over_d(self.font_size6, s.abs(), 1000),
                    1000 + self.cur_tm_a,
                    1000,
                );
                if s < 0 {
                    s_out = -s_out;
                }
            }
            (s, s_out)
        };
        let previous_ratio = self.internal_ratio;
        let mut must_set_text_pos = started_text
            || (self.v as i64 - cur_v as i64).unsigned_abs() >= self.min_bp as u64
            || tm_a != self.cur_tm_a
            || tm_a != previous_ratio;
        if !must_set_text_pos {
            // A TJ adjustment at or above the source threshold is replaced
            // by an explicit `Td` reset; pdfTeX computes `s` in thousandths
            // of the current font's em.
            must_set_text_pos = s.unsigned_abs() >= TJ_FLUSH_THRESHOLD as u32;
        }
        let mut s = s;
        if must_set_text_pos {
            self.end_string();
            self.set_font(resource, size_sp);
            self.set_text_pos(cur_h as i64, cur_v as i64, tm_a)?;
            s = 0;
        }
        if !self.doing_string {
            self.push_str(" [");
            if s == 0 {
                self.out.push(b'(');
            }
        }
        if s != 0 {
            if self.doing_string {
                self.out.push(b')');
            }
            push_i64(&mut self.out, -(s as i64));
            self.out.push(b'(');
            self.delta_h += s_out;
        }
        self.doing_string = true;
        self.internal_ratio = tm_a;
        Ok(())
    }

    /// `pdf_print_char`: octal-escape protected bytes.
    #[inline]
    pub fn print_char(&mut self, c: u8) {
        if c <= 32 || c == 92 || c == 40 || c == 41 || c > 127 {
            self.out.extend_from_slice(&[
                b'\\',
                b'0' + (c >> 6),
                b'0' + ((c >> 3) & 7),
                b'0' + (c & 7),
            ]);
        } else {
            self.out.push(c);
        }
    }

    /// `adv_char_width` (`pdftex.web:15901`): accumulate the rounded
    /// advance in 1/10000 em, compensating the current `Tm a` so the
    /// cursor and the PDF reader stay synchronized.
    #[inline]
    pub fn advance_char_width(&mut self, width: i32) {
        if self.cur_tm_a == 0 {
            let (_, s_out) = divide_scaled(width, self.font_size6, 4);
            self.delta_h += s_out;
        } else {
            let (s, _) = divide_scaled(
                round_xn_over_d(width, 1000, 1000 + self.cur_tm_a),
                self.font_size6,
                4,
            );
            let mut s_out = round_xn_over_d(
                round_xn_over_d(self.font_size6, s.abs(), 10_000),
                1000 + self.cur_tm_a,
                1000,
            );
            if s < 0 {
                s_out = -s_out;
            }
            self.delta_h += s_out;
        }
    }

    pub fn print_bp(&mut self, s: i32) {
        let (m, _) = divide_scaled(s, ONE_HUNDRED_BP, self.digits + 2);
        push_real_bytes(&mut self.out, m, self.digits);
    }

    pub fn print_real(&mut self, m: i32, d: u32) {
        push_real_bytes(&mut self.out, m, d);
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
        self.end_text();
        let x = i32::try_from(x).map_err(|_| ())?;
        let y = i32::try_from(y).map_err(|_| ())?;
        let w = i32::try_from(w).map_err(|_| ())?;
        let h = i32::try_from(h).map_err(|_| ())?;
        self.push_str("q\n");
        if h <= ONE_BP {
            // The source divides the real `(h + 1)/2` before subtracting;
            // conversion to `scaled` truncates toward zero, so an even
            // positive thickness moves the stroke one half-sp further than
            // integer `(h + 1) div 2` would.  Keep the sign-exact port.
            let y2 = trunc_half_sub(y as i64, h as i64 + 1);
            self.set_origin_temp(x, i32::try_from(y2).map_err(|_| ())?)?;
            self.push_str("[]0 d 0 J ");
            self.print_bp(h);
            self.push_str(" w 0 0 m ");
            self.print_bp(w);
            self.push_str(" 0 l S\n");
        } else if w <= ONE_BP {
            let x2 = trunc_half_add(x as i64, w as i64 + 1);
            self.set_origin_temp(i32::try_from(x2).map_err(|_| ())?, y)?;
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

/// Strictly validates that a raw PDF content literal consists solely of zero or
/// more DeviceGray `<gray> g` / `<gray> G` pairs with `<gray>` an unsigned
/// decimal in `[0.0, 1.0]`. Any other operator, token, comment, or syntax
/// returns `false`.
pub(crate) fn is_strictly_device_gray_literal(data: &[u8]) -> bool {
    let mut tokens = data
        .split(|&b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0c))
        .filter(|tok| !tok.is_empty());
    while let Some(num) = tokens.next() {
        let Some(op) = tokens.next() else {
            return false;
        };
        if op != b"g" && op != b"G" {
            return false;
        }
        let mut saw_digit = false;
        let mut saw_dot = false;
        for &b in num {
            match b {
                b'0'..=b'9' => saw_digit = true,
                b'.' if !saw_dot => saw_dot = true,
                _ => return false,
            }
        }
        if !saw_digit {
            return false;
        }
        let Ok(s) = std::str::from_utf8(num) else {
            return false;
        };
        let Ok(v) = s.parse::<f64>() else {
            return false;
        };
        if !(v.is_finite() && (0.0..=1.0).contains(&v)) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_gray_literal_validation_is_strict() {
        assert!(is_strictly_device_gray_literal(b""));
        assert!(is_strictly_device_gray_literal(b"   \n\t "));
        assert!(is_strictly_device_gray_literal(b"0 g 0 G"));
        assert!(is_strictly_device_gray_literal(b"1 g 1 G"));
        assert!(is_strictly_device_gray_literal(b"0.25 g 0.75 G .5 g 1.0 G"));

        assert!(!is_strictly_device_gray_literal(b"1 0 0 rg"));
        assert!(!is_strictly_device_gray_literal(b"0 0 0 RG"));
        assert!(!is_strictly_device_gray_literal(b"0 0 0 1 k"));
        assert!(!is_strictly_device_gray_literal(b"0 0 0 0 K"));
        assert!(!is_strictly_device_gray_literal(b"0 g 1 0 0 rg"));
        assert!(!is_strictly_device_gray_literal(b"-0.1 g"));
        assert!(!is_strictly_device_gray_literal(b"1.1 g"));
        assert!(!is_strictly_device_gray_literal(b". g"));
        assert!(!is_strictly_device_gray_literal(b"0.5 g % comment"));
        assert!(!is_strictly_device_gray_literal(b"q"));
        assert!(!is_strictly_device_gray_literal(b"/GS1 gs"));
        assert!(!is_strictly_device_gray_literal(b"0 g 0"));
        assert!(!is_strictly_device_gray_literal(b"0\x00g"));
        assert!(!is_strictly_device_gray_literal(b"0.5g"));

        let mut b = ContentBuilder::new(3, 6_553_600);
        assert!(b.is_monochrome_only());
        b.literal(b"0 g 0 G", crate::nodes::LiteralMode::DirectAlways, 0, 0)
            .unwrap();
        assert!(b.is_monochrome_only());
        b.literal(b"1 0 0 rg", crate::nodes::LiteralMode::DirectAlways, 0, 0)
            .unwrap();
        assert!(!b.is_monochrome_only());
        b.literal(b"0 g 0 G", crate::nodes::LiteralMode::DirectAlways, 0, 0)
            .unwrap();
        assert!(!b.is_monochrome_only());
    }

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
    fn shared_resource_identity_still_switches_text_size() {
        // cmr10 10pt -> 20pt -> 10pt share /F1 but are distinct TeX fonts;
        // pdf_begin_string compares pdf_f, which carries the size.
        let mut b = ContentBuilder::new(3, 6_553_600);
        for (internal, size) in [(1u32, 655_360), (2, 1_310_720), (3, 655_360)] {
            b.begin_string(
                655_360,
                6_553_600,
                crate::ids::FontId(internal),
                1,
                size,
                0,
            )
            .unwrap();
            b.print_char(b'A');
            b.advance_char_width(491_520);
        }
        b.end_text();
        let text = String::from_utf8(b.into_bytes()).unwrap();
        assert_eq!(text.matches("/F1 9.9626 Tf").count(), 2, "{text}");
        assert_eq!(text.matches("/F1 19.9253 Tf").count(), 1, "{text}");
        let large = text.find("/F1 19.9253 Tf").unwrap();
        assert!(text[large..].contains("/F1 9.9626 Tf"), "{text}");
    }

    #[test]
    fn internal_font_change_ends_tj_array_without_a_tf_switch() {
        // A base font and its automatically expanded variant print the same
        // `/F` resource at the same raw size, but pdfTeX's `pdf_f` is the
        // internal font number.  `pdf_begin_string` still closes the TJ
        // array (`pdftex.web:16256-16259`); `pdf_set_font` then prints no
        // `Tf` because the canonical resource and `font_size` are unchanged.
        let mut b = ContentBuilder::new(3, 6_553_600);
        for (internal, ch) in [(1u32, b'A'), (2u32, b'B'), (3u32, b'C')] {
            b.begin_string(
                0,
                6_553_600,
                crate::ids::FontId(internal),
                1,
                655_360,
                0,
            )
            .unwrap();
            b.print_char(ch);
        }
        b.end_text();
        let text = String::from_utf8(b.into_bytes()).unwrap();
        assert_eq!(text.matches("[(").count(), 3, "{text}");
        assert_eq!(text.matches(")]TJ").count(), 3, "{text}");
        assert_eq!(text.matches(" Tf").count(), 1, "{text}");
        assert!(text.contains("[(A)]TJ [(B)]TJ [(C)]TJ"), "{text}");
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

    #[test]
    fn half_sp_rule_offsets_truncate_the_real_expression_toward_zero() {
        // h = 65536: real (h+1)/2 = 32768.5.  Subtracting truncates the
        // whole expression, not the half first.
        assert_eq!(trunc_half_sub(1_376_246, 65_537), 1_343_477);
        assert_eq!(trunc_half_sub(0, 3), -1, "0 - 1.5 truncates to -1");
        assert_eq!(trunc_half_sub(-1, 3), -2, "-1 - 1.5 truncates to -2");
        assert_eq!(trunc_half_add(1, 65_537), 32_769);
        assert_eq!(trunc_half_add(-1, 65_537), 32_767);
        assert_eq!(trunc_half_add(-32_769, 65_537), 0);
        // Even n is exact in both directions.
        assert_eq!(trunc_half_sub(10, 4), 8);
        assert_eq!(trunc_half_add(-10, 4), -8);
    }

    /// One `A` glyph followed by a same-baseline move of `diff` sp, with
    /// cmr10's 0.75 em `A` advance at `size_sp`.
    fn threshold_after_glyph(diff: i32, size_sp: i32) -> String {
        let width = i32::try_from(491_520i64 * size_sp as i64 / 655_360).unwrap();
        let mut b = ContentBuilder::new(3, 6_553_600);
        b.begin_string(0, 6_553_600, crate::ids::FontId(1), 1, size_sp, 0)
            .unwrap();
        b.print_char(b'A');
        b.advance_char_width(width);
        b.begin_string(
            width as i64 + diff as i64,
            6_553_600,
            crate::ids::FontId(1),
            1,
            size_sp,
            0,
        )
        .unwrap();
        b.print_char(b'B');
        b.end_text();
        String::from_utf8(b.into_bytes()).unwrap()
    }

    #[test]
    fn tj_to_td_threshold_is_the_octal_source_constant() {
        // 32768 thousandths of a 10pt em is 21474836.48sp, so 21474836sp
        // rounds up to the flush threshold and 21474180sp stays just below.
        let flush = threshold_after_glyph(21_474_836, 655_360);
        assert!(flush.contains(" Td [(B)]TJ"), "{flush}");
        assert_eq!(flush.matches(" Td").count(), 2, "{flush}");

        let near = threshold_after_glyph(21_474_180, 655_360);
        assert!(near.contains("[(A)-32767(B)]TJ"), "{near}");
        assert_eq!(near.matches(" Td").count(), 1, "{near}");

        let negative = threshold_after_glyph(-21_474_836, 655_360);
        assert_eq!(negative.matches(" Td").count(), 2, "{negative}");

        let negative_near = threshold_after_glyph(-21_474_180, 655_360);
        assert!(negative_near.contains("[(A)32767(B)]TJ"), "{negative_near}");
        assert_eq!(negative_near.matches(" Td").count(), 1, "{negative_near}");

        // At 20pt the same sp move is only 16384 units, so it stays in TJ.
        let twenty = threshold_after_glyph(21_474_836, 1_310_720);
        assert!(twenty.contains("[(A)-16384(B)]TJ"), "{twenty}");
        assert_eq!(twenty.matches(" Td").count(), 1, "{twenty}");
    }

    #[test]
    fn tj_threshold_is_independent_of_output_precision() {
        // `\\pdfdecimaldigits` (0..=4) changes how the Td operands and TJ
        // adjustments are printed, never the font-relative flush decision.
        for digits in 0..=4 {
            let mut b = ContentBuilder::new(digits, 6_553_600);
            b.begin_string(0, 6_553_600, crate::ids::FontId(1), 1, 655_360, 0)
                .unwrap();
            b.print_char(b'A');
            b.advance_char_width(491_520);
            b.begin_string(
                491_520 + 21_474_836,
                6_553_600,
                crate::ids::FontId(1),
                1,
                655_360,
                0,
            )
            .unwrap();
            b.print_char(b'B');
            b.end_text();
            let text = String::from_utf8(b.into_bytes()).unwrap();
            assert_eq!(text.matches(" Td").count(), 2, "digits={digits}: {text}");
        }
    }

    #[test]
    fn round_xn_over_d_i64_matches_i128_reference_across_extremes() {
        fn ref_i128(x: i32, n: i32, d: i32) -> i32 {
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

        let xs = [
            0,
            1,
            -1,
            499,
            500,
            501,
            -499,
            -500,
            -501,
            655_360,
            -655_360,
            i32::MAX,
            i32::MIN + 1,
            i32::MIN,
        ];
        let ns = [0, 1, 2, 500, 1000, 65536, i32::MAX];
        let ds = [1, 2, 3, 7, 1000, 65536, i32::MAX];
        for &x in &xs {
            for &n in &ns {
                for &d in &ds {
                    assert_eq!(
                        round_xn_over_d(x, n, d),
                        ref_i128(x, n, d),
                        "x={x}, n={n}, d={d}"
                    );
                }
            }
        }
        // Negative `n` when result fits in `i32` without `-i32::MIN` negation overflow.
        for &x in &[-655_360, -1, 0, 1, 655_360] {
            for &n in &[-1000, -500, -1] {
                for &d in &[1, 3, 1000] {
                    assert_eq!(round_xn_over_d(x, n, d), ref_i128(x, n, d));
                }
            }
        }
    }
}
