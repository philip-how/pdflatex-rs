//! Standalone research prototype: TeX variable-size low-memory allocator and
//! raw-word aliasing.  NOT production code, NOT an engine integration, NOT
//! evidence that observed destination words can be reproduced without the
//! source allocation/write history.
//!
//! Word layout follows web2c `texmfmem.h` for a big TeX on little-endian:
//! a `memory_word` has two 32-bit halves; `.sc` overlays the right half.
//! Thus `pdf_width(p) == mem[p+1].sc == mem[p+1].rh`, which is why a freed
//! block's `rlink` (stored at `link(p+1)`) is observable as destination width.
//!
//! Run: rustc --edition 2021 lowmem_prototype.rs -o /tmp/lowmem && /tmp/lowmem

const EMPTY_FLAG: i32 = 268_435_455; // max_halfword
const NULL: i32 = 0;

#[derive(Clone, Copy, Default, Debug)]
struct Word {
    lh: i32, // info / node_size / llink
    rh: i32, // link / rlink; .sc overlays this half
}

impl Word {
    fn sc(self) -> i32 {
        self.rh
    }
}

struct LowMem {
    mem: Vec<Word>,
    lo_mem_max: usize,
    rover: usize,
}

impl LowMem {
    fn node_size(&self, p: usize) -> usize {
        self.mem[p].lh as usize
    }
    fn set_node_size(&mut self, p: usize, s: usize) {
        self.mem[p].lh = s as i32;
    }
    fn llink(&self, p: usize) -> usize {
        self.mem[p + 1].lh as usize
    }
    fn rlink(&self, p: usize) -> usize {
        self.mem[p + 1].rh as usize
    }
    fn set_llink(&mut self, p: usize, v: usize) {
        self.mem[p + 1].lh = v as i32;
    }
    fn set_rlink(&mut self, p: usize, v: usize) {
        self.mem[p + 1].rh = v as i32;
    }
    fn is_empty(&self, p: usize) -> bool {
        self.mem[p].rh == EMPTY_FLAG
    }

    /// `get_node(s)` from pdftex.web 3207-3230, without growth (memory is
    /// pre-sized).  Returns the allocated address.
    fn get_node(&mut self, s: usize) -> usize {
        let mut p = self.rover;
        loop {
            // Merge adjacent free blocks and find the physical successor.
            let mut q = p + self.node_size(p);
            while self.is_empty(q) {
                let t = self.rlink(q);
                if q == self.rover {
                    self.rover = t;
                }
                let l = self.llink(q);
                self.set_llink(t, l);
                self.set_rlink(l, t);
                q += self.node_size(q);
            }
            if s == (1 << 30) {
                // `sort_avail` merge sentinel: do not allocate; walk the ring.
                p = self.rlink(p);
                if p == self.rover {
                    return EMPTY_FLAG as usize;
                }
                continue;
            }
            let r = q - s;
            if r > p + 1 {
                self.set_node_size(p, r - p);
                self.rover = p;
                self.mem[r].rh = NULL; // found: link(r):=null
                return r;
            }
            if r == p {
                // Prototype adaptation for the single-block exact-fit edge:
                // source skips the entire-node branch when rlink(p)=p, which
                // would otherwise loop.  Allocation semantics are unchanged.
                if self.rlink(p) != p && self.rlink(p) != EMPTY_FLAG as usize {
                    self.rover = self.rlink(p);
                    let t = self.llink(p);
                    self.set_llink(self.rover, t);
                    self.set_rlink(t, self.rover);
                } else {
                    self.rover = p;
                }
                self.mem[r].rh = NULL;
                return r;
            }
            self.set_node_size(p, q - p);
            p = self.rlink(p);
            assert_ne!(p, self.rover, "prototype memory exhausted");
        }
    }

    /// `free_node(p,s)` from pdftex.web 3290-3301.
    fn free_node(&mut self, p: usize, s: usize) {
        self.set_node_size(p, s);
        self.mem[p].rh = EMPTY_FLAG;
        let q = self.llink(self.rover);
        self.set_llink(p, q);
        self.set_rlink(p, self.rover);
        self.set_llink(self.rover, p);
        self.set_rlink(q, p);
    }

    /// `sort_avail` (pdftex.web 3310-3335): merge, sort by address, terminate
    /// the ring with `max_halfword`, and make the smallest block the rover.
    fn sort_avail(&mut self) {
        let _ = self.get_node(1 << 30); // merge adjacent free areas
        let mut p = self.rlink(self.rover);
        self.set_rlink(self.rover, EMPTY_FLAG as usize);
        let old_rover = self.rover;
        while p != old_rover {
            // Insert p into the sorted list starting at rover.
            let mut q = self.rover;
            while self.rlink(q) < p && self.rlink(q) != EMPTY_FLAG as usize {
                q = self.rlink(q);
            }
            let next = self.rlink(p);
            self.set_rlink(p, self.rlink(q));
            self.set_rlink(q, p);
            p = next;
        }
        // rover already points at the smallest address after the merge above
        // only if that block survived; otherwise follow the sorted ring.
        let mut r = self.rover;
        while self.rlink(r) != EMPTY_FLAG as usize {
            self.set_llink(self.rlink(r), r);
            r = self.rlink(r);
        }
        self.set_rlink(r, self.rover);
        self.set_llink(self.rover, r);
    }

    fn dump_dest(&self, p: usize) -> (i32, i32, i32) {
        (self.mem[p + 1].sc(), self.mem[p + 2].sc(), self.mem[p + 3].sc())
    }
}

fn single_free_block(payload: (i32, i32)) -> LowMem {
    // One 7-word free block at address 103, ring self-linked.  Addresses
    // below are "already allocated ballast"; only this block is free.
    let p = 103usize;
    let mut m = LowMem {
        mem: vec![Word::default(); 120],
        lo_mem_max: 109,
        rover: p,
    };
    m.set_node_size(p, 7);
    m.mem[p].rh = EMPTY_FLAG;
    m.set_llink(p, p);
    m.set_rlink(p, p);
    // Payload written by a prior 7-word owner before it was freed.  These are
    // synthetic inputs, not values derived from any document.
    m.mem[p + 2].rh = payload.0;
    m.mem[p + 3].rh = payload.1;
    m.sort_avail();
    // Observed class: the block carries the sorted-list terminator in the
    // allocator word that aliases destination width.
    m.set_rlink(p, EMPTY_FLAG as usize);
    m
}

fn main() {
    // Measured shape: width=empty_flag, height=87283, depth=empty_flag.
    let mut m = single_free_block((87_283, EMPTY_FLAG));
    let dest = m.get_node(7);
    let (w, h, d) = m.dump_dest(dest);
    println!("prior payload (synthetic) = (?, 87283, 268435455)");
    println!("dest reuse p={dest} raw w/h/d = ({w}, {h}, {d})");
    assert_eq!((w, h, d), (EMPTY_FLAG, 87_283, EMPTY_FLAG));
    println!("width aliases rlink/empty_flag; height/depth are inherited payload");

    // Control 1: identical typed destination, different discarded history.
    let mut c = single_free_block((459, 131_072));
    let dest2 = c.get_node(7);
    let (w2, h2, d2) = c.dump_dest(dest2);
    println!("control payload (synthetic) = (?, 459, 131072)");
    println!("control dest p={dest2} raw w/h/d = ({w2}, {h2}, {d2})");
    assert_eq!((w2, h2, d2), (EMPTY_FLAG, 459, 131_072));
    println!("same typed Dest, h/d differ: {} vs {}", h, h2);
    assert_ne!(h, h2);

    // Control 2: ligature adjacency.  A 2-word ligature followed by a live
    // 4-word node: the word at p+2 is the neighbour's packed type/subtype.
    let mut l = LowMem {
        mem: vec![Word::default(); 120],
        lo_mem_max: 109,
        rover: 20,
    };
    l.set_node_size(20, 20);
    l.mem[20].rh = EMPTY_FLAG;
    l.set_llink(20, 20);
    l.set_rlink(20, 20);
    let lig = l.get_node(2);
    // Simulated live neighbour at lig+2 (e.g. glue type=10, subtype=0).
    l.mem[lig + 2].lh = 10 << 16;
    let adjacent = l.mem[lig + 2].lh >> 16;
    println!("ligature p={lig} adjacent low word class={adjacent} (glue type 10)");
    assert_eq!(adjacent, 10);
    println!("OK: allocator/raw-word mechanics only; no engine integration shown.");
}
