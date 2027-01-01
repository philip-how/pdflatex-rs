//! Hyphenation: patterns, the packed trie and the exception dictionary.
//!
//! Ported from `tex.web` §923-966 (Liang's algorithm, `new_hyph_exceptions`,
//! `new_patterns`, `init_trie`) and the `etex.ch` changes for
//! `\savinghyphcodes` (`hyph_root`, `set_hyph_index`, `set_lc_code`, and the
//! extra packing in `init_trie`; `etex.ch` §42-43 and 6230-6295).  The packed
//! trie and the exception table live in `State` as plain data, so a format
//! dump carries them along.
//!
//! The pattern trie is built in the linked form TeX uses while `\patterns`
//! is being read, compressed by identifying equal subtries, and only then
//! packed with the top-down first-fit procedure.  The exact packed layout
//! matters for TeX's `trie_size` capacity behaviour; hyphenation decisions
//! are checked against pdfTeX on the real English patterns.

use crate::Vm;
use crate::cmd::*;
use crate::dump::SliceBincodeReader;
use crate::eqtb::*;
use crate::registry::Registry;

/// `trie_size` from the pinned TinyTeX `texmf.cnf` (texmf-dist/web2c:
/// `trie_size = 1100000`), the runtime replacement for tex.web's 8000.
pub const TRIE_SIZE: usize = 1_100_000;
/// `trie_op_size=35111` from TeX Live's `tex.ch` ("bigtrie").
pub const TRIE_OP_SIZE: usize = 35_111;
/// `hyph_size` from the pinned TinyTeX `texmf.cnf` (8191).
pub const HYPH_SIZE: usize = 8191;
/// `max_trie_op=65535` (`tex.ch`).
const MAX_TRIE_OP: u16 = 65535;
/// `min_trie_op=0`.
const MIN_TRIE_OP: u16 = 0;

/// A capacity stop during trie construction.  The caller reports it through
/// `Vm::overflow`, which owns the diagnostic text and the fatal state.
#[derive(Clone, Copy, Debug)]
pub struct HyphOverflow {
    pub what: &'static str,
    pub size: i32,
}

fn pattern_memory() -> HyphOverflow {
    HyphOverflow {
        what: "pattern memory",
        size: TRIE_SIZE as i32,
    }
}

/// The linked trie and auxiliary arrays used while patterns are being read
/// (§929-958).  Kept in `State` so a dump taken before `init_trie` is still
/// complete; after `init_trie` the linked data is dead but harmless.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct LinkedTrie {
    /// `trie_c`: characters to match (node 0 is the sentinel).
    #[serde(deserialize_with = "crate::snapshot::de_byte_vec")]
    pub c: Vec<u8>,
    /// `trie_o`: operations to perform (0 = none, TeX's `min_trie_op`).
    pub o: Vec<u16>,
    /// `trie_l`: left subtrie links.  `trie_l[0]` is the pattern root.
    pub l: Vec<u32>,
    /// `trie_r`: right subtrie links.  `trie_r[0]` is the e-TeX hyph-code root.
    pub r: Vec<u32>,

    /// `trie_op_hash`, indexed -trie_op_size..=trie_op_size via +offset.
    op_hash: Vec<u16>,
    #[serde(deserialize_with = "crate::snapshot::de_byte_vec")]
    op_lang: Vec<u8>,
    op_val: Vec<u16>,
    op_ptr: usize,
    used: Vec<u16>,

    /// `trie_hash`/`trie_ref`.  The Pascal array is indexed by node id or
    /// hash slot; a map keeps the same logical probing without allocating
    /// `trie_size` words per `State`.  `BTreeMap` (not `HashMap`) so that a
    /// serialized format snapshot is deterministic; nothing iterates it.
    hash: std::collections::BTreeMap<u32, u32>,
    /// `trie_taken`, indexed by packed location.
    taken: Vec<bool>,
    /// `trie_back`, the backward links in holes (packing only).
    back: Vec<u32>,
    /// `trie_min`, indexed by character.
    min: Vec<u32>,
    /// `trie_max`.
    pub max: u32,
    /// `trie_not_ready`.
    pub not_ready: bool,
}

impl LinkedTrie {
    fn new() -> LinkedTrie {
        LinkedTrie {
            c: vec![0],
            o: vec![MIN_TRIE_OP],
            l: vec![0],
            r: vec![0],
            op_hash: vec![0; 2 * TRIE_OP_SIZE + 1],
            op_lang: vec![0; TRIE_OP_SIZE + 1],
            op_val: vec![0; TRIE_OP_SIZE + 1],
            op_ptr: 0,
            used: vec![0; 256],
            hash: std::collections::BTreeMap::new(),
            taken: vec![false; 1],
            back: vec![0; 1],
            min: (0..256).map(|p| p as u32 + 1).collect(),
            max: 0,
            not_ready: true,
        }
    }

    /// The packed trie is complete by the time a format is dumped.
    pub(crate) fn packed_workspace(&self) -> Option<Self> {
        if self.not_ready {
            return None;
        }
        Some(Self {
            max: self.max,
            not_ready: false,
            ..Self::default()
        })
    }

    fn read_format(reader: &mut SliceBincodeReader<'_>) -> bincode::Result<Self> {
        Ok(Self {
            c: reader.take_elements(1)?.to_vec(),
            o: read_format_words(reader, u16::from_le_bytes)?,
            l: read_format_words(reader, u32::from_le_bytes)?,
            r: read_format_words(reader, u32::from_le_bytes)?,
            op_hash: read_format_words(reader, u16::from_le_bytes)?,
            op_lang: reader.take_elements(1)?.to_vec(),
            op_val: read_format_words(reader, u16::from_le_bytes)?,
            op_ptr: reader.deserialize()?,
            used: read_format_words(reader, u16::from_le_bytes)?,
            hash: reader
                .take_elements(8)?
                .chunks_exact(8)
                .map(|pair| {
                    let key = u32::from_le_bytes(pair[..4].try_into().unwrap());
                    let value = u32::from_le_bytes(pair[4..].try_into().unwrap());
                    (key, value)
                })
                .collect(),
            taken: reader
                .take_elements(1)?
                .iter()
                .map(|&byte| match byte {
                    0 => Ok(false),
                    1 => Ok(true),
                    _ => Err(Box::new(bincode::ErrorKind::InvalidBoolEncoding(byte))),
                })
                .collect::<bincode::Result<_>>()?,
            back: read_format_words(reader, u32::from_le_bytes)?,
            min: read_format_words(reader, u32::from_le_bytes)?,
            max: reader.deserialize()?,
            not_ready: reader.deserialize()?,
        })
    }

    #[inline]
    fn node(&self, p: u32) -> (u8, u16, u32, u32) {
        let p = p as usize;
        (self.c[p], self.o[p], self.l[p], self.r[p])
    }
}

/// The packed trie (`tex.web` §926-928, §958-962).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct PackedTrie {
    /// `trie_link`.
    pub link: Vec<u32>,
    /// `trie_char`.
    #[serde(deserialize_with = "crate::snapshot::de_byte_vec")]
    pub ch: Vec<u8>,
    /// `trie_op` (a `trie_opcode` in web2c, so 16 bits).
    pub op: Vec<u16>,
    /// `trie_max`.
    pub max: u32,
}

impl PackedTrie {
    fn new() -> PackedTrie {
        PackedTrie {
            link: vec![0; 257],
            ch: vec![0; 257],
            op: vec![0; 257],
            max: 0,
        }
    }

    fn read_format(reader: &mut SliceBincodeReader<'_>) -> bincode::Result<Self> {
        Ok(Self {
            link: read_format_words(reader, u32::from_le_bytes)?,
            ch: reader.take_elements(1)?.to_vec(),
            op: read_format_words(reader, u16::from_le_bytes)?,
            max: reader.deserialize()?,
        })
    }
}

/// `hyf_distance`, `hyf_num`, `hyf_next` and `op_start` (§928).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct OpTables {
    #[serde(deserialize_with = "crate::snapshot::de_byte_vec")]
    pub distance: Vec<u8>,
    #[serde(deserialize_with = "crate::snapshot::de_byte_vec")]
    pub num: Vec<u8>,
    pub next: Vec<u16>,
    pub start: Vec<u16>,
}

impl OpTables {
    fn new() -> OpTables {
        OpTables {
            distance: vec![0; TRIE_OP_SIZE + 1],
            num: vec![0; TRIE_OP_SIZE + 1],
            next: vec![0; TRIE_OP_SIZE + 1],
            start: vec![0; 256],
        }
    }

    fn read_format(reader: &mut SliceBincodeReader<'_>) -> bincode::Result<Self> {
        Ok(Self {
            distance: reader.take_elements(1)?.to_vec(),
            num: reader.take_elements(1)?.to_vec(),
            next: read_format_words(reader, u16::from_le_bytes)?,
            start: read_format_words(reader, u16::from_le_bytes)?,
        })
    }
}

fn read_format_words<const WIDTH: usize, T>(
    reader: &mut SliceBincodeReader<'_>,
    mut decode: impl FnMut([u8; WIDTH]) -> T,
) -> bincode::Result<Vec<T>> {
    Ok(reader
        .take_elements(WIDTH)?
        .chunks_exact(WIDTH)
        .map(|bytes| decode(bytes.try_into().unwrap()))
        .collect())
}

/// The exception dictionary built by `\hyphenation` (`tex.web` §923,
/// §934-939).
///
/// Keys are the lowercase character codes followed by the language byte.
/// Web2c replaced Knuth's ordered linear probing with a hash chain and
/// replaces a repeated exception; the observable decisions are those of a
/// map.  `hyph_count` still counts *every* scanned exception, duplicates
/// included, so the capacity error matches TeX's (`hyph_count=hyph_size`
/// before an insertion overflows even if the word is already present).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Exceptions {
    pub words: std::collections::BTreeMap<Vec<u8>, Vec<u8>>,
    /// `hyph_count` (§923).
    pub count: usize,
}

impl Exceptions {
    fn new() -> Exceptions {
        Exceptions::default()
    }

    fn lookup(&self, key: &[u8]) -> Option<&Vec<u8>> {
        self.words.get(key)
    }

    fn insert(&mut self, key: Vec<u8>, positions: Vec<u8>) -> Result<(), HyphOverflow> {
        if self.count == HYPH_SIZE {
            return Err(HyphOverflow {
                what: "exception dictionary",
                size: HYPH_SIZE as i32,
            });
        }
        self.count += 1;
        self.words.insert(key, positions);
        Ok(())
    }
}

/// All hyphenation state (`tex.web` §922-966).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct HyphState {
    pub build: LinkedTrie,
    pub ops: OpTables,
    pub packed: PackedTrie,
    /// `hyph_start`: root of the packed trie for hyphenation codes.
    pub hyph_start: u32,
    pub exceptions: Exceptions,
    /// `cur_lang` (§935: set from `\language`, clamped to 0..255).
    pub cur_lang: u8,
}

impl HyphState {
    pub fn new() -> HyphState {
        HyphState {
            build: LinkedTrie::new(),
            ops: OpTables::new(),
            packed: PackedTrie::new(),
            hyph_start: 0,
            exceptions: Exceptions::new(),
            cur_lang: 0,
        }
    }

    /// Decode the schema-33 hyphenation tables from the checked input slice.
    /// The structural snapshot continues to use the generic Serde codec.
    pub(crate) fn read_format(reader: &mut SliceBincodeReader<'_>) -> bincode::Result<Self> {
        Ok(Self {
            build: LinkedTrie::read_format(reader)?,
            ops: OpTables::read_format(reader)?,
            packed: PackedTrie::read_format(reader)?,
            hyph_start: reader.deserialize()?,
            exceptions: reader.deserialize()?,
            cur_lang: reader.deserialize()?,
        })
    }

    pub fn set_cur_lang(&mut self, language: i32) {
        self.cur_lang = if language <= 0 || language > 255 {
            0
        } else {
            language as u8
        };
    }

    // -----------------------------------------------------------------
    // Opcode table (§929-933).
    // -----------------------------------------------------------------

    fn new_trie_op(&mut self, d: u8, n: u8, v: u16) -> Result<u16, HyphOverflow> {
        let lang = self.cur_lang as i32;
        let mut h = (n as i64 + 313 * d as i64 + 361 * v as i64 + 1009 * lang as i64).abs()
            % (2 * TRIE_OP_SIZE as i64)
            - TRIE_OP_SIZE as i64;
        loop {
            let idx = (h + TRIE_OP_SIZE as i64) as usize;
            let l = self.build.op_hash[idx] as usize;
            if l == 0 {
                if self.build.op_ptr == TRIE_OP_SIZE {
                    return Err(HyphOverflow {
                        what: "pattern memory ops",
                        size: TRIE_OP_SIZE as i32,
                    });
                }
                let u = self.build.used[self.cur_lang as usize];
                if u == MAX_TRIE_OP {
                    return Err(HyphOverflow {
                        what: "pattern memory ops per language",
                        size: (MAX_TRIE_OP - MIN_TRIE_OP) as i32,
                    });
                }
                self.build.op_ptr += 1;
                let p = self.build.op_ptr;
                let u = u + 1;
                self.build.used[self.cur_lang as usize] = u;
                self.ops.distance[p] = d;
                self.ops.num[p] = n;
                self.ops.next[p] = v;
                self.build.op_lang[p] = self.cur_lang;
                self.build.op_val[p] = u;
                self.build.op_hash[idx] = p as u16;
                return Ok(u);
            }
            if self.ops.distance[l] == d
                && self.ops.num[l] == n
                && self.ops.next[l] == v
                && self.build.op_lang[l] == self.cur_lang
            {
                return Ok(self.build.op_val[l]);
            }
            h = if h > -(TRIE_OP_SIZE as i64) {
                h - 1
            } else {
                TRIE_OP_SIZE as i64
            };
        }
    }

    /// §933: reorder the op translations into language-major order.
    fn sort_ops(&mut self) {
        self.ops.start[0] = 0;
        for j in 1..=255 {
            self.ops.start[j] = self.ops.start[j - 1] + self.build.used[j - 1];
        }
        let ptr = self.build.op_ptr;
        for j in 1..=ptr {
            let dest = self.ops.start[self.build.op_lang[j] as usize] + self.build.op_val[j];
            self.build.op_hash[j] = dest;
        }
        for j in 1..=ptr {
            while self.build.op_hash[j] as usize > j {
                let k = self.build.op_hash[j] as usize;
                self.ops.distance.swap(j, k);
                self.ops.num.swap(j, k);
                self.ops.next.swap(j, k);
                let t = self.build.op_hash[k];
                self.build.op_hash[j] = t;
                self.build.op_hash[k] = k as u16;
            }
        }
    }

    // -----------------------------------------------------------------
    // Linked trie (§944-951).
    // -----------------------------------------------------------------

    fn insert_new_node(
        &mut self,
        q: u32,
        p: u32,
        c: u8,
        first_child: bool,
    ) -> Result<u32, HyphOverflow> {
        let ptr = self.build.l.len() - 1;
        if ptr == TRIE_SIZE {
            return Err(pattern_memory());
        }
        let id = ptr as u32 + 1;
        self.build.c.push(c);
        self.build.o.push(MIN_TRIE_OP);
        self.build.l.push(0);
        self.build.r.push(p);
        if first_child {
            self.build.l[q as usize] = id;
        } else {
            self.build.r[q as usize] = id;
        }
        Ok(id)
    }

    /// §951: compute the opcode and insert one pattern into the linked trie.
    fn insert_pattern(&mut self, chars: &[u8], levels: &[u8]) -> Result<bool, HyphOverflow> {
        let k = chars.len();
        debug_assert_eq!(levels.len(), k + 1);
        let mut levels = levels.to_vec();
        if chars[0] == 0 {
            levels[0] = 0;
        }
        if chars[k - 1] == 0 {
            levels[k] = 0;
        }
        let mut v = MIN_TRIE_OP;
        let mut l = k;
        loop {
            if levels[l] != 0 {
                v = self.new_trie_op((k - l) as u8, levels[l], v)?;
            }
            if l > 0 {
                l -= 1;
            } else {
                break;
            }
        }

        // `hc[0]=cur_lang`, then the pattern characters.
        let mut q = 0u32;
        for i in 0..=k {
            let c = if i == 0 { self.cur_lang } else { chars[i - 1] };
            let mut p = self.build.l[q as usize];
            let mut first_child = true;
            while p > 0 && c > self.build.c[p as usize] {
                q = p;
                p = self.build.r[q as usize];
                first_child = false;
            }
            if p == 0 || c < self.build.c[p as usize] {
                p = self.insert_new_node(q, p, c, first_child)?;
            }
            q = p;
        }
        let duplicate = self.build.o[q as usize] != MIN_TRIE_OP;
        self.build.o[q as usize] = v;
        Ok(duplicate)
    }

    /// e-TeX §43.960: save the current `lc_code` values with the patterns.
    fn store_hyph_codes(&mut self, lc: impl Fn(u8) -> i32) -> Result<(), HyphOverflow> {
        let c = self.cur_lang;
        let mut q = 0u32;
        let mut p = self.build.r[0];
        loop {
            if p == 0 || c <= self.build.c[p as usize] {
                break;
            }
            q = p;
            p = self.build.r[q as usize];
        }
        if p == 0 || c < self.build.c[p as usize] {
            p = self.insert_new_node(q, p, c, false)?;
        }
        q = p;

        let mut p = self.build.l[q as usize];
        let mut first_child = true;
        for code in 0..=255u16 {
            let value = lc(code as u8);
            if value > 0 || (code == 255 && first_child) {
                if p == 0 {
                    p = self.insert_new_node(q, p, code as u8, first_child)?;
                } else {
                    self.build.c[p as usize] = code as u8;
                }
                self.build.o[p as usize] = value as u16;
                q = p;
                p = self.build.r[q as usize];
                first_child = false;
            }
        }
        if first_child {
            self.build.l[q as usize] = 0;
        } else {
            self.build.r[q as usize] = 0;
        }
        Ok(())
    }

    // -----------------------------------------------------------------
    // Compression and packing (§952-962).
    // -----------------------------------------------------------------

    fn trie_node(&mut self, p: u32) -> u32 {
        let (c, o, l, r) = self.build.node(p);
        let mut h = (c as i64 + 1009 * o as i64 + 2718 * l as i64 + 3142 * r as i64).abs()
            % TRIE_SIZE as i64;
        loop {
            let q = self.build.hash.get(&(h as u32)).copied().unwrap_or(0);
            if q == 0 {
                self.build.hash.insert(h as u32, p);
                return p;
            }
            let (qc, qo, ql, qr) = self.build.node(q);
            if qc == c && qo == o && ql == l && qr == r {
                return q;
            }
            h = if h > 0 { h - 1 } else { TRIE_SIZE as i64 - 1 };
        }
    }

    fn compress_trie(&mut self, p: u32) -> u32 {
        if p == 0 {
            return 0;
        }
        let l = self.compress_trie(self.build.l[p as usize]);
        self.build.l[p as usize] = l;
        let r = self.compress_trie(self.build.r[p as usize]);
        self.build.r[p as usize] = r;
        self.trie_node(p)
    }

    /// §955: pack one family at the smallest hole that fits.
    fn first_fit(&mut self, p: u32) -> Result<(), HyphOverflow> {
        let c = self.build.c[p as usize] as u32;
        let mut z = self.build.min[c as usize];
        loop {
            let h = z - c;
            if self.build.max < h + 256 {
                if TRIE_SIZE as u32 <= h + 256 {
                    return Err(pattern_memory());
                }
                while self.build.max < h + 256 {
                    self.build.max += 1;
                    let m = self.build.max as usize;
                    while self.build.taken.len() <= m {
                        self.build.taken.push(false);
                    }
                    while self.build.back.len() <= m {
                        self.build.back.push(0);
                    }
                    while self.packed.link.len() <= m {
                        self.packed.link.push(0);
                        self.packed.ch.push(0);
                        self.packed.op.push(0);
                    }
                    self.build.taken[m] = false;
                    self.packed.link[m] = self.build.max + 1;
                    self.build.back[m] = self.build.max - 1;
                }
            }
            if self.build.taken[h as usize] {
                z = self.packed.link[z as usize];
                continue;
            }
            let mut q = self.build.r[p as usize];
            let mut fits = true;
            while q > 0 {
                let slot = h + self.build.c[q as usize] as u32;
                if self.packed.link[slot as usize] == 0 {
                    fits = false;
                    break;
                }
                q = self.build.r[q as usize];
            }
            if !fits {
                z = self.packed.link[z as usize];
                continue;
            }

            // §955: pack the family into `trie` relative to `h`.
            self.build.taken[h as usize] = true;
            self.build.hash.insert(p, h);
            let mut q = p;
            loop {
                let z = h + self.build.c[q as usize] as u32;
                let l = self.build.back[z as usize];
                let r = self.packed.link[z as usize];
                self.build.back[r as usize] = l;
                self.packed.link[l as usize] = r;
                self.packed.link[z as usize] = 0;
                if l < 256 {
                    let ll = if z < 256 { z } else { 256 };
                    let mut l = l;
                    while l < ll {
                        self.build.min[l as usize] = r;
                        l += 1;
                    }
                }
                q = self.build.r[q as usize];
                if q == 0 {
                    break;
                }
            }
            return Ok(());
        }
    }

    fn trie_pack(&mut self, p: u32) -> Result<(), HyphOverflow> {
        let mut p = p;
        loop {
            let q = self.build.l[p as usize];
            if q > 0 && self.build.hash.get(&q).copied().unwrap_or(0) == 0 {
                self.first_fit(q)?;
                self.trie_pack(q)?;
            }
            p = self.build.r[p as usize];
            if p == 0 {
                break;
            }
        }
        Ok(())
    }

    fn trie_fix(&mut self, p: u32) {
        let z = *self.build.hash.get(&p).unwrap_or(&0);
        let mut p = p;
        loop {
            let q = self.build.l[p as usize];
            let c = self.build.c[p as usize];
            let idx = (z + c as u32) as usize;
            self.packed.link[idx] = *self.build.hash.get(&q).unwrap_or(&0);
            self.packed.ch[idx] = c;
            self.packed.op[idx] = self.build.o[p as usize];
            if q > 0 {
                self.trie_fix(q);
            }
            p = self.build.r[p as usize];
            if p == 0 {
                break;
            }
        }
    }

    /// §958-962: identify equivalent subtries, pack and move the data.
    pub fn init_trie(&mut self) -> Result<(), HyphOverflow> {
        if !self.build.not_ready {
            return Ok(());
        }
        self.sort_ops();

        self.build.hash.clear();
        let hyph_root = self.compress_trie(self.build.r[0]);
        self.build.r[0] = hyph_root;
        let trie_root = self.compress_trie(self.build.l[0]);
        self.build.l[0] = trie_root;

        self.build.hash.clear();
        for p in 0..256 {
            self.build.min[p] = p as u32 + 1;
        }
        self.packed.link[0] = 1;
        self.build.max = 0;

        if trie_root != 0 {
            self.first_fit(trie_root)?;
            self.trie_pack(trie_root)?;
        }
        if hyph_root != 0 {
            // §966: avoid taking location 1, which distinguishes the
            // hyphenation codes from the patterns.
            if trie_root == 0 {
                for p in 0..256 {
                    self.build.min[p] = p as u32 + 2;
                }
            }
            self.first_fit(hyph_root)?;
            self.trie_pack(hyph_root)?;
            self.hyph_start = *self.build.hash.get(&hyph_root).unwrap_or(&0);
        }

        self.move_data();
        self.build.not_ready = false;
        Ok(())
    }

    fn move_data(&mut self) {
        if self.build.max == 0 {
            for r in 0..=256 {
                self.packed.link[r] = 0;
                self.packed.ch[r] = 0;
                self.packed.op[r] = 0;
            }
            self.packed.max = 256;
        } else {
            let hyph_root = self.build.r[0];
            if hyph_root > 0 {
                self.trie_fix(hyph_root);
            }
            let trie_root = self.build.l[0];
            if trie_root > 0 {
                self.trie_fix(trie_root);
            }

            let mut r = 0u32;
            loop {
                let s = self.packed.link[r as usize];
                self.packed.link[r as usize] = 0;
                self.packed.ch[r as usize] = 0;
                self.packed.op[r as usize] = 0;
                r = s;
                if r > self.build.max {
                    break;
                }
            }
            self.packed.max = self.build.max;
        }
        self.packed.ch[0] = b'?';
    }

    // -----------------------------------------------------------------
    // Lookup (§923-928, etex.ch §53.1362).
    // -----------------------------------------------------------------

    /// `set_hyph_index`: root of the saved hyphenation codes for `lang`.
    pub fn hyph_index(&self, lang: u8) -> Option<u32> {
        if self.build.not_ready {
            return None;
        }
        let idx = self.hyph_start as usize + lang as usize;
        if idx >= self.packed.ch.len() || self.packed.ch[idx] != lang {
            None
        } else {
            Some(self.packed.link[idx])
        }
    }

    /// `set_lc_code`: the hyphenation code for `c` in the current language.
    /// `lc` supplies the ordinary `\lccode` value when no codes were saved.
    pub fn lc_code(&self, c: u8, lang: u8, lc: impl Fn(u8) -> i32) -> u8 {
        match self.hyph_index(lang) {
            None => lc(c) as u8,
            Some(index) => {
                let idx = index as usize + c as usize;
                if idx >= self.packed.ch.len() || self.packed.ch[idx] != c {
                    0
                } else {
                    self.packed.op[idx] as u8
                }
            }
        }
    }

    fn apply_op(&self, op: u16, l: usize, lang: u8, hyf: &mut [u8]) {
        let mut v = op as usize + self.ops.start[lang as usize] as usize;
        loop {
            let i = l as isize - self.ops.distance[v] as isize;
            if i >= 0 {
                let i = i as usize;
                if i < hyf.len() && self.ops.num[v] > hyf[i] {
                    hyf[i] = self.ops.num[v];
                }
            }
            v = self.ops.next[v] as usize;
            if v == 0 {
                break;
            }
        }
    }

    /// §923: find hyphen locations for `word` (already hyphenation codes).
    ///
    /// Returns `hyf[0..=word.len()]`; an odd `hyf[j]` means a discretionary
    /// hyphen between `word[j-1]` and `word[j]` (1-based, as in TeX).
    pub fn hyphenate(&self, word: &[u8], lang: u8, l_hyf: u8, r_hyf: u8) -> Vec<u8> {
        let mut hyf = vec![0u8; word.len() + 1];
        self.hyphenate_into(word, lang, l_hyf, r_hyf, &mut hyf);
        hyf
    }

    pub(crate) fn hyphenate_into(
        &self,
        word: &[u8],
        lang: u8,
        l_hyf: u8,
        r_hyf: u8,
        hyf: &mut [u8],
    ) {
        let hn = word.len();
        let hyf = &mut hyf[..=hn];
        hyf.fill(0);

        // §923: the exception table is consulted first, with the language
        // byte appended to the word.
        let found = if self.exceptions.words.is_empty() {
            None
        } else if hn < 65 {
            let mut key = [0u8; 65];
            key[..hn].copy_from_slice(word);
            key[hn] = lang;
            self.exceptions.lookup(&key[..=hn])
        } else {
            let mut key = Vec::with_capacity(hn + 1);
            key.extend_from_slice(word);
            key.push(lang);
            self.exceptions.lookup(&key)
        };
        if let Some(list) = found {
            for &pos in list {
                if (pos as usize) <= hn {
                    hyf[pos as usize] = 1;
                }
            }
        } else {
            // §925: no patterns for this language.
            let root = lang as usize + 1;
            let ch = self.packed.ch.as_slice();
            let op = self.packed.op.as_slice();
            let link = self.packed.link.as_slice();
            let trie_len = link.len().min(ch.len()).min(op.len());
            if root < trie_len && ch[root] == lang {
                let mut stack_hc = [0u16; 67];
                let mut vec_hc;
                let hc: &mut [u16] = if hn <= 64 {
                    &mut stack_hc[..hn + 3]
                } else {
                    vec_hc = vec![0u16; hn + 3];
                    &mut vec_hc
                };
                hc[0] = 0;
                for (i, &b) in word.iter().enumerate() {
                    hc[i + 1] = b as u16;
                }
                hc[hn + 1] = 0;
                hc[hn + 2] = 256;
                let root_link = link[root] as usize;
                let r = r_hyf as usize;
                let mut j = 0usize;
                while j + r <= hn + 1 {
                    let mut z = root_link + hc[j] as usize;
                    let mut l = j;
                    loop {
                        let (c, o, next_link) = if z < trie_len {
                            (ch[z], op[z], link[z])
                        } else {
                            (255, 0, 0)
                        };
                        if c as u16 != hc[l] {
                            break;
                        }
                        if o != 0 {
                            self.apply_op(o, l, lang, hyf);
                        }
                        l += 1;
                        z = next_link as usize + hc[l] as usize;
                    }
                    j += 1;
                }
            }
        }

        // §923: `found:` clears the fragments that are too short.
        for slot in hyf.iter_mut().take((l_hyf as usize).min(hn + 1)) {
            *slot = 0;
        }
        for j in 0..r_hyf as usize {
            if j <= hn {
                hyf[hn - j] = 0;
            }
        }
    }

    /// Convenience for callers that want the positions, not the raw table.
    pub fn hyphenate_positions(&self, word: &[u8], lang: u8, l_hyf: u8, r_hyf: u8) -> Vec<usize> {
        self.hyphenate(word, lang, l_hyf, r_hyf)
            .iter()
            .enumerate()
            .filter(|&(_, &v)| v % 2 == 1)
            .map(|(i, _)| i)
            .collect()
    }
}

/// `tex.web` §900: `norm_min`.
pub fn norm_min(h: i32) -> u8 {
    if h <= 0 {
        1
    } else if h >= 63 {
        63
    } else {
        h as u8
    }
}

impl Vm {
    /// §934: `new_hyph_exceptions`, the `\hyphenation` primitive.
    fn new_hyph_exceptions(&mut self) {
        self.scan_left_brace();
        let language = self.eqtb.int_par(LANGUAGE_CODE);
        self.hyph.set_cur_lang(language);
        let mut n = 0usize;
        let mut hc = [0u8; 65];
        let mut positions: Vec<u8> = Vec::new();
        loop {
            self.get_x_token();
            if self.done {
                return;
            }
            let mut append = false;
            match self.cur_cmd {
                LETTER | OTHER_CHAR | CHAR_GIVEN => append = true,
                CHAR_NUM => {
                    self.scan_char_num();
                    self.cur_chr = self.cur_val.int();
                    self.cur_cmd = CHAR_GIVEN;
                    append = true;
                }
                SPACER | RIGHT_BRACE => {
                    if n > 1 {
                        let mut key = Vec::with_capacity(n + 1);
                        key.extend_from_slice(&hc[1..=n]);
                        key.push(self.hyph.cur_lang);
                        let p = std::mem::take(&mut positions);
                        if let Err(e) = self.hyph.exceptions.insert(key, p) {
                            self.overflow(e.what, e.size);
                            return;
                        }
                    }
                    if self.cur_cmd == RIGHT_BRACE {
                        return;
                    }
                    n = 0;
                    positions.clear();
                }
                _ => {
                    self.print_err("Improper ");
                    self.print_esc("hyphenation");
                    self.print_str(" will be flushed");
                    self.help(&[
                        "Hyphenation exceptions must contain only letters",
                        "and hyphens. But continue; I'll forgive and forget.",
                    ]);
                    self.error();
                }
            }
            if append {
                if self.cur_chr == b'-' as i32 {
                    if n < 63 {
                        positions.push(n as u8);
                    }
                } else {
                    let lc = self.hyph_lc_code(self.cur_chr as u8);
                    if lc == 0 {
                        self.print_err("Not a letter");
                        self.help(&[
                            "Letters in \\hyphenation words must have \\lccode>0.",
                            "Proceed; I'll ignore the character I just read.",
                        ]);
                        self.error();
                    } else if n < 63 {
                        n += 1;
                        hc[n] = lc;
                    }
                }
            }
        }
    }

    /// §934-951: `new_patterns`, the `\patterns` primitive.
    fn new_patterns(&mut self) {
        if !self.hyph.build.not_ready {
            self.print_err("Too late for ");
            self.print_esc("patterns");
            self.help(&["All patterns must be given before typesetting begins."]);
            self.error();
            let _ = self.scan_toks(false, false);
            return;
        }
        let language = self.eqtb.int_par(LANGUAGE_CODE);
        self.hyph.set_cur_lang(language);
        self.scan_left_brace();
        let mut k = 0usize;
        let mut hc = [0u8; 65];
        let mut hyf = [0u8; 65];
        let mut digit_sensed = false;
        loop {
            self.get_x_token();
            if self.done {
                return;
            }
            match self.cur_cmd {
                LETTER | OTHER_CHAR => {
                    let mut c = self.cur_chr;
                    if digit_sensed || c < b'0' as i32 || c > b'9' as i32 {
                        if c == b'.' as i32 {
                            c = 0;
                        } else {
                            c = self.hyph_lc_code(c as u8) as i32;
                            if c == 0 {
                                self.print_err("Nonletter");
                                self.help(&["(See Appendix H.)"]);
                                self.error();
                            }
                        }
                        if k < 63 {
                            k += 1;
                            hc[k] = c as u8;
                            hyf[k] = 0;
                            digit_sensed = false;
                        }
                    } else if k < 63 {
                        hyf[k] = (c - b'0' as i32) as u8;
                        digit_sensed = true;
                    }
                }
                SPACER | RIGHT_BRACE => {
                    if k > 0 {
                        match self.hyph.insert_pattern(&hc[1..=k], &hyf[..=k]) {
                            Ok(true) => {
                                self.print_err("Duplicate pattern");
                                self.help(&["(See Appendix H.)"]);
                                self.error();
                            }
                            Ok(false) => {}
                            Err(e) => {
                                self.overflow(e.what, e.size);
                                return;
                            }
                        }
                    }
                    if self.cur_cmd == RIGHT_BRACE {
                        break;
                    }
                    k = 0;
                    hyf[0] = 0;
                    digit_sensed = false;
                }
                _ => {
                    self.print_err("Bad ");
                    self.print_esc("patterns");
                    self.help(&["(See Appendix H.)"]);
                    self.error();
                }
            }
        }
        if self.eqtb.int_par(SAVING_HYPH_CODES_CODE) > 0 {
            let codes: Vec<i32> = (0..256).map(|c| self.eqtb.lc_code(c as u8)).collect();
            let lc = |c: u8| codes[c as usize];
            if let Err(e) = self.hyph.store_hyph_codes(lc) {
                self.overflow(e.what, e.size);
            }
        }
    }

    /// e-TeX `set_lc_code`: ordinary `\lccode`, or the saved pattern codes.
    pub(crate) fn hyph_lc_code(&self, c: u8) -> u8 {
        if self.hyph.build.not_ready {
            return self.eqtb.lc_code(c) as u8;
        }
        self.hyph
            .lc_code(c, self.hyph.cur_lang, |x| self.eqtb.lc_code(x))
    }

    /// Pack the linked trie (`init_trie`), reporting capacity errors.
    pub fn ensure_trie(&mut self) {
        if self.hyph.build.not_ready {
            if let Err(e) = self.hyph.init_trie() {
                self.overflow(e.what, e.size);
            }
        }
    }

    /// Hyphenate a word given as hyphenation codes (the pure entry point for
    /// the future line breaker).
    pub fn hyphenate_codes(&mut self, word: &[u8], lang: u8) -> Vec<u8> {
        self.ensure_trie();
        let l_hyf = norm_min(self.eqtb.int_par(LEFT_HYPHEN_MIN_CODE));
        let r_hyf = norm_min(self.eqtb.int_par(RIGHT_HYPHEN_MIN_CODE));
        self.hyph.hyphenate(word, lang, l_hyf, r_hyf)
    }

    /// Hyphenate a word of bytes, mapping them through `set_lc_code`.
    pub fn hyphenate_word(&mut self, word: &[u8]) -> Vec<u8> {
        let lang = match self.eqtb.int_par(LANGUAGE_CODE) {
            l if l <= 0 || l > 255 => 0,
            l => l as u8,
        };
        let codes: Vec<u8> = word.iter().map(|&c| self.hyph_lc_code(c)).collect();
        self.hyphenate_codes(&codes, lang)
    }
}

/// Register the hyphenation primitives and the `HYPH_DATA` handler.
pub fn register(r: &mut Registry) {
    r.assign_handler(HYPH_DATA, Vm::assign_hyph_data);
    r.primitive("patterns", HYPH_DATA, 1);
    r.primitive("hyphenation", HYPH_DATA, 0);
    // `savinghyphcodes` is one of the e-TeX integer parameters registered
    // centrally from `eqtb::INT_PARAM_NAMES` (track A's canonical table).
}

impl Vm {
    fn assign_hyph_data(&mut self, _a: i32, _global: bool) {
        if self.cur_chr == 0 {
            self.new_hyph_exceptions();
        } else if self.ini {
            self.new_patterns();
        } else {
            // §960: patterns may only be read by INITEX.  Discard the
            // brace group so scanning can continue.
            self.print_err("Patterns can be loaded only by INITEX");
            self.help(&[]);
            self.error();
            loop {
                self.get_token();
                if self.done || self.cur_cmd == RIGHT_BRACE {
                    return;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with(patterns: &[(&[u8], &[u8])]) -> HyphState {
        let mut state = HyphState::new();
        state.cur_lang = 0;
        for (chars, levels) in patterns {
            state.insert_pattern(chars, levels).unwrap();
        }
        state.init_trie().unwrap();
        state
    }

    #[test]
    fn bulk_format_decode_matches_serde_for_linked_and_packed_tries() {
        let mut state = HyphState::new();
        state.insert_pattern(b"abc", &[0, 0, 1, 0]).unwrap();
        state.exceptions.insert(b"abcd\0".to_vec(), vec![2]).unwrap();
        for packed in [false, true] {
            if packed {
                state.init_trie().unwrap();
            }
            let bytes = bincode::serialize(&state).unwrap();
            let decoded = HyphState::read_format(&mut SliceBincodeReader::new(&bytes)).unwrap();
            assert_eq!(bincode::serialize(&decoded).unwrap(), bytes);
            let truncated = &bytes[..bytes.len() / 2];
            assert!(HyphState::read_format(&mut SliceBincodeReader::new(truncated)).is_err());
        }
    }

    #[test]
    fn bulk_format_decode_rejects_overflowing_word_count_and_invalid_bool() {
        let state = state_with(&[(b"abc", &[0, 0, 1, 0])]);
        let bytes = bincode::serialize(&state).unwrap();
        let words_len_offset = bincode::serialized_size(&state.build.c).unwrap() as usize;
        let mut invalid_len = bytes.clone();
        invalid_len[words_len_offset..words_len_offset + 8].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(HyphState::read_format(&mut SliceBincodeReader::new(&invalid_len)).is_err());

        // Find the last stored `taken` flag from the serialized fields
        // following the vector in the schema.
        let linked_len = bincode::serialized_size(&state.build).unwrap() as usize;
        let after_taken = bincode::serialized_size(&(
            &state.build.back,
            &state.build.min,
            state.build.max,
            state.build.not_ready,
        ))
        .unwrap() as usize;
        let mut invalid_flag = bytes;
        invalid_flag[linked_len - after_taken - 1] = 2;
        let error = HyphState::read_format(&mut SliceBincodeReader::new(&invalid_flag)).unwrap_err();
        assert!(matches!(*error, bincode::ErrorKind::InvalidBoolEncoding(2)));
    }

    #[test]
    fn simple_pattern_inserts_a_hyphen() {
        // `\patterns{ab1c}`: ab-c.
        let state = state_with(&[(b"abc", &[0, 0, 1, 0])]);
        assert_eq!(state.hyphenate_positions(b"abc", 0, 1, 1), vec![2]);
        assert_eq!(state.hyphenate_positions(b"xabcx", 0, 1, 1), vec![3]);
        // \lefthyphenmin=3 suppresses the break after two letters.
        assert!(state.hyphenate_positions(b"abc", 0, 3, 1).is_empty());
    }

    #[test]
    fn exception_wins_and_margins_apply() {
        let mut state = HyphState::new();
        state.cur_lang = 0;
        let mut key = b"abc".to_vec();
        key.push(0);
        state.exceptions.insert(key, vec![2]).unwrap();
        state.init_trie().unwrap();
        assert_eq!(state.hyphenate_positions(b"abc", 0, 1, 1), vec![2]);
        // The found: path clears the left/right fragments just like §923.
        assert!(state.hyphenate_positions(b"abc", 0, 3, 1).is_empty());
        assert!(state.hyphenate_positions(b"abc", 0, 1, 2).is_empty());
    }

    #[test]
    fn vm_scans_patterns_and_hyphenates() {
        use crate::cmd::{BATCH_MODE, HYPH_DATA, OTHER_CHAR};
        use crate::ids::TokenList;
        use crate::token::Token;
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.ini = true;
        let list = TokenList::new(vec![
            Token::left_brace(),
            Token::letter(b'a'),
            Token::letter(b'b'),
            Token::char(OTHER_CHAR, b'1'),
            Token::letter(b'c'),
            Token::right_brace(),
        ]);
        vm.begin_token_list(list, crate::INSERTED);
        vm.cur_cmd = HYPH_DATA;
        vm.cur_chr = 1;
        vm.assign_hyph_data(0, false);
        vm.ensure_trie();
        assert_eq!(vm.hyphenate_codes(b"abc", 0)[2], 1);
        assert_eq!(vm.hyphenate_codes(b"abc", 0)[1], 0);
    }

    #[test]
    fn patterns_after_trie_init_are_too_late() {
        use crate::cmd::{BATCH_MODE, HYPH_DATA, OTHER_CHAR};
        use crate::ids::TokenList;
        use crate::token::Token;
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.history = crate::cmd::SPOTLESS;
        // Simulate a format that already packed its trie.
        vm.hyph.build.not_ready = false;
        let list = TokenList::new(vec![
            Token::left_brace(),
            Token::letter(b'a'),
            Token::char(OTHER_CHAR, b'1'),
            Token::letter(b'b'),
            Token::right_brace(),
        ]);
        vm.begin_token_list(list, crate::INSERTED);
        vm.cur_cmd = HYPH_DATA;
        vm.cur_chr = 1;
        vm.assign_hyph_data(0, false);
        assert_eq!(vm.history, crate::cmd::ERROR_MESSAGE_ISSUED);
        // The argument was scanned and flushed; no pattern was entered.
        assert_eq!(vm.hyph.build.l[0], 0);
    }

    #[test]
    fn duplicate_pattern_is_reported() {
        let mut state = HyphState::new();
        state.cur_lang = 0;
        assert!(!state.insert_pattern(b"abc", &[0, 0, 1, 0]).unwrap());
        assert!(state.insert_pattern(b"abc", &[0, 0, 2, 0]).unwrap());
    }

    #[test]
    fn saved_hyph_codes_override_lccode() {
        let mut state = HyphState::new();
        state.cur_lang = 0;
        state.insert_pattern(b"abc", &[0, 0, 1, 0]).unwrap();
        state
            .store_hyph_codes(|c| {
                if c == b'A' {
                    b'a' as i32
                } else if c.is_ascii_lowercase() {
                    c as i32
                } else {
                    0
                }
            })
            .unwrap();
        state.init_trie().unwrap();
        assert_eq!(state.lc_code(b'A', 0, |_| 0), b'a');
        assert_eq!(state.lc_code(b'Z', 0, |_| 0), 0);
        // Without saved codes the ordinary \lccode is used.
        assert_eq!(HyphState::new().lc_code(b'Z', 0, |_| 90), 90);
    }

    #[test]
    fn duplicate_exceptions_count_against_hyph_size() {
        // tex.web §939 counts every scanned exception, so repeating one
        // word still fills the dictionary.
        let mut state = HyphState::new();
        let key = vec![b'a', b'b', 0];
        for _ in 0..HYPH_SIZE {
            state.exceptions.insert(key.clone(), vec![1]).unwrap();
        }
        assert_eq!(state.exceptions.words.len(), 1);
        assert_eq!(state.exceptions.count, HYPH_SIZE);
        assert!(state.exceptions.insert(key, vec![2]).is_err());
    }

    fn feed(vm: &mut Vm, cmd: u16, chr: i32, list: crate::ids::TokenList) {
        vm.begin_token_list(list, crate::INSERTED);
        vm.cur_cmd = cmd;
        vm.cur_chr = chr;
        vm.assign_hyph_data(0, false);
    }

    fn feed_patterns(vm: &mut Vm, body: &str) {
        use crate::cmd::HYPH_DATA;
        vm.ini = true; // §960: patterns are INITEX-only
        feed(vm, HYPH_DATA, 1, pattern_tokens(body));
    }

    fn feed_exception(vm: &mut Vm, body: &str) {
        use crate::cmd::HYPH_DATA;
        feed(vm, HYPH_DATA, 0, exception_tokens(body));
    }

    #[test]
    fn patterns_are_selected_by_language() {
        use crate::cmd::BATCH_MODE;
        use crate::eqtb::{LANGUAGE_CODE, LEFT_HYPHEN_MIN_CODE, RIGHT_HYPHEN_MIN_CODE};

        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.history = crate::cmd::SPOTLESS;
        vm.eqtb.set_int_par(LEFT_HYPHEN_MIN_CODE, 1);
        vm.eqtb.set_int_par(RIGHT_HYPHEN_MIN_CODE, 1);

        vm.eqtb.set_int_par(LANGUAGE_CODE, 0);
        feed_patterns(&mut vm, "ab1c");
        vm.eqtb.set_int_par(LANGUAGE_CODE, 1);
        feed_patterns(&mut vm, "xy1z");
        vm.ensure_trie();

        assert_eq!(vm.hyphenate_codes(b"abc", 0)[2], 1);
        assert_eq!(vm.hyphenate_codes(b"xyz", 1)[2], 1);
        // Language 0 has no patterns for xyz, language 1 none for abc.
        assert_eq!(vm.hyphenate_codes(b"xyz", 0)[2], 0);
        assert_eq!(vm.hyphenate_codes(b"abc", 1)[2], 0);
    }

    #[test]
    fn exceptions_are_keyed_by_language() {
        use crate::cmd::BATCH_MODE;
        use crate::eqtb::{LANGUAGE_CODE, LEFT_HYPHEN_MIN_CODE, RIGHT_HYPHEN_MIN_CODE};

        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.history = crate::cmd::SPOTLESS;
        vm.eqtb.set_int_par(LEFT_HYPHEN_MIN_CODE, 1);
        vm.eqtb.set_int_par(RIGHT_HYPHEN_MIN_CODE, 1);

        vm.eqtb.set_int_par(LANGUAGE_CODE, 0);
        feed_exception(&mut vm, "ab-cd");
        vm.eqtb.set_int_par(LANGUAGE_CODE, 1);
        feed_exception(&mut vm, "a-bcd");
        vm.ensure_trie();

        assert_eq!(vm.hyphenate_codes(b"abcd", 0)[2], 1);
        assert_eq!(vm.hyphenate_codes(b"abcd", 0)[1], 0);
        assert_eq!(vm.hyphenate_codes(b"abcd", 1)[1], 1);
        assert_eq!(vm.hyphenate_codes(b"abcd", 1)[2], 0);
    }

    #[test]
    fn savinghyphcodes_controls_hyphenation_letters() {
        use crate::cmd::{BATCH_MODE, ERROR_MESSAGE_ISSUED, HYPH_DATA};
        use crate::eqtb::{CodeKind, SAVING_HYPH_CODES_CODE};
        use crate::ids::TokenList;
        use crate::token::Token;

        // \savinghyphcodes=1: \hyphenation uses the \lccode values saved
        // with the patterns, not the current ones.
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.history = crate::cmd::SPOTLESS;
        vm.eqtb.set_int_par(SAVING_HYPH_CODES_CODE, 1);
        vm.eqtb.set_code(CodeKind::Lc, b'A', 0);
        feed_patterns(&mut vm, "ab1c");
        vm.ensure_trie();
        vm.eqtb.set_code(CodeKind::Lc, b'A', b'a' as i32);
        vm.history = crate::cmd::SPOTLESS;
        feed(
            &mut vm,
            HYPH_DATA,
            0,
            TokenList::new(vec![
                Token::left_brace(),
                Token::letter(b'A'),
                Token::letter(b'x'),
                Token::right_brace(),
            ]),
        );
        assert_eq!(vm.history, ERROR_MESSAGE_ISSUED);
        assert!(vm.hyph.exceptions.words.is_empty());

        // Without \savinghyphcodes the current \lccode is used.
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.history = crate::cmd::SPOTLESS;
        vm.eqtb.set_int_par(SAVING_HYPH_CODES_CODE, 0);
        vm.eqtb.set_code(CodeKind::Lc, b'A', 0);
        feed_patterns(&mut vm, "ab1c");
        vm.ensure_trie();
        vm.eqtb.set_code(CodeKind::Lc, b'A', b'a' as i32);
        vm.history = crate::cmd::SPOTLESS;
        feed(
            &mut vm,
            HYPH_DATA,
            0,
            TokenList::new(vec![
                Token::left_brace(),
                Token::letter(b'A'),
                Token::letter(b'x'),
                Token::right_brace(),
            ]),
        );
        assert_eq!(vm.history, crate::cmd::SPOTLESS);
        assert_eq!(vm.hyph.exceptions.words.len(), 1);
    }

    #[test]
    fn set_cur_lang_clamps_like_set_cur_lang() {
        // tex.web §934: language<=0 or >255 selects language 0.
        let mut state = HyphState::new();
        state.set_cur_lang(3);
        assert_eq!(state.cur_lang, 3);
        state.set_cur_lang(255);
        assert_eq!(state.cur_lang, 255);
        state.set_cur_lang(256);
        assert_eq!(state.cur_lang, 0);
        state.set_cur_lang(-1);
        assert_eq!(state.cur_lang, 0);
        // §900: norm_min clamps the fragment lengths to 1..=63.
        assert_eq!(norm_min(0), 1);
        assert_eq!(norm_min(-5), 1);
        assert_eq!(norm_min(1), 1);
        assert_eq!(norm_min(62), 62);
        assert_eq!(norm_min(63), 63);
        assert_eq!(norm_min(64), 63);
    }

    fn strip_comments(text: &str) -> String {
        text.lines()
            .map(|line| match line.find('%') {
                Some(i) => &line[..i],
                None => line,
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn brace_body<'a>(text: &'a str, command: &str) -> Option<&'a str> {
        let start = text.find(command)? + command.len();
        let open = text[start..].find('{')? + start;
        let mut depth = 0usize;
        for (i, b) in text[open..].bytes().enumerate() {
            match b {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(&text[open + 1..open + i]);
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn parse_pattern(text: &str) -> (Vec<u8>, Vec<u8>) {
        let mut chars = Vec::new();
        let mut levels = vec![0u8];
        for b in text.bytes() {
            if b.is_ascii_digit() {
                levels[chars.len()] = b - b'0';
            } else {
                let c = if b == b'.' { 0 } else { b.to_ascii_lowercase() };
                chars.push(c);
                levels.push(0);
            }
        }
        (chars, levels)
    }

    fn parse_exception(text: &str) -> (Vec<u8>, Vec<u8>) {
        let mut key = Vec::new();
        let mut positions = Vec::new();
        for b in text.bytes() {
            if b == b'-' {
                positions.push(key.len() as u8);
            } else if b.is_ascii_alphabetic() {
                key.push(b.to_ascii_lowercase());
            }
        }
        (key, positions)
    }

    fn load_english() -> Option<HyphState> {
        let (path, _) =
            crate::host::Host::find_file("hyph-en-us.tex", pdflatex_rs_kpse::Format::Tex)?;
        let text = String::from_utf8(crate::host::Host::read_file(&path)?).ok()?;
        let text = strip_comments(&text);
        let mut state = HyphState::new();
        state.cur_lang = 0;
        let patterns = brace_body(&text, "\\patterns")?;
        for word in patterns.split_whitespace() {
            let (chars, levels) = parse_pattern(word);
            if !chars.is_empty() {
                state.insert_pattern(&chars, &levels).unwrap();
            }
        }
        let exceptions = brace_body(&text, "\\hyphenation")?;
        for word in exceptions.split_whitespace() {
            let (mut key, positions) = parse_exception(word);
            if key.len() > 1 {
                key.push(0);
                state.exceptions.insert(key, positions).unwrap();
            }
        }
        state.init_trie().unwrap();
        Some(state)
    }

    #[test]
    fn english_patterns_match_pdftex() {
        if pdflatex_rs_kpse::default_selfdir().is_none() {
            return;
        }
        let started = crate::host::Host::now_parts();
        let Some(state) = load_english() else {
            return;
        };
        let now = crate::host::Host::now_parts();
        eprintln!(
            "loaded hyph-en-us patterns ({} trie cells, {} ops) in {}.{:06}s",
            state.packed.max,
            state.build.op_ptr,
            now.0 - started.0,
            (now.1 - started.1).rem_euclid(1_000_000)
        );
        // pdfTeX's own dump of this file reports these numbers
        // (`Hyphenation trie of length 7283 has 377 ops out of 35111`).
        assert_eq!(state.packed.max, 7283);
        assert_eq!(state.build.op_ptr, 377);
        let tsv = include_str!("../tests/hyphenation-en-us.tsv");
        let mut total = 0usize;
        let mut failures = Vec::new();
        for line in tsv.lines() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let mut fields = line.split('\t');
            let word = fields.next().unwrap();
            let _shown = fields.next().unwrap();
            let expected = fields.next().unwrap();
            let want: Vec<usize> = expected
                .split(',')
                .filter(|p| !p.is_empty())
                .map(|p| p.parse().unwrap())
                .collect();
            let got = state.hyphenate_positions(word.as_bytes(), 0, 2, 3);
            total += 1;
            if got != want {
                failures.push(format!("{word}: got {got:?}, want {want:?}"));
            }
        }
        assert_eq!(total, 200, "oracle TSV word count");
        assert!(
            failures.is_empty(),
            "{} of {total} words differ:\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    fn pattern_tokens(body: &str) -> crate::ids::TokenList {
        use crate::cmd::OTHER_CHAR;
        use crate::ids::TokenList;
        use crate::token::Token;
        let mut tokens = vec![Token::left_brace()];
        for word in body.split_whitespace() {
            for b in word.bytes() {
                if b.is_ascii_digit() || b == b'.' {
                    tokens.push(Token::char(OTHER_CHAR, b));
                } else {
                    tokens.push(Token::letter(b.to_ascii_lowercase()));
                }
            }
            tokens.push(Token::space());
        }
        tokens.push(Token::right_brace());
        TokenList::new(tokens)
    }

    fn exception_tokens(body: &str) -> crate::ids::TokenList {
        use crate::cmd::OTHER_CHAR;
        use crate::ids::TokenList;
        use crate::token::Token;
        let mut tokens = vec![Token::left_brace()];
        for word in body.split_whitespace() {
            for b in word.bytes() {
                if b == b'-' {
                    tokens.push(Token::char(OTHER_CHAR, b));
                } else {
                    tokens.push(Token::letter(b.to_ascii_lowercase()));
                }
            }
            tokens.push(Token::space());
        }
        tokens.push(Token::right_brace());
        TokenList::new(tokens)
    }

    #[test]
    fn vm_path_loads_real_english_patterns() {
        use crate::cmd::{BATCH_MODE, HYPH_DATA};
        if pdflatex_rs_kpse::default_selfdir().is_none() {
            return;
        }
        let Some((path, _)) =
            crate::host::Host::find_file("hyph-en-us.tex", pdflatex_rs_kpse::Format::Tex)
        else {
            return;
        };
        let Some(bytes) = crate::host::Host::read_file(&path) else {
            return;
        };
        let Ok(text) = String::from_utf8(bytes) else {
            return;
        };
        let text = strip_comments(&text);
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.ini = true; // §960: \patterns is INITEX-only
        vm.history = crate::cmd::SPOTLESS;
        vm.eqtb.set_int_par(crate::eqtb::LEFT_HYPHEN_MIN_CODE, 2);
        vm.eqtb.set_int_par(crate::eqtb::RIGHT_HYPHEN_MIN_CODE, 3);

        let patterns = brace_body(&text, "\\patterns").unwrap();
        vm.begin_token_list(pattern_tokens(patterns), crate::INSERTED);
        vm.cur_cmd = HYPH_DATA;
        vm.cur_chr = 1;
        vm.assign_hyph_data(0, false);

        let exceptions = brace_body(&text, "\\hyphenation").unwrap();
        vm.begin_token_list(exception_tokens(exceptions), crate::INSERTED);
        vm.cur_cmd = HYPH_DATA;
        vm.cur_chr = 0;
        vm.assign_hyph_data(0, false);

        vm.ensure_trie();
        assert_eq!(vm.hyph.packed.max, 7283);
        assert_eq!(vm.hyph.build.op_ptr, 377);
        assert_eq!(vm.hyph.exceptions.words.len(), 14);
        let tsv = include_str!("../tests/hyphenation-en-us.tsv");
        let mut total = 0usize;
        for line in tsv.lines() {
            if line.starts_with('#') || line.is_empty() {
                continue;
            }
            let mut fields = line.split('\t');
            let word = fields.next().unwrap();
            let _shown = fields.next().unwrap();
            let expected = fields.next().unwrap();
            let want: Vec<usize> = expected
                .split(',')
                .filter(|p| !p.is_empty())
                .map(|p| p.parse().unwrap())
                .collect();
            let hyf = vm.hyphenate_codes(word.as_bytes(), 0);
            let got: Vec<usize> = hyf
                .iter()
                .enumerate()
                .filter(|&(_, &v)| v % 2 == 1)
                .map(|(i, _)| i)
                .collect();
            assert_eq!(got, want, "{word}");
            total += 1;
        }
        assert_eq!(total, 200);
    }

    #[test]
    fn hyphenate_into_handles_stack_and_long_words_and_exceptions() {
        use crate::cmd::BATCH_MODE;
        use crate::eqtb::{LANGUAGE_CODE, LEFT_HYPHEN_MIN_CODE, RIGHT_HYPHEN_MIN_CODE};

        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.history = crate::cmd::SPOTLESS;
        vm.eqtb.set_int_par(LEFT_HYPHEN_MIN_CODE, 1);
        vm.eqtb.set_int_par(RIGHT_HYPHEN_MIN_CODE, 1);
        vm.eqtb.set_int_par(LANGUAGE_CODE, 0);
        feed_patterns(&mut vm, "a1b");
        feed_exception(&mut vm, "aba-ba");
        vm.ensure_trie();

        let mut buf = [0xFFu8; 80];
        vm.hyph.hyphenate_into(b"ababa", 0, 1, 1, &mut buf);
        assert_eq!(&buf[..=5], vm.hyph.hyphenate(b"ababa", 0, 1, 1).as_slice());
        assert_eq!(buf[3] % 2, 1);

        let long_word = vec![b'a'; 70];
        let mut long_buf = vec![0xFFu8; 71];
        vm.hyph.hyphenate_into(&long_word, 0, 2, 2, &mut long_buf);
        assert_eq!(long_buf, vm.hyph.hyphenate(&long_word, 0, 2, 2));

        let mut empty_buf = [0xFFu8; 1];
        vm.hyph.hyphenate_into(b"", 0, 2, 2, &mut empty_buf);
        assert_eq!(empty_buf, [0]);
    }
}
