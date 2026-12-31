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

use crate::ids::{NodeId, TokenList};

/// The four source whatsit words that hold a link/annotation's dimensions
/// before shipping and its rectangle afterwards.  pdfTeX aliases
/// `pdf_width/height/depth` and `pdf_left/top/right` onto the same
/// `mem[p+1..p+3]` words (`pdftex.web:16540-16552`); word four is
/// `pdf_bottom`.  The first shipout call rewrites all four words with
/// `set_rect_dimens`, so later visits of the same node (in particular leader
/// replicas) read the previous rectangle back as width/height/depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PdfMarkGeometry {
    pub words: [i32; 4],
}

impl PdfMarkGeometry {
    /// The scan-time state: words 1..3 are width/height/depth; the fourth
    /// word is unused until the first `set_rect_dimens`.
    pub fn dimensions(width: i32, height: i32, depth: i32) -> Self {
        Self {
            words: [width, height, depth, 0],
        }
    }

    /// `is_running(pdf_width(p))`.
    pub fn is_running(&self) -> bool {
        self.words[0] == crate::nodes::NULL_FLAG
    }

    pub fn rect(&self) -> PdfRect {
        PdfRect {
            left: self.words[0],
            top: self.words[1],
            right: self.words[2],
            bottom: self.words[3],
        }
    }

    pub fn from_rect(rect: PdfRect) -> Self {
        Self {
            words: [rect.left, rect.top, rect.right, rect.bottom],
        }
    }
}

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

/// Identity of the live mark state whose rectangle is read when the mark object
/// is written (`obj_annot_ptr`). `Whatsit` refers to the live node, so public
/// handlers can read and modify its geometry. `Shared` indexes the page-local
/// state in [`PdfMarks::whatsit_states`] (so shipping never mutates shared box
/// nodes in place while leader replicas of the same box copy still share state);
/// `Appended` is one of the standalone `pdf_start_link_node` copies created by
/// `append_link` for a running link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkNodeRef {
    Whatsit(NodeId),
    Shared(usize),
    Appended(usize),
}

#[derive(Clone)]
pub(crate) struct PageAnnot {
    pub object: crate::pdf::PdfObjId,
    pub data: TokenList,
    pub node: MarkNodeRef,
}

#[derive(Clone)]
pub(crate) struct PageLink {
    pub object: crate::pdf::PdfObjId,
    pub attr: Option<TokenList>,
    pub action: PdfAction,
    pub node: MarkNodeRef,
}

#[derive(Clone)]
pub(crate) struct PageDest {
    pub object: crate::pdf::PdfObjId,
    pub dest_type: PdfDestType,
    pub zoom: Option<i32>,
    pub rect: PdfRect,
}

/// One `pdf_link_stack` entry.  `snapshot` is the source `copy_node_list(p)`
/// made by `push_link_level` before `do_link` mutates the original node.
/// `reference` names the page link node whose running right edge
/// `\pdfendlink` updates.  The page generation marks references made in the
/// current page; a reference from a previous page is only replaced by
/// `append_link` on entry to the next hbox, exactly as the source expects.
#[derive(Clone)]
pub(crate) struct LinkLevel {
    pub nesting_level: i32,
    pub link: PdfLinkData,
    pub snapshot: PdfMarkGeometry,
    pub reference: Option<MarkNodeRef>,
    pub reference_page: u64,
}

#[derive(Default)]
#[derive(Clone)]
pub(crate) struct PdfMarks {
    pub annots: Vec<PageAnnot>,
    pub links: Vec<PageLink>,
    pub dests: Vec<PageDest>,
    pub link_stack: Vec<LinkLevel>,
    /// Standalone nodes created by `append_link` (`info(p) = max_halfword` in
    /// the source).  They are page-local: `<Flush |pdf_start_link_node|'s
    /// created by |append_link|>` runs after the link objects are written.
    pub appended: Vec<PdfMarkGeometry>,
    /// Page-local mutable `(object, geometry)` overlay for visited
    /// `StartLink`/`Annot` whatsits, keyed by `(shared_box_path, node_id)`.
    pub whatsit_states: Vec<(crate::pdf::PdfObjId, PdfMarkGeometry)>,
    pub whatsit_index: std::collections::HashMap<(Box<[NodeId]>, NodeId), usize>,
    pub shared_box_path: Vec<NodeId>,
    pub generation: u64,
}

impl PdfMarks {
    /// True only before any annotation/link/destination work.  A running
    /// link or page-local mark list is runtime-only and unsupported by the
    /// initial checkpoint profile.
    pub(crate) fn is_pristine(&self) -> bool {
        self.annots.is_empty()
            && self.links.is_empty()
            && self.dests.is_empty()
            && self.link_stack.is_empty()
            && self.appended.is_empty()
            && self.whatsit_states.is_empty()
            && self.whatsit_index.is_empty()
            && self.shared_box_path.is_empty()
            && self.generation == 0
    }

    /// Clear page-local per-visit whatsit overlay state after page mark
    /// emission completes.
    pub(crate) fn clear_page_whatsits(&mut self) {
        self.whatsit_states.clear();
        self.whatsit_index.clear();
        self.shared_box_path.clear();
    }

    /// `<Reset PDF mark lists>` at page start.  The link stack is *not*
    /// page-local in the source and stays live across pages.  Appended link
    /// nodes were flushed at the end of the previous page write; a running
    /// link gets a fresh copy when the next hbox at its level is entered.
    pub fn begin_page(&mut self) {
        self.annots.clear();
        self.links.clear();
        self.dests.clear();
        self.appended.clear();
        self.clear_page_whatsits();
        self.generation = self.generation.wrapping_add(1);
        for level in &mut self.link_stack {
            level.reference = None;
        }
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

/// Decode the next byte of a rendered PDF literal-string body exactly like
/// pdfTeX's `get_next_char` in `str_less_str` (`pdftex.web:19854-19920`).
/// Backslash escapes are interpreted before comparison: up to three octal
/// digits (the third only while the first two are below 32), and the
/// single-letter escapes `b f n r t`; any other escaped character stands for
/// itself, including `\\`, `\(` and `\)`.  A trailing backslash is a literal
/// backslash.  Bytes are compared as unsigned 8-bit values, so NUL is an
/// ordinary byte and never terminates the string.
fn next_pdf_char(s: &[u8], mut j: usize) -> (u8, usize) {
    let mut c = s[j];
    j += 1;
    if c == b'\\' && j < s.len() {
        c = s[j];
        j += 1;
        if c.is_ascii_digit() && c <= b'7' {
            c -= b'0';
            if j < s.len() && s[j].is_ascii_digit() && s[j] <= b'7' {
                c = c.wrapping_mul(8).wrapping_add(s[j] - b'0');
                j += 1;
                if j < s.len() && s[j].is_ascii_digit() && s[j] <= b'7' && c < 32 {
                    c = c.wrapping_mul(8).wrapping_add(s[j] - b'0');
                    j += 1;
                }
            }
        } else {
            c = match c {
                b'b' => 8,
                b'f' => 12,
                b'n' => 10,
                b'r' => 13,
                b't' => 9,
                // `\\`, `\(`, `\)` and every other escape stand for the
                // character after the backslash.
                other => other,
            };
        }
    }
    (c, j)
}

/// `str_less_str` (`pdftex.web:19854-19920`): compare the rendered escaped
/// name bytes after applying the PDF literal-string escape rules.  The raw
/// spelling is retained for output and identity; only the ordering view is
/// decoded. Equal decoded names compare as false in both directions; the
/// source quicksort determines their permutation without a raw-byte tie-break.
pub(crate) fn str_less_str(s1: &[u8], s2: &[u8]) -> bool {
    let mut j1 = 0usize;
    let mut j2 = 0usize;
    while j1 < s1.len() && j2 < s2.len() {
        let (c1, next1) = next_pdf_char(s1, j1);
        let (c2, next2) = next_pdf_char(s2, j2);
        j1 = next1;
        j2 = next2;
        if c1 < c2 {
            return true;
        }
        if c1 > c2 {
            return false;
        }
    }
    j1 >= s1.len() && j2 < s2.len()
}

#[cfg(test)]
mod tests {
    use super::str_less_str;

    #[test]
    fn escaped_name_comparator_decodes_before_comparing() {
        // `\377` is byte 255 and sorts after `z`; raw-byte order would put
        // backslash (92) first.
        assert!(str_less_str(b"z", b"\\377"));
        assert!(!str_less_str(b"\\377", b"z"));
        // `\(` and `\)` are the literal parentheses, not backslash+digit.
        assert!(str_less_str(b"\\)", b"z"));
        assert!(str_less_str(b"\\(A\\)", b"A"));
        assert!(!str_less_str(b"A", b"\\(A\\)"));
        // The third octal digit is consumed only while the first two are
        // below 32, exactly like `get_next_char`.
        assert!(str_less_str(b"\\0377", b"\\377")); // `\037` then `7` vs 255
        assert!(str_less_str(b"\\400", b"\\377")); // 0x100 truncates to 0
        assert!(!str_less_str(b"\\377", b"\\400"));
        // Short escapes and unknown escapes stand for the following byte.
        assert_eq!(str_less_str(b"\\b", b"\x08"), false);
        assert_eq!(str_less_str(b"\x08", b"\\b"), false);
        assert_eq!(str_less_str(b"\\t", b"\t"), false);
        assert_eq!(str_less_str(b"\\q", b"q"), false);
        // A trailing backslash is a literal backslash.
        assert!(str_less_str(b"\\", b"a"));
        assert!(!str_less_str(b"a", b"\\"));
        // NUL is an ordinary byte, not a terminator.
        assert!(str_less_str(b"\x00", b"\x01"));
        assert!(str_less_str(b"a\x00b", b"a\x00c"));
        assert_eq!(str_less_str(b"a\x00", b"a\x00"), false);
        // Length is compared only after the common decoded prefix.
        assert!(str_less_str(b"a", b"ab"));
        assert!(!str_less_str(b"ab", b"a"));
    }
}
