// Temporary diagnostic module for the 2026-11-15 node access/clone research.
// Never part of production; compiled only into an untimed counter binary.

use std::sync::{Mutex, OnceLock};

use crate::nodes::{Node, PdfWhatsit, UnsetNode, Whatsit};

const KINDS: [&str; 20] = [
    "Char", "HList", "VList", "Rule", "Ins", "Mark", "Adjust", "Ligature", "Disc", "Whatsit",
    "Math", "Noad", "Style", "Choice", "Glue", "Kern", "MarginKern", "Penalty", "Unset", "Span",
];

#[derive(Default)]
struct Counts {
    flush_calls: u64,
    flush_total: u64,
    flush_heap: u64,
    flush_by: [u64; 20],
    copy_total: u64,
    copy_heap: u64,
    copy_by: [u64; 20],
    ship_total: u64,
    ship_heap: u64,
    ship_by: [u64; 20],
    hpack_total: u64,
    hpack_heap: u64,
    hpack_by: [u64; 20],
}

static COUNTS: OnceLock<Mutex<Counts>> = OnceLock::new();

fn counts() -> &'static Mutex<Counts> {
    COUNTS.get_or_init(|| Mutex::new(Counts::default()))
}

fn kind(node: &Node) -> usize {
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

/// True when cloning this node can allocate or adjust a heap payload rather
/// than copying scalar fields only.
fn has_heap_payload(node: &Node) -> bool {
    match node {
        Node::Mark { .. } => true,
        Node::Unset(UnsetNode { u_part, v_part, .. }) => {
            u_part.is_some() || v_part.is_some()
        }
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

pub fn flush_enter() {
    counts().lock().unwrap().flush_calls += 1;
}

pub fn flush(node: &Node) {
    let mut c = counts().lock().unwrap();
    c.flush_total += 1;
    c.flush_by[kind(node)] += 1;
    if has_heap_payload(node) {
        c.flush_heap += 1;
    }
}

pub fn copy(node: &Node) {
    let mut c = counts().lock().unwrap();
    c.copy_total += 1;
    c.copy_by[kind(node)] += 1;
    if has_heap_payload(node) {
        c.copy_heap += 1;
    }
}

pub fn ship(node: &Node) {
    let mut c = counts().lock().unwrap();
    c.ship_total += 1;
    c.ship_by[kind(node)] += 1;
    if has_heap_payload(node) {
        c.ship_heap += 1;
    }
}

pub fn hpack(node: &Node) {
    let mut c = counts().lock().unwrap();
    c.hpack_total += 1;
    c.hpack_by[kind(node)] += 1;
    if has_heap_payload(node) {
        c.hpack_heap += 1;
    }
}

pub fn dump() {
    if std::env::var_os("LRS_NODECOUNT").is_none() {
        return;
    }
    let c = counts().lock().unwrap();
    eprintln!(
        "NODECOUNT flush_calls={} flush_total={} flush_heap={} copy_total={} copy_heap={} ship_total={} ship_heap={} hpack_total={} hpack_heap={}",
        c.flush_calls, c.flush_total, c.flush_heap, c.copy_total, c.copy_heap, c.ship_total,
        c.ship_heap, c.hpack_total, c.hpack_heap
    );
    for (i, name) in KINDS.iter().enumerate() {
        if c.flush_by[i] | c.copy_by[i] | c.ship_by[i] | c.hpack_by[i] != 0 {
            eprintln!(
                "NODECOUNT variant={name} flush={} copy={} ship={} hpack={}",
                c.flush_by[i], c.copy_by[i], c.ship_by[i], c.hpack_by[i]
            );
        }
    }
}
