// Temporary diagnostic module for the 2026-11-15 flush_node_list clone
// experiment.  Never part of production; compiled only into untimed counter
// binaries.  It counts logical flush visits and records child/free order
// digests, and it arms an actual NodeSlot/Node clone counter only while
// `flush_node_list` is on the stack.
use std::sync::{Mutex, OnceLock};

use crate::ids::NodeId;
use crate::nodes::{Node, PdfWhatsit, UnsetNode, Whatsit};

const KINDS: [&str; 20] = [
    "Char", "HList", "VList", "Rule", "Ins", "Mark", "Adjust", "Ligature", "Disc", "Whatsit",
    "Math", "Noad", "Style", "Choice", "Glue", "Kern", "MarginKern", "Penalty", "Unset", "Span",
];
const NONE: u32 = u32::MAX;
const END: u32 = u32::MAX - 1;

#[derive(Default)]
struct Counts {
    flush_calls: u64,
    visits: u64,
    by: [u64; 20],
    by_children: [u64; 20],
    by_heap: [u64; 20],
    heap_visits: u64,
    span_heads: u64,
    slot_clones: u64,
    node_clones: u64,
    next_slots: u64,
    child_slots: u64,
    child_ids: u64,
    child_digest: u64,
    child_digest2: u64,
    span_frees: u64,
    free_count: u64,
    free_digest: u64,
    free_digest2: u64,
    free_head: Vec<u32>,
    free_tail: Vec<u32>,
    depth: u32,
    span_depth: u32,
}

static COUNTS: OnceLock<Mutex<Counts>> = OnceLock::new();

fn counts() -> &'static Mutex<Counts> {
    COUNTS.get_or_init(|| Mutex::new(Counts::default()))
}

fn fnv1a(state: u64, word: u64) -> u64 {
    let mut h = state;
    for byte in word.to_le_bytes() {
        h ^= u64::from(byte);
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

fn splitmix(state: u64, word: u64) -> u64 {
    let mut z = state ^ word.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn digest(state: &mut (u64, u64), word: u64) {
    state.0 = fnv1a(state.0, word);
    state.1 = splitmix(state.1, word);
}

pub fn kind(node: &Node) -> usize {
    match node {
        Node::Char { .. } => 0,
        Node::HList(_) => 1,
        Node::VList(_) => 2,
        Node::Rule { .. } => 3,
        Node::Ins { .. } => 4,
        Node::Mark { .. } => 5,
        Node::Adjust(_) => 6,
        Node::Ligature { .. } => 7,
        Node::Disc { .. } => 8,
        Node::Whatsit(_) => 9,
        Node::Math { .. } => 10,
        Node::Noad(_) => 11,
        Node::Style { .. } => 12,
        Node::Choice { .. } => 13,
        Node::Glue { .. } => 14,
        Node::Kern { .. } => 15,
        Node::MarginKern { .. } => 16,
        Node::Penalty { .. } => 17,
        Node::Unset(_) => 18,
        Node::Span { .. } => 19,
    }
}

fn has_heap_payload(node: &Node) -> bool {
    match node {
        Node::Mark { .. } => true,
        Node::Unset(UnsetNode { u_part, v_part, .. }) => u_part.is_some() || v_part.is_some(),
        Node::Whatsit(w) => match w {
            Whatsit::Open { .. } | Whatsit::Write { .. } | Whatsit::Special { .. } => true,
            Whatsit::Close { .. } | Whatsit::Language { .. } => false,
            Whatsit::Pdf(p) => match p {
                PdfWhatsit::Literal { .. }
                | PdfWhatsit::SetMatrix { .. }
                | PdfWhatsit::Annot { .. }
                | PdfWhatsit::StartLink { .. }
                | PdfWhatsit::Other { .. } => true,
                PdfWhatsit::ColorStack { tokens, .. } => tokens.is_some(),
                PdfWhatsit::Save
                | PdfWhatsit::Restore
                | PdfWhatsit::SavePos
                | PdfWhatsit::RefObj { .. }
                | PdfWhatsit::RefXform { .. }
                | PdfWhatsit::RefXimage { .. }
                | PdfWhatsit::EndLink
                | PdfWhatsit::Dest { .. } => false,
            },
        },
        _ => false,
    }
}

fn push_next(c: &mut Counts, id: Option<NodeId>, state: &mut (u64, u64)) {
    c.next_slots += 1;
    match id {
        Some(id) => digest(state, u64::from(id.0)),
        None => digest(state, u64::from(NONE)),
    }
}

fn push_id(c: &mut Counts, id: Option<NodeId>, state: &mut (u64, u64)) {
    c.child_slots += 1;
    match id {
        Some(id) => {
            c.child_ids += 1;
            digest(state, u64::from(id.0));
        }
        None => digest(state, u64::from(NONE)),
    }
}

/// Record one logical flush visit and the child sequence the source contract
/// requires.  This reads the node; it never clones it.
pub fn visit(cur: NodeId, node: &Node, next: Option<NodeId>) {
    let mut c = counts().lock().unwrap();
    let k = kind(node);
    c.visits += 1;
    c.by[k] += 1;
    let child_slots_before = c.child_slots;
    let mut state = (c.child_digest, c.child_digest2);
    digest(&mut state, u64::from(END));
    digest(&mut state, u64::from(cur.0));
    digest(&mut state, k as u64);
    push_next(&mut c, next, &mut state);
    match node {
        Node::HList(b) | Node::VList(b) => push_id(&mut c, b.list, &mut state),
        Node::Unset(u) => {
            push_id(&mut c, u.list, &mut state);
            if u.span_head.is_some() {
                c.span_heads += 1;
            }
            push_id(&mut c, u.span_head, &mut state);
        }
        Node::Ins { list, .. } => push_id(&mut c, *list, &mut state),
        Node::Adjust(list) => push_id(&mut c, *list, &mut state),
        Node::Ligature { list, .. } => push_id(&mut c, *list, &mut state),
        Node::Disc {
            pre_break,
            post_break,
            ..
        } => {
            push_id(&mut c, *pre_break, &mut state);
            push_id(&mut c, *post_break, &mut state);
        }
        Node::Glue { leader, .. } => push_id(&mut c, *leader, &mut state),
        Node::Noad(n) => {
            for field in [&n.nucleus, &n.supscr, &n.subscr, &n.accent] {
                match field {
                    crate::nodes::MathField::SubBox(id) => {
                        push_id(&mut c, Some(*id), &mut state)
                    }
                    crate::nodes::MathField::SubMlist(list) => push_id(&mut c, *list, &mut state),
                    _ => {}
                }
            }
            push_id(&mut c, n.new_hlist, &mut state);
        }
        Node::Choice {
            display,
            text,
            script,
            script_script,
        } => {
            push_id(&mut c, *display, &mut state);
            push_id(&mut c, *text, &mut state);
            push_id(&mut c, *script, &mut state);
            push_id(&mut c, *script_script, &mut state);
        }
        _ => {}
    }
    digest(&mut state, u64::from(END));
    c.child_digest = state.0;
    c.child_digest2 = state.1;
    c.by_children[k] += c.child_slots - child_slots_before;
    if has_heap_payload(node) {
        c.heap_visits += 1;
        c.by_heap[k] += 1;
    }
}

pub fn flush_enter() {
    let mut c = counts().lock().unwrap();
    c.flush_calls += 1;
    c.depth += 1;
}

pub fn flush_exit() {
    let mut c = counts().lock().unwrap();
    c.depth -= 1;
}

pub fn span_enter() {
    counts().lock().unwrap().span_depth += 1;
}

pub fn span_exit() {
    counts().lock().unwrap().span_depth -= 1;
}

/// Call only when `free_node` actually clears a live slot, so this is the
/// exact free-list push order.
pub fn note_free(id: NodeId) {
    let mut c = counts().lock().unwrap();
    if c.depth == 0 {
        return;
    }
    c.free_count += 1;
    if c.span_depth > 0 {
        c.span_frees += 1;
    }
    let mut state = (c.free_digest, c.free_digest2);
    digest(&mut state, u64::from(id.0));
    c.free_digest = state.0;
    c.free_digest2 = state.1;
    if c.free_head.len() < 16 {
        c.free_head.push(id.0);
    }
    if c.free_tail.len() == 16 {
        c.free_tail.remove(0);
    }
    c.free_tail.push(id.0);
}

/// Called from the temporary manual `Clone for NodeSlot`; counts only while a
/// flush call is active, which is the work this experiment removes.
pub fn note_node_slot_clone() {
    let mut c = counts().lock().unwrap();
    if c.depth > 0 {
        c.slot_clones += 1;
    }
}

pub fn clone_node(node: &Node) -> Node {
    {
        let mut c = counts().lock().unwrap();
        if c.depth > 0 {
            c.node_clones += 1;
        }
    }
    node.clone()
}

pub fn dump() {
    if std::env::var_os("LRS_FLUSHCOUNT").is_none() {
        return;
    }
    let c = counts().lock().unwrap();
    eprintln!(
        "FLUSHCOUNT calls={} visits={} slot_clones={} node_clones={} heap_visits={} span_heads={} span_frees={} next_slots={} child_slots={} child_ids={} child_digest={:016x} child_digest2={:016x} free_count={} free_digest={:016x} free_digest2={:016x} depth={} span_depth={}",
        c.flush_calls,
        c.visits,
        c.slot_clones,
        c.node_clones,
        c.heap_visits,
        c.span_heads,
        c.span_frees,
        c.next_slots,
        c.child_slots,
        c.child_ids,
        c.child_digest,
        c.child_digest2,
        c.free_count,
        c.free_digest,
        c.free_digest2,
        c.depth,
        c.span_depth
    );
    eprintln!(
        "FLUSHCOUNT free_head={:?} free_tail={:?}",
        c.free_head, c.free_tail
    );
    for (i, name) in KINDS.iter().enumerate() {
        if c.by[i] != 0 || c.by_children[i] != 0 || c.by_heap[i] != 0 {
            eprintln!(
                "FLUSHCOUNT variant={} visits={} child_slots={} heap={}",
                name, c.by[i], c.by_children[i], c.by_heap[i]
            );
        }
    }
}
