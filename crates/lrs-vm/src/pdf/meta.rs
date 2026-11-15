//! Document metadata, catalog, name-tree additions and outlines.
//!
//! The source keeps these in C globals (`pdf_info_toks`, `pdf_catalog_toks`,
//! `pdf_names_toks`, `pdf_trailer_toks`, `pdf_trailer_id_toks`, the outline
//! list and `pdf_parent_outline`).  None of those globals is written by
//! `store_fmt_file`; only `obj_tab`/`pdf_mem` are dumped.  The typed port keeps
//! the same split: this state lives in `Vm`, not in the serialized `State`.
//! Expanded token lists are rendered only at the source write point, so raw
//! bytes never pass through UTF-8.

use std::collections::BTreeMap;

use crate::ids::TokenList;
use crate::pdf::PdfObjId;

/// One `\pdfoutline` entry.  Object numbers are already allocated; this is
/// the typed equivalent of the source `pdf_mem[obj_outline_ptr(k)..+8]`
/// fields plus `obj_outline_count` (`pdftex.web:16665-16676`).
#[derive(Clone, Debug)]
pub struct OutlineEntry {
    pub object: PdfObjId,
    pub action: PdfObjId,
    pub title: PdfObjId,
    /// Initial `\pdfoutline ... count` argument, replaced at finalization by
    /// `open_subentries` exactly like `obj_outline_count`.
    pub count: i32,
    pub parent: Option<PdfObjId>,
    pub prev: Option<PdfObjId>,
    pub next: Option<PdfObjId>,
    pub first: Option<PdfObjId>,
    pub last: Option<PdfObjId>,
    /// Expanded `attr` token list; rendered when the entry is written.
    pub attr: Option<TokenList>,
}

/// Runtime metadata globals (`pdftex.web:36301-36315`).  This is deliberately
/// not part of `State`: source formats do not dump these pointers/lists, and a
/// loaded format starts a fresh document.
#[derive(Default)]
#[derive(Clone)]
pub struct PdfMetadata {
    pub info_toks: Option<TokenList>,
    pub catalog_toks: Option<TokenList>,
    pub names_toks: Option<TokenList>,
    pub trailer_toks: Option<TokenList>,
    pub trailer_id_toks: Option<TokenList>,
    pub catalog_openaction: Option<PdfObjId>,
    /// Creation-ordered outline entries; object numbers increase in creation
    /// order, so the source `head_tab` (prepend) traversal is `.rev()`.
    pub outlines: BTreeMap<PdfObjId, OutlineEntry>,
    pub first_outline: Option<PdfObjId>,
    pub last_outline: Option<PdfObjId>,
    pub parent_outline: Option<PdfObjId>,
}

/// `concat_tokens` (`pdftex.web:35234-35252`): append `r` to `q` without a
/// separator.  A null destination becomes the source's (possibly empty)
/// non-null list.
pub fn concat_tokens(dst: &mut Option<TokenList>, src: TokenList) {
    match dst {
        None => *dst = Some(src),
        Some(q) => {
            let mut tokens = Vec::with_capacity(q.len() + src.len());
            tokens.extend_from_slice(q.as_slice());
            tokens.extend_from_slice(src.as_slice());
            *dst = Some(TokenList::new(tokens));
        }
    }
}

/// `outline_list_count` (`pdftex.web:34950-34957`): number of entries in the
/// same level as `p`, walking the `prev` chain.  A malformed chain is bounded
/// by the table size instead of looping forever.
fn outline_list_count(outlines: &BTreeMap<PdfObjId, OutlineEntry>, p: PdfObjId) -> i32 {
    let mut k = 1i32;
    let mut current = outlines.get(&p).and_then(|entry| entry.prev);
    let mut steps = 0usize;
    while let Some(id) = current {
        steps += 1;
        if steps > outlines.len() {
            break;
        }
        k = k.saturating_add(1);
        current = outlines.get(&id).and_then(|entry| entry.prev);
    }
    k
}

impl PdfMetadata {
    /// True only while every document-level token list/outline slot is unset.
    /// Metadata assigned before a checkpoint is runtime-only in this engine;
    /// the profile rejects it instead of pretending it was captured.
    pub(crate) fn is_pristine(&self) -> bool {
        self.info_toks.is_none()
            && self.catalog_toks.is_none()
            && self.names_toks.is_none()
            && self.trailer_toks.is_none()
            && self.trailer_id_toks.is_none()
            && self.catalog_openaction.is_none()
            && self.outlines.is_empty()
            && self.first_outline.is_none()
            && self.last_outline.is_none()
            && self.parent_outline.is_none()
    }

    /// The initial `\pdfoutline` list insertion and count-based return-to-parent
    /// algorithm (`pdftex.web:34995-35030`).  `entry` has already been inserted in
    /// `outlines` under `entry.object`.
    pub fn add_outline(&mut self, object: PdfObjId) {
        if self.first_outline.is_none() {
            self.first_outline = Some(object);
        }
        match self.last_outline {
            None => {
                if let Some(parent) = self.parent_outline {
                    if let Some(entry) = self.outlines.get_mut(&parent) {
                        entry.first = Some(object);
                    }
                }
            }
            Some(last) => {
                if let Some(entry) = self.outlines.get_mut(&last) {
                    entry.next = Some(object);
                }
                if let Some(entry) = self.outlines.get_mut(&object) {
                    entry.prev = Some(last);
                }
            }
        }
        self.last_outline = Some(object);

        let count = self
            .outlines
            .get(&object)
            .map(|entry| entry.count)
            .unwrap_or(0);
        if count != 0 {
            self.parent_outline = Some(object);
            self.last_outline = None;
            return;
        }

        let Some(mut parent) = self.parent_outline else {
            return;
        };
        let parent_count = |outlines: &BTreeMap<PdfObjId, OutlineEntry>, id: PdfObjId| {
            outlines
                .get(&id)
                .map(|entry| entry.count.saturating_abs())
                .unwrap_or(0)
        };
        if outline_list_count(&self.outlines, object) != parent_count(&self.outlines, parent) {
            return;
        }

        let mut j = self.last_outline.unwrap_or(object);
        loop {
            if let Some(entry) = self.outlines.get_mut(&parent) {
                entry.last = Some(j);
            }
            j = parent;
            let grandparent = self.outlines.get(&parent).and_then(|entry| entry.parent);
            self.parent_outline = grandparent;
            match grandparent {
                None => break,
                Some(g) => {
                    if outline_list_count(&self.outlines, j) < parent_count(&self.outlines, g) {
                        break;
                    }
                }
            }
            parent = grandparent.expect("checked above");
        }

        self.last_outline = match self.parent_outline {
            None => self.first_outline,
            Some(parent) => self.outlines.get(&parent).and_then(|entry| entry.first),
        };
        let mut steps = 0usize;
        while let Some(current) = self.last_outline {
            steps += 1;
            if steps > self.outlines.len() {
                break;
            }
            match self.outlines.get(&current).and_then(|entry| entry.next) {
                Some(next) => self.last_outline = Some(next),
                None => break,
            }
        }
    }
}

/// `open_subentries` (`pdftex.web:36678-36705`) without recursion, so an
/// adversarial nesting depth cannot overflow the Rust stack.  It rewrites
/// each entry's parent/count and returns the number of visible descendants.
fn open_subentries(outlines: &mut BTreeMap<PdfObjId, OutlineEntry>, root: PdfObjId) -> i32 {
    struct Frame {
        node: PdfObjId,
        next_child: Option<PdfObjId>,
        k: i32,
    }

    let first = outlines.get(&root).and_then(|entry| entry.first);
    let mut stack = vec![Frame {
        node: root,
        next_child: first,
        k: 0,
    }];
    let mut visited = std::collections::BTreeSet::new();
    visited.insert(root);

    loop {
        let action = {
            let frame = stack.last_mut().expect("non-empty by loop invariant");
            match frame.next_child {
                Some(child) => {
                    let next = outlines.get(&child).and_then(|entry| entry.next);
                    frame.next_child = next;
                    Some((frame.node, child, next.is_none()))
                }
                None => None,
            }
        };

        match action {
            Some((parent, child, is_last)) => {
                if !visited.insert(child) {
                    // A cycle cannot be built by the scan algorithm; if a
                    // malformed persistent table ever produced one, ignore the
                    // repeated child rather than hanging the host.
                    continue;
                }
                if let Some(entry) = outlines.get_mut(&child) {
                    entry.parent = Some(parent);
                }
                if is_last {
                    if let Some(entry) = outlines.get_mut(&parent) {
                        entry.last = Some(child);
                    }
                }
                let first = outlines.get(&child).and_then(|entry| entry.first);
                stack.push(Frame {
                    node: child,
                    next_child: first,
                    k: 0,
                });
            }
            None => {
                let frame = stack.pop().expect("non-empty");
                let k = frame.k;
                let count = {
                    let entry = outlines.get_mut(&frame.node).expect("known node");
                    entry.count = if entry.count > 0 { k } else { -k };
                    entry.count
                };
                match stack.last_mut() {
                    Some(parent) => {
                        parent.k = parent.k.saturating_add(1);
                        if count > 0 {
                            parent.k = parent.k.saturating_add(k);
                        }
                    }
                    None => return k,
                }
            }
        }
    }
}

/// Rendered outline entry: all serialized/object-number decisions are fixed,
/// only the final dictionary bodies remain to be written.
pub struct PreparedOutlineEntry {
    pub object: PdfObjId,
    pub action: PdfObjId,
    pub title: PdfObjId,
    pub count: i32,
    pub parent: Option<PdfObjId>,
    pub prev: Option<PdfObjId>,
    pub next: Option<PdfObjId>,
    pub first: Option<PdfObjId>,
    pub last: Option<PdfObjId>,
    pub attr: Option<Vec<u8>>,
}

pub struct PreparedOutline {
    pub first: PdfObjId,
    pub last: PdfObjId,
    /// Root `/Count` after `open_subentries`.
    pub count: i32,
    /// Newest-first, matching the source `head_tab[obj_type_outline]` walk.
    pub entries: Vec<PreparedOutlineEntry>,
}

impl PdfMetadata {
    /// Apply the source `open_subentries` pass and render the `attr` lists.
    /// This allocates no objects, so it may run immediately before the final
    /// writer allocates the root outline dictionary.
    pub fn prepare_outline(
        &mut self,
        mut render: impl FnMut(&TokenList) -> Vec<u8>,
    ) -> Option<PreparedOutline> {
        let first = self.first_outline?;
        let last = self.last_outline.unwrap_or(first);

        let mut count = 0i32;
        let mut current = Some(first);
        let mut steps = 0usize;
        while let Some(id) = current {
            steps += 1;
            if steps > self.outlines.len() {
                break;
            }
            count = count.saturating_add(1);
            let descendants = open_subentries(&mut self.outlines, id);
            let entry_count = self.outlines.get(&id).map(|entry| entry.count).unwrap_or(0);
            if entry_count > 0 {
                count = count.saturating_add(descendants);
            }
            if let Some(entry) = self.outlines.get_mut(&id) {
                // The source assigns the root outline object here; the writer
                // knows that object number and substitutes it.
                entry.parent = None;
                current = entry.next;
            } else {
                break;
            }
        }

        let entries = self
            .outlines
            .iter()
            .rev()
            .map(|(_, entry)| PreparedOutlineEntry {
                object: entry.object,
                action: entry.action,
                title: entry.title,
                count: entry.count,
                parent: entry.parent,
                prev: entry.prev,
                next: entry.next,
                first: entry.first,
                last: entry.last,
                attr: entry.attr.as_ref().map(&mut render),
            })
            .collect();

        Some(PreparedOutline {
            first,
            last,
            count,
            entries,
        })
    }
}

/// `substr_of_str` (`pdftex.web:19081-19100`), including the source loop's
/// strict `k < end - len` bound.  A missing match at the final possible start
/// is therefore reproduced rather than "fixed" by a host substring search.
pub fn substr_of_str(needle: &[u8], haystack: &[u8]) -> bool {
    let end = haystack.len().saturating_sub(needle.len());
    let mut k = 0usize;
    while k < end {
        if haystack[k..].starts_with(needle) {
            return true;
        }
        k += 1;
    }
    false
}

/// Source `pdf_print_str` (`pdftex.web:17126-17164`): an already parenthesised
/// literal string or a valid even-length hex string is emitted unchanged;
/// everything else is wrapped in parentheses without escaping.
pub fn push_pdf_string(out: &mut Vec<u8>, s: &[u8]) {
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

/// Rendered metadata ready for the document finalizer.
pub struct PdfMetaRender {
    pub info_custom: Option<Vec<u8>>,
    pub omit_info: bool,
    pub omit_date: bool,
    pub suppress_ptex: i32,
    pub ptex_underscore: bool,
    pub creation_date: String,
    pub catalog_toks: Option<Vec<u8>>,
    pub names_toks: Option<Vec<u8>>,
    pub openaction: Option<PdfObjId>,
    pub outline: Option<PreparedOutline>,
    pub trailer_toks: Option<Vec<u8>>,
    /// Final 32-uppercase-hex `/ID` bytes, or `None` when `\pdftrailerid{}`
    /// suppressed the entry.
    pub trailer_id: Option<Vec<u8>>,
}

/// `pdf_print_info` (`pdftex.web:20331-20378`).  Key presence is tested on
/// the rendered custom bytes with the source `substr_of_str` semantics.
pub fn info_body(data: &PdfMetaRender, pdftex_banner: &[u8]) -> Vec<u8> {
    let custom = data.info_custom.as_deref().unwrap_or(b"");
    let producer_given = substr_of_str(b"/Producer", custom);
    let creator_given = substr_of_str(b"/Creator", custom);
    let creation_given = substr_of_str(b"/CreationDate", custom);
    let moddate_given = substr_of_str(b"/ModDate", custom);
    let trapped_given = substr_of_str(b"/Trapped", custom);

    let mut out = b"<<\n".to_vec();
    if !producer_given {
        out.extend_from_slice(
            format!(
                "/Producer (pdfTeX-{}.{}.{})\n",
                crate::pdfutil::PDFTEX_VERSION / 100,
                crate::pdfutil::PDFTEX_VERSION % 100,
                crate::pdfutil::PDFTEX_REVISION
            )
            .as_bytes(),
        );
    }
    if !custom.is_empty() {
        out.extend_from_slice(custom);
        out.push(b'\n');
    }
    if !creator_given {
        out.extend_from_slice(b"/Creator (TeX)\n");
    }
    if !data.omit_date {
        if !creation_given {
            out.extend_from_slice(format!("/CreationDate ({})\n", data.creation_date).as_bytes());
        }
        if !moddate_given {
            out.extend_from_slice(format!("/ModDate ({})\n", data.creation_date).as_bytes());
        }
    }
    if !trapped_given {
        out.extend_from_slice(b"/Trapped /False\n");
    }
    // `pdf_suppress_ptex_info mod 2 = 0`.
    if data.suppress_ptex & 1 == 0 {
        let key = if data.ptex_underscore {
            b"/PTEX_Fullbanner ".as_slice()
        } else {
            b"/PTEX.Fullbanner ".as_slice()
        };
        out.extend_from_slice(key);
        push_pdf_string(&mut out, pdftex_banner);
        out.push(b'\n');
    }
    out.extend_from_slice(b">>");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concat_tokens_keeps_the_source_separatorless_join() {
        let mut dst = None;
        concat_tokens(&mut dst, TokenList::default());
        assert!(dst.is_some(), "null + empty must stay non-null");
        concat_tokens(
            &mut dst,
            TokenList::new(vec![crate::token::Token::letter(b'A')]),
        );
        concat_tokens(
            &mut dst,
            TokenList::new(vec![crate::token::Token::letter(b'B')]),
        );
        assert_eq!(
            dst.unwrap().as_slice(),
            &[
                crate::token::Token::letter(b'A'),
                crate::token::Token::letter(b'B')
            ]
        );
    }

    #[test]
    fn substr_of_str_ports_the_source_strict_end_bound() {
        assert!(substr_of_str(b"/Producer", b"/Producer (x)\n"));
        assert!(!substr_of_str(b"/Producer", b"/Producer"));
        assert!(substr_of_str(b"", b"abc"));
    }

    #[test]
    fn outline_count_algorithm_closes_an_open_child_list() {
        let mut meta = PdfMetadata::default();
        let make = |object: PdfObjId, count: i32| OutlineEntry {
            object,
            action: PdfObjId(object.0 + 100),
            title: PdfObjId(object.0 + 200),
            count,
            parent: None,
            prev: None,
            next: None,
            first: None,
            last: None,
            attr: None,
        };
        for (object, count) in [
            (PdfObjId(10), 2),
            (PdfObjId(20), 0),
            (PdfObjId(30), -1),
            (PdfObjId(40), 0),
            (PdfObjId(50), 0),
        ] {
            meta.outlines.insert(object, make(object, count));
            meta.add_outline(object);
        }
        let prepared = meta.prepare_outline(|_| Vec::new()).unwrap();
        assert_eq!(prepared.count, 4);
        let entry = |id: u32| {
            prepared
                .entries
                .iter()
                .find(|entry| entry.object == PdfObjId(id))
                .unwrap()
        };
        assert_eq!(entry(10).count, 2);
        assert_eq!(entry(30).count, -1);
        assert_eq!(entry(30).prev, Some(PdfObjId(20)));
        assert_eq!(entry(10).last, Some(PdfObjId(30)));
        assert_eq!(entry(20).parent, Some(PdfObjId(10)));
    }
}
