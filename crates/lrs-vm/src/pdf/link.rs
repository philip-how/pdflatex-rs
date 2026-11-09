//! Destination, link and annotation whatsit data (`pdftex.web` §16540-16590,
//! §34774-35075) and the runtime page-mark lists.
//!
//! The whatsit data survives a format dump: annotation/link attribute and
//! action token lists are expanded when the box is built but rendered only
//! when the mark objects are written at shipout (`tokens_to_string`).  The
//! page-local lists in [`PdfMarks`] and the running-link stack are C globals
//! in pdfTeX (`pdf_annot_list`, `pdf_link_list`, `pdf_dest_list`,
//! `pdf_link_stack`), so they are runtime-only and reset by format load.
//! `pdf_link_stack` is deliberately not reset at a page boundary; only the
//! page mark lists are (`pdftex.web:19207-19211`, `:36501`).

use crate::ids::TokenList;

/// Destination view types (`pdftex.web:16718-16725`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PdfDestType {
    Xyz,
    Fit,
    FitH,
    FitV,
    FitB,
    FitBH,
    FitBV,
    FitR,
}

/// Destination identifier: numeric or an expanded token list rendered at the
/// source lookup/definition point.  The token list is kept for `\showbox`
/// and duplicate warnings; the object table stores the rendered name bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PdfDestId {
    Num(i32),
    Name(TokenList),
}

/// One link action (`pdftex.web:34774-34868`).  Token lists are expanded at
/// scan time and rendered when the link annotation is written out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PdfActionKind {
    /// Raw user action dictionary text; the source prints it verbatim.
    User { tokens: TokenList },
    /// Local or remote GoTo action.
    Goto {
        /// Named identifier; `num` is set instead for a numeric destination.
        named: Option<TokenList>,
        num: Option<i32>,
    },
    /// GoTo `page` action with its raw display tokens.
    Page { page: i32, tokens: TokenList },
    /// Article-thread action (thread construction itself is a later layer).
    Thread {
        named: Option<TokenList>,
        num: Option<i32>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfAction {
    /// `pdf_action_file`.
    pub file: Option<TokenList>,
    /// 0 = unspecified, 1 = `/NewWindow true`, 2 = `/NewWindow false`.
    pub new_window: u8,
    pub kind: PdfActionKind,
}

/// Start-link whatsit data, copied by `push_link_level`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfLinkData {
    pub object: crate::pdf::PdfObjId,
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub attr: Option<TokenList>,
    pub action: PdfAction,
}

/// Source rectangle in the page coordinate system (`pdf_left`/`pdf_top`/
/// `pdf_right`/`pdf_bottom`), already CTM-transformed when applicable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdfRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

pub(crate) struct PageAnnot {
    pub object: crate::pdf::PdfObjId,
    pub data: TokenList,
    pub rect: PdfRect,
}

pub(crate) struct PageLink {
    pub object: crate::pdf::PdfObjId,
    pub attr: Option<TokenList>,
    pub action: PdfAction,
    pub rect: PdfRect,
}

pub(crate) struct PageDest {
    pub object: crate::pdf::PdfObjId,
    pub dest_type: PdfDestType,
    pub zoom: Option<i32>,
    pub rect: PdfRect,
}

/// One `pdf_link_stack` entry.  `reference` names the page link node whose
/// running right edge `\pdfendlink` updates.  A page generation prevents a
/// freed node from a previous page from being modified (pdfTeX's source
/// keeps a stale pointer there, which is bounded recovery in this port).
pub(crate) struct LinkLevel {
    pub nesting_level: i32,
    pub link: PdfLinkData,
    pub reference: Option<(u64, usize)>,
}

#[derive(Default)]
pub(crate) struct PdfMarks {
    pub annots: Vec<PageAnnot>,
    pub links: Vec<PageLink>,
    pub dests: Vec<PageDest>,
    pub link_stack: Vec<LinkLevel>,
    pub generation: u64,
}

impl PdfMarks {
    /// `<Reset PDF mark lists>` at page start.  The link stack is *not*
    /// page-local in the source and stays live across pages.
    pub fn begin_page(&mut self) {
        self.annots.clear();
        self.links.clear();
        self.dests.clear();
        self.generation = self.generation.wrapping_add(1);
    }

}

/// `pdf_print_str` (`pdftex.web:17126`): an existing parenthesized string or
/// a valid even-length hex string is emitted unchanged; everything else is
/// wrapped in parentheses without escaping.  Binary name bytes are preserved.
pub(crate) fn push_pdf_string(out: &mut Vec<u8>, s: &[u8]) {
    if s.is_empty() {
        out.extend_from_slice(b"()");
        return;
    }
    let first = s[0];
    let last = s[s.len() - 1];
    if (first == b'(' && last == b')') || is_hex_string(s) {
        out.extend_from_slice(s);
        return;
    }
    out.push(b'(');
    out.extend_from_slice(s);
    out.push(b')');
}

fn is_hex_string(s: &[u8]) -> bool {
    if s.len() < 2 || s[0] != b'<' || s[s.len() - 1] != b'>' || s.len() % 2 != 0 {
        return false;
    }
    s[1..s.len() - 1]
        .iter()
        .all(|byte| byte.is_ascii_hexdigit())
}
