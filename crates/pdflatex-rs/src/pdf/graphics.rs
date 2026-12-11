//! Runtime graphics-state stacks for `\pdfsave`, `\pdfrestore` and
//! `\pdfsetmatrix` (`pdftex.web:18666-18703`, `utils.c:1276-1450`).
//!
//! pdfTeX keeps two C globals during page output: a stack of saved cursor
//! positions (one entry per `\pdfsave`) and a stack of effective affine
//! matrices (one entry per `\pdfsetmatrix`).  The matrix stack is only used
//! for annotation coordinates and save/restore nesting; page content is
//! emitted as raw PDF `cm`/`q`/`Q` in source order.  The bookkeeping is
//! nevertheless source state: `\pdfrestore` rewinds the matrix stack to the
//! depth recorded by the matching `\pdfsave`.
//!
//! Both stacks are runtime-only, reset by format load
//! (`pdfshipoutbegin` resets the position stack at every page start; the
//! matrix stack has no page reset in the C source).

/// One affine matrix in pdfTeX's row-vector convention:
/// `(x y 1) * [[a b 0] [c d 0] [e f 1]]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matrix {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Matrix {
    /// Transform an sp point, rounding halves away from zero as
    /// `utils.c:do_matrixtransform`'s `DO_ROUND` does.
    pub fn transform(&self, x: i32, y: i32) -> (i32, i32) {
        let x_new = x as f64 * self.a + y as f64 * self.c + self.e;
        let y_new = x as f64 * self.b + y as f64 * self.d + self.f;
        (round_scaled(x_new), round_scaled(y_new))
    }
}

fn round_scaled(x: f64) -> i32 {
    let r = if x > 0.0 { x + 0.5 } else { x - 0.5 };
    r as i32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SaveEntry {
    pos_h: i32,
    pos_v: i32,
    matrix_stack: usize,
}

/// `pos_stack`/`matrix_stack` (`utils.c:1276-1400`).  Runtime only.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraphicsState {
    pos_stack: Vec<SaveEntry>,
    matrix_stack: Vec<Matrix>,
    page_mode: bool,
    page_height: i32,
    /// `last_llx`/`last_lly`/`last_urx`/`last_ury` from
    /// `matrixtransformrect` (`utils.c:1478-1488`), used by
    /// `matrixrecalculate` in `\pdfendlink`.
    last_rect: Option<(i32, i32, i32, i32)>,
}

impl GraphicsState {
    /// True only for the C-global initial shape.  `\pdfsave`/`\pdfsetmatrix`
    /// before a checkpoint would otherwise be silently lost.
    pub(crate) fn is_pristine(&self) -> bool {
        self.pos_stack.is_empty()
            && self.matrix_stack.is_empty()
            && !self.page_mode
            && self.page_height == 0
            && self.last_rect.is_none()
    }
    /// `pdfshipoutbegin(true)`: an empty position stack and page mode.
    /// The matrix stack is deliberately *not* cleared; the C source only
    /// rewinds it on `\pdfrestore`.
    pub fn begin_page(&mut self, page_height: i32) {
        self.pos_stack.clear();
        self.page_mode = true;
        self.page_height = page_height;
    }

    pub fn end_page(&mut self) -> Result<(), usize> {
        self.end_shipout()
    }

    /// `pdfshipoutbegin(false)` (`utils.c:1357`): the position stack starts
    /// empty and form-mode matrix bookkeeping is disabled.  Form content may
    /// still emit `q`/`cm`/`Q` bytes; only the annotation-coordinate matrix
    /// stack is page-only.
    pub fn begin_form(&mut self, form_height: i32) {
        self.pos_stack.clear();
        self.page_mode = false;
        self.page_height = form_height;
    }

    pub fn end_form(&mut self) -> Result<(), usize> {
        self.end_shipout()
    }

    fn end_shipout(&mut self) -> Result<(), usize> {
        // `pdfshipoutend` does not reset `page_mode`; only the next
        // `pdfshipoutbegin` does.  No whatsit executes between page
        // traversals, so this is bookkeeping fidelity.
        if self.pos_stack.is_empty() {
            Ok(())
        } else {
            Err(self.pos_stack.len())
        }
    }

    pub fn matrix_used(&self) -> bool {
        !self.matrix_stack.is_empty()
    }

    pub fn page_height_value(&self) -> i32 {
        self.page_height
    }

    pub fn current_matrix(&self) -> Option<&Matrix> {
        self.matrix_stack.last()
    }

    /// `checkpdfsave` (`utils.c:1319`): record the current downward cursor
    /// position and, in page mode, the matrix-stack depth.
    pub fn save(&mut self, cur_h: i32, cur_v: i32) {
        self.pos_stack.push(SaveEntry {
            pos_h: cur_h,
            pos_v: cur_v,
            matrix_stack: if self.page_mode {
                self.matrix_stack.len()
            } else {
                0
            },
        });
    }

    /// `checkpdfrestore` (`utils.c:1339`).  Returns the position difference
    /// for the warning, or `None` when the stack underflows (the caller
    /// still emits `Q`).
    pub fn restore(&mut self, cur_h: i32, cur_v: i32) -> Option<(u32, u32)> {
        let entry = self.pos_stack.pop()?;
        if self.page_mode {
            self.matrix_stack.truncate(entry.matrix_stack);
        }
        // pdftex_warn formats with `%u`; a negative difference wraps.
        Some((
            cur_h.wrapping_sub(entry.pos_h) as u32,
            cur_v.wrapping_sub(entry.pos_v) as u32,
        ))
    }

    /// `pdfsetmatrix` (`utils.c:1406`): push the matrix composed with the
    /// current top.  The origin is the current page point; pdfTeX's call
    /// site passes `cur_page_height - cur_v`, and `cur_v` here is the
    /// downward cursor coordinate.
    pub fn set_matrix(&mut self, cur_h: i32, cur_v: i32, a: f64, b: f64, c: f64, d: f64) {
        if !self.page_mode {
            return;
        }
        let h = cur_h as f64;
        let v = (self.page_height - cur_v) as f64;
        let x = Matrix {
            a,
            b,
            c,
            d,
            e: h * (1.0 - a) - v * c,
            f: v * (1.0 - d) - h * b,
        };
        let z = match self.matrix_stack.last() {
            Some(y) => Matrix {
                a: x.a * y.a + x.b * y.c,
                b: x.a * y.b + x.b * y.d,
                c: x.c * y.a + x.d * y.c,
                d: x.c * y.b + x.d * y.d,
                e: x.e * y.a + x.f * y.c + y.e,
                f: x.e * y.b + x.f * y.d + y.f,
            },
            None => x,
        };
        self.matrix_stack.push(z);
    }

    /// `matrixtransformrect` (`utils.c:1500`).  Transforms all four corners
    /// and returns their bounding box; stores the untransformed bounds for a
    /// later `matrixrecalculate`.
    pub fn transform_rect(
        &mut self,
        llx: i32,
        lly: i32,
        urx: i32,
        ury: i32,
    ) -> (i32, i32, i32, i32) {
        if self.page_mode && !self.matrix_stack.is_empty() {
            self.last_rect = Some((llx, lly, urx, ury));
            let m = *self.matrix_stack.last().expect("checked non-empty");
            let (x1, y1) = m.transform(llx, lly);
            let (x2, y2) = m.transform(llx, ury);
            let (x3, y3) = m.transform(urx, lly);
            let (x4, y4) = m.transform(urx, ury);
            (
                x1.min(x2).min(x3).min(x4),
                y1.min(y2).min(y3).min(y4),
                x1.max(x2).max(x3).max(x4),
                y1.max(y2).max(y3).max(y4),
            )
        } else {
            (llx, lly, urx, ury)
        }
    }

    /// `matrixrecalculate` (`utils.c:1535`): recompute the last transformed
    /// rectangle with a new right edge.
    pub fn recalculate_rect(&mut self, urx: i32) -> (i32, i32, i32, i32) {
        let Some((llx, lly, _, ury)) = self.last_rect else {
            return (0, 0, urx, 0);
        };
        self.transform_rect(llx, lly, urx, ury)
    }
}

/// glibc `sscanf(" %lf %lf %lf %lf %c", ...) == 4` for the token-list
/// rendering pdfTeX hands to `pdfsetmatrix` (`utils.c:1414`).  Leading
/// whitespace is skipped before each number; exactly four conversions must
/// succeed and nothing but whitespace may follow.  C99 `strtod` forms are
/// accepted: decimals, exponents, hexadecimal floats, infinity and NaN.
pub fn parse_matrix(data: &[u8]) -> Option<(f64, f64, f64, f64)> {
    // sscanf sees a C string; the caller still emits the original bytes.
    let data = &data[..data.iter().position(|&byte| byte == 0).unwrap_or(data.len())];
    let mut i = 0usize;
    let mut values = [0.0f64; 4];
    for value in &mut values {
        skip_space(data, &mut i);
        let (v, next) = parse_double(data, i)?;
        *value = v;
        i = next;
    }
    skip_space(data, &mut i);
    if i != data.len() {
        return None;
    }
    Some((values[0], values[1], values[2], values[3]))
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn skip_space(data: &[u8], i: &mut usize) {
    while *i < data.len() && is_space(data[*i]) {
        *i += 1;
    }
}

fn parse_double(data: &[u8], start: usize) -> Option<(f64, usize)> {
    let mut i = start;
    let mut sign = 1.0;
    if i < data.len() && (data[i] == b'+' || data[i] == b'-') {
        if data[i] == b'-' {
            sign = -1.0;
        }
        i += 1;
    }
    let rest = &data[i..];
    let lower = rest.iter().map(|b| b.to_ascii_lowercase()).collect::<Vec<_>>();
    if lower.starts_with(b"infinity") {
        return Some((sign * f64::INFINITY, i + 8));
    }
    if lower.starts_with(b"inf") {
        return Some((sign * f64::INFINITY, i + 3));
    }
    if lower.starts_with(b"nan") {
        // C99/glibc also accepts `nan(n-char-sequence)`.
        let mut end = i + 3;
        if end < data.len() && data[end] == b'(' {
            if let Some(close) = data[end..].iter().position(|&b| b == b')') {
                if !data[end + 1..end + close]
                    .iter()
                    .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                {
                    return None;
                }
                end += close + 1;
            }
        }
        return Some((sign * f64::NAN, end));
    }
    if lower.starts_with(b"0x") {
        return parse_hex(data, start);
    }
    let digits_start = i;
    let mut digits = 0usize;
    while i < data.len() && data[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < data.len() && data[i] == b'.' {
        i += 1;
        while i < data.len() && data[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if i < data.len() && (data[i] == b'e' || data[i] == b'E') {
        let exponent_mark = i;
        i += 1;
        if i < data.len() && (data[i] == b'+' || data[i] == b'-') {
            i += 1;
        }
        let exp_start = i;
        while i < data.len() && data[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            i = exponent_mark;
        }
    }
    let text = std::str::from_utf8(&data[digits_start..i]).ok()?;
    let value: f64 = text.parse().ok()?;
    Some((sign * value, i))
}

/// C99 hexadecimal floating constant (`0x1.8p3`); `strtod` accepts these in
/// glibc even though TeX input rarely uses them.
fn parse_hex(data: &[u8], start: usize) -> Option<(f64, usize)> {
    let mut i = start;
    let mut sign = 1.0;
    if data[i] == b'+' || data[i] == b'-' {
        if data[i] == b'-' {
            sign = -1.0;
        }
        i += 1;
    }
    if i + 1 >= data.len() || data[i] != b'0' || (data[i + 1] | 0x20) != b'x' {
        return None;
    }
    i += 2;
    let mut mantissa = 0.0f64;
    let mut digits = 0usize;
    while i < data.len() && data[i].is_ascii_hexdigit() {
        mantissa = mantissa * 16.0 + hex_value(data[i]) as f64;
        i += 1;
        digits += 1;
    }
    let mut fraction = 0.0f64;
    let mut scale = 1.0 / 16.0;
    if i < data.len() && data[i] == b'.' {
        i += 1;
        while i < data.len() && data[i].is_ascii_hexdigit() {
            fraction += hex_value(data[i]) as f64 * scale;
            scale /= 16.0;
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    let mut value = mantissa + fraction;
    if i < data.len() && (data[i] | 0x20) == b'p' {
        i += 1;
        let mut exp_sign = 1i32;
        if i < data.len() && (data[i] == b'+' || data[i] == b'-') {
            if data[i] == b'-' {
                exp_sign = -1;
            }
            i += 1;
        }
        let exp_start = i;
        let mut exponent = 0i32;
        while i < data.len() && data[i].is_ascii_digit() {
            exponent = exponent.saturating_mul(10).saturating_add((data[i] - b'0') as i32);
            i += 1;
        }
        if i == exp_start {
            return None;
        }
        value *= 2f64.powi(exp_sign.saturating_mul(exponent));
    }
    Some((sign * value, i))
}

fn hex_value(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        _ => b - b'A' + 10,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_matrix_accepts_source_scanf_forms_and_rejects_junk() {
        let (a, b, c, d) = parse_matrix(b"1 2 3 4").unwrap();
        assert_eq!((a, b, c, d), (1.0, 2.0, 3.0, 4.0));
        let (a, b, c, d) = parse_matrix(b" \t1-2-3-4 ").unwrap();
        assert_eq!((a, b, c, d), (1.0, -2.0, -3.0, -4.0));
        let (a, b, c, d) = parse_matrix(b"1.e2 .5 5. +.25").unwrap();
        assert_eq!((a, b, c, d), (100.0, 0.5, 5.0, 0.25));
        let (a, _, _, _) = parse_matrix(b"0x1.8p3 1 1 1").unwrap();
        assert_eq!(a, 12.0);
        let (a, _, _, _) = parse_matrix(b"inf 1 1 1").unwrap();
        assert_eq!(a, f64::INFINITY);
        let (a, _, _, _) = parse_matrix(b"nan 1 1 1").unwrap();
        assert!(a.is_nan());
        let (a, _, _, _) = parse_matrix(b"-NaN(payload) 1 1 1").unwrap();
        assert!(a.is_nan());
        for bad in [
            &b""[..],
            b"1 2 3",
            b"1 2 3 4 5",
            b"1 2 3 4 x",
            b"1,2,3,4",
            b"1.2.3.4",
            b"1 2 3 4e",
            b"nan(!) 0 0 1",
            b"nan(a b) 0 0 1",
            b"1 0 0 nan(!)",
        ] {
            assert!(parse_matrix(bad).is_none(), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn matrix_composition_uses_the_source_row_vector_formula() {
        let mut state = GraphicsState::default();
        state.begin_page(1000);
        // Translate the origin to (100, 900) in page coordinates, then rotate
        // by 90 degrees about the current point.
        state.set_matrix(100, 100, 1.0, 0.0, 0.0, 1.0);
        state.set_matrix(100, 100, 0.0, 1.0, -1.0, 0.0);
        let m = *state.current_matrix().unwrap();
        let (x, y) = m.transform(100, 900);
        assert_eq!((x, y), (100, 900));
        let (x, y) = m.transform(101, 900);
        assert_eq!((x, y), (100, 901));
    }

    #[test]
    fn save_restore_tracks_positions_and_rewinds_matrix_depth() {
        let mut state = GraphicsState::default();
        state.begin_page(1000);
        state.save(10, 20);
        state.set_matrix(10, 20, 1.0, 0.0, 0.0, 1.0);
        state.set_matrix(30, 20, 2.0, 0.0, 0.0, 2.0);
        assert_eq!(state.restore(13, 20), Some((3, 0)));
        assert!(!state.matrix_used(), "restore rewinds to the saved depth");
        assert_eq!(state.restore(13, 20), None, "underflow has no entry");
        state.save(0, 0);
        assert_eq!(state.end_page(), Err(1), "unmatched save is reported");
    }

    #[test]
    fn form_mode_ignores_matrix_bookkeeping_but_still_tracks_save_positions() {
        let mut state = GraphicsState::default();
        state.begin_form(500);
        // utils.c:pdfsetmatrix returns success without pushing in form mode.
        state.set_matrix(10, 20, 2.0, 0.0, 0.0, 2.0);
        assert!(!state.matrix_used());
        assert!(!state.page_mode);
        state.save(10, 20);
        assert_eq!(state.restore(14, 20), Some((4, 0)));
        state.save(1, 2);
        assert_eq!(state.end_form(), Err(1), "one unmatched form save remains");
        state.begin_form(500);
        assert!(state.end_form().is_ok(), "empty position stack is accepted");
    }

    #[test]
    fn begin_page_clears_positions_but_keeps_the_source_matrix_stack() {
        let mut state = GraphicsState::default();
        state.begin_page(100);
        state.save(1, 2);
        state.set_matrix(1, 2, 2.0, 0.0, 0.0, 2.0);
        state.begin_page(100);
        assert!(state.end_page().is_ok(), "page start resets pos_stack");
        assert!(state.matrix_used(), "the C matrix stack has no page reset");
    }
}
