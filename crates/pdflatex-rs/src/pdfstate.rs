//! pdfTeX's pseudo-random numbers and timers (`pdftex.web` §8, §51).
//!
//! The generator is Metafont's additive lagged-Fibonacci generator, ported
//! operation for operation so that a fixed `\pdfsetrandomseed` produces the
//! same sequence as pdfTeX.

use crate::host::Host;

pub const FRACTION_ONE: i32 = 1 << 28;
pub const FRACTION_HALF: i32 = 1 << 27;
pub const FRACTION_FOUR: i32 = 1 << 30;
pub const EL_GORDO: i32 = i32::MAX;

const UNITY: i32 = 1 << 16;
const SPEC_LOG: [i32; 29] = [
    0, 93032640, 38612034, 17922280, 8662214, 4261238, 2113709, 1052693, 525315, 262400,
    131136, 65552, 32772, 16385, 8192, 4096, 2048, 1024, 512, 256, 128, 64, 32, 16, 8, 4, 2, 1,
    1,
];

fn two_to_the(k: i32) -> i32 {
    1i32.checked_shl(k as u32).unwrap_or(0)
}

/// `make_frac` (§8): the fraction `p/q` in scaled representation.
fn make_frac(p: i32, q: i32) -> i32 {
    let mut p = p;
    let mut negative = p < 0;
    if negative {
        p = p.wrapping_neg();
    }
    let mut q = q;
    if q <= 0 {
        q = q.wrapping_neg();
        negative = !negative;
    }
    let mut n = p / q;
    p %= q;
    if n >= 8 {
        return if negative { -EL_GORDO } else { EL_GORDO };
    }
    n = (n - 1) * FRACTION_ONE;
    // Compute f = floor(2^28 (1 + p/q) + 1/2).
    let mut f = 1i32;
    loop {
        let careful = p - q;
        p = careful + p;
        if p >= 0 {
            f = f + f + 1;
        } else {
            f += f;
            p += q;
        }
        if f >= FRACTION_ONE {
            break;
        }
    }
    let careful = p - q;
    if careful + p >= 0 {
        f += 1;
    }
    if negative {
        -(f + n)
    } else {
        f + n
    }
}

/// `take_frac` (§8): `round(q*f/2^28)`.
fn take_frac(q: i32, f: i32) -> i32 {
    let mut q = q;
    let mut f = f;
    let mut negative = f < 0;
    if negative {
        f = f.wrapping_neg();
    }
    if q < 0 {
        q = q.wrapping_neg();
        negative = !negative;
    }
    let mut n = if f < FRACTION_ONE {
        0
    } else {
        let mut n = f / FRACTION_ONE;
        f %= FRACTION_ONE;
        if n != 0 && q <= EL_GORDO / n {
            n *= q;
        } else if n != 0 {
            n = EL_GORDO;
        }
        n
    };
    f += FRACTION_ONE;
    // p = floor(q*f/2^28 + 1/2) - q.
    let mut p = FRACTION_HALF;
    if q < FRACTION_FOUR {
        while f != 1 {
            if f & 1 != 0 {
                p = p.wrapping_add(q) / 2;
            } else {
                p /= 2;
            }
            f /= 2;
        }
    } else {
        while f != 1 {
            if f & 1 != 0 {
                p += (q - p) / 2;
            } else {
                p /= 2;
            }
            f /= 2;
        }
    }
    let careful = n - EL_GORDO;
    if careful.wrapping_add(p) > 0 {
        n = EL_GORDO - p;
    }
    if negative {
        -(n + p)
    } else {
        n + p
    }
}

/// `m_log` (§8).
fn m_log(x: i32) -> i32 {
    if x <= 0 {
        return 0;
    }
    let mut x = x;
    let mut y = 1302456956 + 4 - 100;
    let mut z = 27595 + 6553600;
    while x < FRACTION_FOUR {
        x = x.wrapping_mul(2);
        y -= 93032639;
        z -= 48782;
    }
    y += z / UNITY;
    let mut k = 2;
    while x > FRACTION_FOUR + 4 {
        z = ((x - 1) / two_to_the(k)) + 1;
        while x < FRACTION_FOUR + z {
            z = (z + 1) / 2;
            k += 1;
        }
        y += SPEC_LOG[k as usize];
        x -= z;
    }
    y / 8
}

/// `ab_vs_cd` (§8): compare `a*b` with `c*d`.
fn ab_vs_cd(a: i32, b: i32, c: i32, d: i32) -> i32 {
    let mut a = a;
    let mut b = b;
    let mut c = c;
    let mut d = d;
    if a < 0 {
        a = -a;
        b = -b;
    }
    if c < 0 {
        c = -c;
        d = -d;
    }
    if d <= 0 {
        if b >= 0 {
            if (a == 0 || b == 0) && (c == 0 || d == 0) {
                return 0;
            }
            return 1;
        }
        if d == 0 {
            return if a == 0 { 0 } else { -1 };
        }
        let q = a;
        a = c;
        c = q;
        let q = -b;
        b = -d;
        d = q;
    } else if b <= 0 {
        if b < 0 && a > 0 {
            return -1;
        }
        return if c == 0 { 0 } else { -1 };
    }
    loop {
        let q = a / d;
        let r = c / b;
        if q != r {
            return if q > r { 1 } else { -1 };
        }
        let q = a % d;
        let r = c % b;
        if r == 0 {
            return if q == 0 { 0 } else { 1 };
        }
        if q == 0 {
            return -1;
        }
        a = b;
        b = q;
        c = d;
        d = r;
    }
}

/// pdfTeX's random-number, timer and persistent font-map state
/// (`pdftex.web` §8, §51; `tounicode.c`).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PdfState {
    pub random_seed: i32,
    #[serde(with = "crate::eqtb::serde_arrays")]
    pub randoms: [i32; 55],
    pub j_random: usize,
    pub timer_secs: i64,
    pub timer_micros: i64,
    pub start_epoch: i64,
    /// `\pdfglyphtounicode`'s global table.  It is part of the format
    /// (`tounicode.c:497-556`), not a backend/Host cache.
    pub glyph_to_unicode: crate::tounicode::GlyphToUnicode,
}

impl Default for PdfState {
    fn default() -> Self {
        PdfState {
            random_seed: 0,
            randoms: [0; 55],
            j_random: 0,
            timer_secs: 0,
            timer_micros: 0,
            start_epoch: 0,
            glyph_to_unicode: crate::tounicode::GlyphToUnicode::default(),
        }
    }
}

impl PdfState {
    pub(crate) fn read_format(
        reader: &mut crate::dump::SliceBincodeReader<'_>,
    ) -> bincode::Result<Self> {
        let fixed = reader.take_slice(4 + 8 + 55 * 4 + 8 + 8 + 8 + 8)?;
        let random_seed = i32::from_le_bytes(fixed[0..4].try_into().unwrap());
        let randoms_len = u64::from_le_bytes(fixed[4..12].try_into().unwrap());
        if randoms_len != 55 {
            return Err(Box::new(bincode::ErrorKind::Custom(format!(
                "expected 55 table entries, found {randoms_len}"
            ))));
        }
        let mut randoms = [0i32; 55];
        for (i, slot) in randoms.iter_mut().enumerate() {
            let off = 12 + i * 4;
            *slot = i32::from_le_bytes(fixed[off..off + 4].try_into().unwrap());
        }
        let mut off = 12 + 55 * 4;
        let j_random = usize::try_from(u64::from_le_bytes(fixed[off..off + 8].try_into().unwrap()))
            .map_err(|_| Box::new(bincode::ErrorKind::SizeLimit))?;
        off += 8;
        let timer_secs = i64::from_le_bytes(fixed[off..off + 8].try_into().unwrap());
        off += 8;
        let timer_micros = i64::from_le_bytes(fixed[off..off + 8].try_into().unwrap());
        off += 8;
        let start_epoch = i64::from_le_bytes(fixed[off..off + 8].try_into().unwrap());
        let glyph_to_unicode = crate::tounicode::GlyphToUnicode::read_format(reader)?;
        Ok(Self {
            random_seed,
            randoms,
            j_random,
            timer_secs,
            timer_micros,
            start_epoch,
            glyph_to_unicode,
        })
    }

    pub fn new(host: &Host) -> PdfState {
        let (secs, micros) = host.start_clock();
        let start_epoch = host.start_epoch();
        let seed = (micros as i32) * 1000 + (secs % 1_000_000) as i32;
        let mut state = PdfState {
            random_seed: seed,
            randoms: [0; 55],
            j_random: 0,
            timer_secs: secs,
            timer_micros: micros,
            start_epoch,
            glyph_to_unicode: crate::tounicode::GlyphToUnicode::default(),
        };
        state.init_randoms(seed);
        state
    }

    /// `init_randoms` (`pdftex.web` §8).
    pub fn init_randoms(&mut self, seed: i32) {
        let mut j = seed.wrapping_abs();
        while j >= FRACTION_ONE {
            j /= 2;
        }
        let mut k = 1i32;
        for i in 0..55 {
            let jj = k;
            k = j - k;
            j = jj;
            if k < 0 {
                k += FRACTION_ONE;
            }
            self.randoms[(i * 21) % 55] = j;
        }
        self.new_randoms();
        self.new_randoms();
        self.new_randoms();
    }

    /// `new_randoms` (`pdftex.web` §8).
    fn new_randoms(&mut self) {
        for k in 0..24 {
            let mut x = self.randoms[k] - self.randoms[k + 31];
            if x < 0 {
                x += FRACTION_ONE;
            }
            self.randoms[k] = x;
        }
        for k in 24..55 {
            let mut x = self.randoms[k] - self.randoms[k - 24];
            if x < 0 {
                x += FRACTION_ONE;
            }
            self.randoms[k] = x;
        }
        self.j_random = 54;
    }

    fn next_random(&mut self) {
        if self.j_random == 0 {
            self.new_randoms();
        } else {
            self.j_random -= 1;
        }
    }

    /// `unif_rand` (`pdftex.web` §8).
    pub fn unif_rand(&mut self, x: i32) -> i32 {
        self.next_random();
        let y = take_frac(x.wrapping_abs(), self.randoms[self.j_random]);
        if y == x.wrapping_abs() {
            0
        } else if x > 0 {
            y
        } else {
            -y
        }
    }

    /// `norm_rand` (`pdftex.web` §8).
    pub fn norm_rand(&mut self) -> i32 {
        loop {
            let (x, u) = loop {
                self.next_random();
                let x = take_frac(112429, self.randoms[self.j_random] - FRACTION_HALF);
                self.next_random();
                let u = self.randoms[self.j_random];
                if x.wrapping_abs() < u {
                    break (x, u);
                }
            };
            let x = make_frac(x, u);
            let l = 139548960 - m_log(u);
            if ab_vs_cd(1024, l, x, x) >= 0 {
                return x;
            }
        }
    }

    pub fn set_seed(&mut self, seed: i32) {
        let seed = seed.wrapping_abs();
        self.random_seed = seed;
        self.init_randoms(seed);
    }

    pub fn reset_timer(&mut self, now: (i64, i64)) {
        self.timer_secs = now.0;
        self.timer_micros = now.1;
    }

    /// `get_microinterval` (`pdftex.web` §51).
    pub fn elapsed(&self, now: (i64, i64)) -> i32 {
        let (s, m) = now;
        if s - self.timer_secs > 32767 {
            return i32::MAX;
        }
        let v = if self.timer_micros > m {
            ((s - 1 - self.timer_secs) * 65536)
                + (((m + 1_000_000 - self.timer_micros) / 100) * 65536) / 10000
        } else {
            ((s - self.timer_secs) * 65536)
                + (((m - self.timer_micros) / 100) * 65536) / 10000
        };
        v.clamp(0, i32::MAX as i64) as i32
    }
}
