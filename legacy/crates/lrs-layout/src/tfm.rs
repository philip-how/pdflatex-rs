//! TeX Font Metric (TFM) parsing.
//!
//! pdfTeX positions every glyph with the widths and ligature/kern program in
//! the font's TFM file.  The bundled OpenType Latin Modern programs round
//! advances to whole font units, which drifts by a fraction of a point over a
//! line.  Using the original TFM data keeps our text on TeX's grid while the
//! OpenType outlines supply the ink.

use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct Tfm {
    /// Width in em units, indexed by encoding slot.
    widths: Vec<f32>,
    /// Exact fix_word widths, used for TeX's `store_scaled` rounding.
    width_fix: Vec<i32>,
    /// Height above the baseline in em units.
    heights: Vec<f32>,
    height_fix: Vec<i32>,
    /// Depth below the baseline in em units.
    depths: Vec<f32>,
    depth_fix: Vec<i32>,
    /// Italic correction in em units.
    italics: Vec<f32>,
    italic_fix: Vec<i32>,
    ligatures: HashMap<(u8, u8), u8>,
    kerns: HashMap<(u8, u8), f32>,
    kern_fix: HashMap<(u8, u8), i32>,
    /// Exact fix_word font dimensions (`\fontdimen`).
    param_fix: Vec<i32>,
    /// Characters whose TFM char_info has a nonzero width index.
    exists: [bool; 256],
    /// TeX `list_tag` next-larger character, indexed by encoding slot.
    next_larger: Vec<Option<u8>>,
    /// TeX `ext_tag` recipes as [top, mid, bot, rep].
    ext_recipes: Vec<Option<[u8; 4]>>,
    /// TeX's `\fontdimen2` (interword space) in em units.
    pub space: f32,
    /// `\fontdimen3` (space stretch) in em units.
    pub stretch: f32,
    /// `\fontdimen4` (space shrink) in em units.
    pub shrink: f32,
    /// `\fontdimen6` (quad) in em units.
    pub quad: f32,
    /// `\fontdimen5` (x-height) in em units.
    pub x_height: f32,
    /// `\fontdimen7`, the extra space after sentence punctuation.
    pub extra_space: f32,
}

impl Tfm {
    pub fn parse(bytes: &[u8]) -> Option<Tfm> {
        if bytes.len() < 24 {
            return None;
        }
        let half = |i: usize| u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
        let lf = half(0);
        let lh = half(2);
        let bc = half(4);
        let ec = half(6);
        let nw = half(8);
        let nh = half(10);
        let nd = half(12);
        let ni = half(14);
        let nl = half(16);
        let nk = half(18);
        let ne = half(20);
        let np = half(22);
        if ec < bc || lf * 4 > bytes.len() {
            return None;
        }
        // Keep six leading zero words so table indices are file word
        // indices (the size words are 16-bit and cannot be addressed as u32).
        let words: Vec<u32> = std::iter::repeat(0)
            .take(6)
            .chain(
                bytes[24..lf * 4]
                    .chunks_exact(4)
                    .map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]])),
            )
            .collect();
        // `char_base` and the table bases are indices into the 32-bit word
        // stream that begins after the six size words.
        let char_base = 6 + lh - bc;
        // Char_info is indexed by character code.
        let width_base = char_base + ec + 1;
        let height_base = width_base + nw;
        let depth_base = height_base + nh;
        let italic_base = depth_base + nd;
        let lig_base = italic_base + ni;
        let kern_base = lig_base + nl;
        let exten_base = kern_base + nk;
        let param_base = exten_base + ne;
        if param_base + np > words.len() {
            return None;
        }
        let fixed = |word: u32| word as i32 as f32 / 1_048_576.0;
        let table = |base: usize, n: usize| -> Vec<f32> {
            (0..n)
                .map(|i| fixed(*words.get(base + i).unwrap_or(&0)))
                .collect()
        };
        let table_fix = |base: usize, n: usize| -> Vec<i32> {
            (0..n)
                .map(|i| *words.get(base + i).unwrap_or(&0) as i32)
                .collect()
        };
        let width_table = table(width_base, nw);
        let height_table = table(height_base, nh);
        let depth_table = table(depth_base, nd);
        let italic_table = table(italic_base, ni);
        let width_table_fix = table_fix(width_base, nw);
        let height_table_fix = table_fix(height_base, nh);
        let depth_table_fix = table_fix(depth_base, nd);
        let italic_table_fix = table_fix(italic_base, ni);
        let mut widths = vec![0.0; 256];
        let mut width_fix = vec![0; 256];
        let mut heights = vec![0.0; 256];
        let mut height_fix = vec![0; 256];
        let mut depths = vec![0.0; 256];
        let mut depth_fix = vec![0; 256];
        let mut italics = vec![0.0; 256];
        let mut italic_fix = vec![0; 256];
        let mut exists = [false; 256];
        let mut next_larger: Vec<Option<u8>> = vec![None; 256];
        let mut ext_recipes: Vec<Option<[u8; 4]>> = vec![None; 256];
        for c in bc..=ec {
            let info = words[char_base + c];
            let width_index = (info >> 24) as usize;
            let height_index = ((info >> 20) & 0xf) as usize;
            let depth_index = ((info >> 16) & 0xf) as usize;
            let italic_index = ((info >> 10) & 0x3f) as usize;
            let slot = (c & 0xff) as usize;
            if width_index != 0 {
                exists[slot] = true;
                widths[slot] = *width_table.get(width_index).unwrap_or(&0.0);
                width_fix[slot] = *width_table_fix.get(width_index).unwrap_or(&0);
            }
            heights[slot] = *height_table.get(height_index).unwrap_or(&0.0);
            height_fix[slot] = *height_table_fix.get(height_index).unwrap_or(&0);
            depths[slot] = *depth_table.get(depth_index).unwrap_or(&0.0);
            depth_fix[slot] = *depth_table_fix.get(depth_index).unwrap_or(&0);
            italics[slot] = *italic_table.get(italic_index).unwrap_or(&0.0);
            italic_fix[slot] = *italic_table_fix.get(italic_index).unwrap_or(&0);
            let tag = (info >> 8) & 0x3;
            if tag == 2 {
                next_larger[slot] = Some((info & 0xff) as u8);
            } else if tag == 3 {
                let recipe_index = (info & 0xff) as usize;
                if let Some(word) = words.get(exten_base + recipe_index) {
                    let bytes = word.to_be_bytes();
                    ext_recipes[slot] = Some(bytes);
                }
            }
        }
        // Ligature/kern programs.
        let mut ligatures = HashMap::new();
        let mut kerns = HashMap::new();
        let mut kern_fix = HashMap::new();
        for c in bc..=ec {
            let slot = (c & 0xff) as u8;
            let info = words[char_base + c];
            let tag = ((info >> 8) & 0x3) as u8;
            if tag != 1 && tag != 2 {
                continue;
            }
            let start = (info & 0xff) as usize;
            let Some(first) = words.get(lig_base + start) else {
                continue;
            };
            let mut pos = start;
            // A command with skip_byte > 128 is an indirect jump into the
            // program, encoded as 256*op_byte + remainder.
            if ((first >> 24) & 0xff) > 128 {
                pos = (((first >> 8) & 0xff) as usize) * 256 + (first & 0xff) as usize;
            }
            let mut steps = 0;
            while steps < 1000 {
                steps += 1;
                let Some(command) = words.get(lig_base + pos) else {
                    break;
                };
                let skip = (command >> 24) as u8;
                // skip==128 is a terminal command that is still executed.
                if skip <= 128 {
                    let next = (command >> 16) as u8;
                    let op = (command >> 8) as u8;
                    let remainder = (command & 0xff) as usize;
                    if op < 128 {
                        ligatures.entry((slot, next)).or_insert(remainder as u8);
                    } else {
                        let index = kern_base + (op as usize - 128) * 256 + remainder;
                        if let Some(word) = words.get(index) {
                            kerns.entry((slot, next)).or_insert(fixed(*word));
                            kern_fix.entry((slot, next)).or_insert(*word as i32);
                        }
                    }
                }
                if skip >= 128 {
                    break;
                }
                pos += skip as usize + 1;
            }
        }
        let param = |index: usize| -> f32 {
            words
                .get(param_base + index)
                .map(|w| fixed(*w))
                .unwrap_or(0.0)
        };
        let param_fix: Vec<i32> = (0..np)
            .map(|index| *words.get(param_base + index).unwrap_or(&0) as i32)
            .collect();
        Some(Tfm {
            widths,
            width_fix,
            heights,
            height_fix,
            depths,
            depth_fix,
            italics,
            italic_fix,
            ligatures,
            kerns,
            kern_fix,
            param_fix,
            exists,
            next_larger,
            ext_recipes,
            space: param(1),
            stretch: param(2),
            shrink: param(3),
            x_height: param(4),
            quad: param(5),
            extra_space: param(6),
        })
    }

    pub fn has(&self, code: u8) -> bool {
        self.exists[code as usize]
    }

    pub fn width(&self, code: u8) -> f32 {
        self.widths[code as usize]
    }

    pub fn height(&self, code: u8) -> f32 {
        self.heights[code as usize]
    }

    pub fn depth(&self, code: u8) -> f32 {
        self.depths[code as usize]
    }

    pub fn italic(&self, code: u8) -> f32 {
        self.italics[code as usize]
    }

    pub fn ligature(&self, left: u8, right: u8) -> Option<u8> {
        self.ligatures.get(&(left, right)).copied()
    }

    pub fn kern(&self, left: u8, right: u8) -> f32 {
        self.kerns.get(&(left, right)).copied().unwrap_or(0.0)
    }

    /// TeX's `store_scaled`: convert a TFM fix_word to scaled points at
    /// font size `z` using the exact truncating arithmetic from tex.web.
    pub fn store_scaled(fix: i32, z: i64) -> i64 {
        let bytes = fix.to_be_bytes();
        let a = bytes[0] as i64;
        let b = bytes[1] as i64;
        let c = bytes[2] as i64;
        let d = bytes[3] as i64;
        let mut z = z;
        let mut alpha = 16i64;
        while z >= 0x4000_0000 {
            z /= 2;
            alpha *= 2;
        }
        let beta = 256 / alpha;
        let sw = ((((d * z) / 256 + c * z) / 256 + b * z) / beta);
        if a == 0 {
            sw
        } else if a == 255 {
            sw - alpha * z
        } else {
            0
        }
    }

    pub fn width_scaled(&self, code: u8, z: i64) -> i64 {
        Self::store_scaled(self.width_fix[code as usize], z)
    }

    pub fn height_scaled(&self, code: u8, z: i64) -> i64 {
        Self::store_scaled(self.height_fix[code as usize], z)
    }

    pub fn depth_scaled(&self, code: u8, z: i64) -> i64 {
        Self::store_scaled(self.depth_fix[code as usize], z)
    }

    pub fn italic_scaled(&self, code: u8, z: i64) -> i64 {
        Self::store_scaled(self.italic_fix[code as usize], z)
    }

    pub fn next_larger(&self, code: u8) -> Option<u8> {
        self.next_larger[code as usize]
    }

    pub fn ext_recipe(&self, code: u8) -> Option<[u8; 4]> {
        self.ext_recipes[code as usize]
    }

    pub fn width_fix(&self, code: u8) -> i32 {
        self.width_fix[code as usize]
    }

    pub fn height_fix(&self, code: u8) -> i32 {
        self.height_fix[code as usize]
    }

    pub fn depth_fix(&self, code: u8) -> i32 {
        self.depth_fix[code as usize]
    }

    pub fn italic_fix(&self, code: u8) -> i32 {
        self.italic_fix[code as usize]
    }

    pub fn kern_scaled(&self, left: u8, right: u8, z: i64) -> i64 {
        self.kern_fix
            .get(&(left, right))
            .map(|fix| Self::store_scaled(*fix, z))
            .unwrap_or(0)
    }

    pub fn param_scaled(&self, index: usize, z: i64) -> i64 {
        self.param_fix
            .get(index)
            .map(|fix| Self::store_scaled(*fix, z))
            .unwrap_or(0)
    }
}

/// TeX's `xn_over_d`: truncating `x * n / d`.
pub fn xn_over_d(x: i64, n: i64, d: i64) -> i64 {
    if d == 0 {
        return 0;
    }
    x * n / d
}

#[cfg(test)]
mod tests {
    use super::Tfm;

    #[test]
    fn parses_kern_programs() {
        for (name, bytes) in [
            (
                "ec-lmr10",
                &include_bytes!("../../../assets/fonts/tfm/ec-lmr10.tfm")[..],
            ),
            (
                "rm-lmr10",
                &include_bytes!("../../../assets/fonts/tfm/rm-lmr10.tfm")[..],
            ),
        ] {
            let tfm = Tfm::parse(bytes).unwrap();
            assert!(tfm.kern(80, 46) < 0.0, "{name} missing P-period kern");
            assert!(tfm.kern(84, 111) < 0.0, "{name} missing T-o kern");
        }
    }
}
