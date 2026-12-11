//! Alignments (`tex.web` §768-812).
//!
//! `\halign`/`\valign` use TeX's exact two-level machinery: a preamble list
//! of tabskip glue and alignrecord nodes, per-row and per-column semantic
//! nests, and a final pass that resolves spanned-column widths before the
//! unset boxes are converted into ordinary hboxes/vboxes.  The alignrecord
//! fields live on [`crate::nodes::UnsetNode`]; span entries are
//! [`crate::nodes::Node::Span`] nodes linked through the normal list field.
//!
//! This is the first coherent alignment slice, not a claim that M2d is
//! complete: alignment inside displayed math, leaders in alignment cells and
//! page-builder interaction remain explicit gaps documented in
//! `docs/trial/M2-ALIGNMENT.md`.

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::nodes::*;
use crate::registry::Registry;
use crate::token::*;
use crate::{LexState, Vm, ALIGNING, NORMAL, V_TEMPLATE};

/// §768: `max_quarterword`.
const MAX_QUARTERWORD: u16 = 255;

/// §768: saved alignment state for one nested alignment.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct AlignStackLevel {
    pub cur_align: Option<NodeId>,
    pub preamble: Option<NodeId>,
    pub cur_span: Option<NodeId>,
    pub cur_loop: Option<NodeId>,
    pub align_state: i32,
    pub cur_head: Option<NodeId>,
    pub cur_tail: Option<NodeId>,
}

/// The constant `omit_template` of §768: one `\endtemplate` token.
fn omit_template() -> TokenList {
    TokenList::new(vec![Token::cs(CsId(FROZEN_END_TEMPLATE as u32))])
}

fn list_append(
    nodes: &mut NodeArena,
    head: &mut Option<NodeId>,
    tail: &mut Option<NodeId>,
    id: NodeId,
) {
    nodes.set_link(id, None);
    match *tail {
        Some(t) => nodes.set_link(t, Some(id)),
        None => *head = Some(id),
    }
    *tail = Some(id);
}

impl Vm {
    // -----------------------------------------------------------------
    // Alignment stack (§768).
    // -----------------------------------------------------------------

    fn push_alignment(&mut self) {
        let level = AlignStackLevel {
            cur_align: self.cur_align,
            preamble: self.preamble,
            cur_span: self.cur_span,
            cur_loop: self.cur_loop,
            align_state: self.align_state,
            cur_head: self.cur_head,
            cur_tail: self.cur_tail,
        };
        self.align_stack.push(level);
        self.cur_head = None;
    }

    fn pop_alignment(&mut self) {
        if let Some(level) = self.align_stack.pop() {
            self.cur_align = level.cur_align;
            self.preamble = level.preamble;
            self.cur_span = level.cur_span;
            self.cur_loop = level.cur_loop;
            self.align_state = level.align_state;
            self.cur_head = level.cur_head;
            self.cur_tail = level.cur_tail;
        }
    }

    // -----------------------------------------------------------------
    // Alignrecord helpers.  These are the typed equivalents of TeX's
    // `u_part`, `v_part`, `extra_info` and `info` fields (§768).
    // -----------------------------------------------------------------

    fn align_record(&self, id: NodeId) -> Option<&UnsetNode> {
        match self.nodes.get(id) {
            Some(Node::Unset(u)) => Some(u),
            _ => None,
        }
    }

    fn align_record_mut(&mut self, id: NodeId) -> Option<&mut UnsetNode> {
        match self.nodes.get_mut(id) {
            Some(Node::Unset(u)) => Some(u),
            _ => None,
        }
    }

    fn align_extra(&self, id: NodeId) -> i32 {
        self.align_record(id).map(|u| u.align_extra).unwrap_or(0)
    }

    fn set_align_extra(&mut self, id: NodeId, value: i32) {
        if let Some(u) = self.align_record_mut(id) {
            u.align_extra = value;
        }
    }

    fn align_width(&self, id: NodeId) -> i32 {
        self.align_record(id).map(|u| u.width).unwrap_or(0)
    }

    fn set_align_width(&mut self, id: NodeId, value: i32) {
        if let Some(u) = self.align_record_mut(id) {
            u.width = value;
        }
    }

    fn span_head(&self, id: NodeId) -> Option<NodeId> {
        self.align_record(id).and_then(|u| u.span_head)
    }

    fn set_span_head(&mut self, id: NodeId, value: Option<NodeId>) {
        if let Some(u) = self.align_record_mut(id) {
            u.span_head = value;
        }
    }

    fn span_node(&self, id: NodeId) -> Option<(i32, u16)> {
        match self.nodes.get(id) {
            Some(Node::Span { width, span }) => Some((*width, *span)),
            _ => None,
        }
    }

    fn set_span_width(&mut self, id: NodeId, width: i32) {
        if let Some(Node::Span { width: w, .. }) = self.nodes.get_mut(id) {
            *w = width;
        }
    }

    fn set_span_count(&mut self, id: NodeId, count: u16) {
        if let Some(Node::Span { span, .. }) = self.nodes.get_mut(id) {
            *span = count;
        }
    }

    fn span_width(&self, id: NodeId) -> i32 {
        self.span_node(id).map(|(w, _)| w).unwrap_or(0)
    }

    // -----------------------------------------------------------------
    // §768: init_align.
    // -----------------------------------------------------------------

    pub(crate) fn init_align(&mut self) {
        let entry_mode = self.mode;
        let display = entry_mode == MMODE;
        let save_cs = self.cur_cs;
        let entry_prev_depth = if display {
            // §768: `prev_depth:=nest[nest_ptr-2].aux_field.sc` — the
            // enclosing vertical level, not the display-math level.
            self.nest
                .last()
                .map(|n| n.prev_depth)
                .unwrap_or(IGNORE_DEPTH)
        } else {
            self.cur_list.prev_depth
        };
        let entry_space_factor = self.cur_list.space_factor;
        // §768: `Check for improper alignment in displayed math`.
        if display
            && (self.cur_list.head.is_some() || self.cur_list.incompleat_noad.is_some())
        {
            self.print_err("Improper ");
            self.print_esc("halign");
            self.print_str(" inside $$'s");
            self.help(&[
                "Displays can use special alignments (like \\eqalignno)",
                "only if nothing but the alignment itself is between $$'s.",
                "So I've deleted the formulas that preceded this alignment.",
            ]);
            self.error();
            self.flush_math();
        }
        self.push_alignment();
        self.align_state = -1_000_000;
        self.push_nest();
        // §768: displayed math always becomes restricted vertical mode
        // (-vmode); only an outer (positive) mode is otherwise negated.
        // Internal vertical or horizontal mode already has the restricted
        // sign.
        let target = if display {
            -VMODE
        } else if entry_mode > 0 {
            -entry_mode
        } else {
            entry_mode
        };
        self.mode = target;
        self.cur_list.mode = target;
        if target == -VMODE {
            // TeX: "In vertical modes, prev_depth already has the correct
            // value."  Our push_nest uses ignore_depth, so restore it here.
            self.cur_list.prev_depth = entry_prev_depth;
        } else if target == -HMODE {
            self.cur_list.space_factor = entry_space_factor;
        }
        self.scan_spec(ALIGN_GROUP, false);
        self.scan_preamble(save_cs);
        self.new_save_level(ALIGN_GROUP);
        let every_cr = self.eqtb.toks_par(EVERY_CR_LOC);
        if !every_cr.is_empty() {
            self.begin_token_list(every_cr, EVERY_CR_TEXT);
        }
        self.align_peek();
    }

    /// §768: scan the preamble and record it.  `save_cs` is
    /// `warning_index` during the scan ("preamble of \halign").
    fn scan_preamble(&mut self, save_cs: CsId) {
        self.preamble = None;
        self.cur_align = None;
        self.cur_loop = None;
        self.scanner_status = ALIGNING;
        self.warning_index = save_cs;
        self.align_state = -1_000_000;

        let mut head = None;
        let mut tail = None;
        loop {
            let glue = self.new_param_glue(TAB_SKIP_CODE);
            list_append(&mut self.nodes, &mut head, &mut tail, glue);
            self.cur_align = Some(glue);
            if self.cur_cmd == CAR_RET || self.done {
                break;
            }
            let u_part = self.scan_template_u();
            if self.done {
                break;
            }
            let rec = self.nodes.alloc(Node::Unset(UnsetNode {
                width: NULL_FLAG,
                height: 0,
                depth: 0,
                shift: 0,
                list: None,
                glue_stretch: 0,
                glue_shrink: 0,
                glue_order: NORMAL,
                glue_sign: NORMAL,
                span_count: 0,
                align_extra: 0,
                u_part: Some(u_part),
                v_part: None,
                span_head: None,
            }));
            list_append(&mut self.nodes, &mut head, &mut tail, rec);
            self.cur_align = Some(rec);
            let v_part = self.scan_template_v();
            if let Some(u) = self.align_record_mut(rec) {
                u.v_part = Some(v_part);
            }
            if self.done {
                break;
            }
        }
        self.preamble = head;
        self.scanner_status = NORMAL;
    }

    /// §768: `get_preamble_token`.
    fn get_preamble_token(&mut self) {
        loop {
            self.get_token();
            while self.cur_cmd == TAB_MARK && self.cur_chr == SPAN_CODE {
                self.get_token();
                if self.cur_cmd > MAX_COMMAND {
                    self.expand();
                    if self.done {
                        return;
                    }
                    self.get_token();
                }
            }
            if self.cur_cmd == ENDV {
                self.fatal_error("(interwoven alignment preambles are not allowed)");
                return;
            }
            if self.cur_cmd == ASSIGN_GLUE && self.cur_chr as usize == TAB_SKIP_CODE {
                self.scan_optional_equals();
                let spec = self.scan_glue(crate::scan::ValueLevel::Glue);
                let global = self.eqtb.int_par(GLOBAL_DEFS_CODE) > 0;
                self.assign_glue_par(TAB_SKIP_CODE, spec, global, false);
                continue;
            }
            return;
        }
    }

    /// §768: scan the template \<u_j>.  Spaces at the beginning are
    /// eliminated; the first `#` ends the template.
    fn scan_template_u(&mut self) -> TokenList {
        let mut tokens = Vec::new();
        loop {
            self.get_preamble_token();
            if self.done {
                break;
            }
            if self.cur_cmd == MAC_PARAM {
                break;
            }
            if self.cur_cmd <= CAR_RET && self.cur_cmd >= TAB_MARK && self.align_state == -1_000_000
            {
                if tokens.is_empty() && self.cur_loop.is_none() && self.cur_cmd == TAB_MARK {
                    self.cur_loop = self.cur_align;
                } else {
                    self.print_err("Missing # inserted in alignment preamble");
                    self.help(&[
                        "There should be exactly one # between &'s, when an",
                        "\\halign or \\valign is being set up. In this case you had",
                        "none, so I've put one in; maybe that will work.",
                    ]);
                    self.back_error();
                    break;
                }
            } else if self.cur_cmd != SPACER || !tokens.is_empty() {
                tokens.push(self.cur_tok);
            }
        }
        TokenList::new(tokens)
    }

    /// §768: scan the template \<v_j>, ending with a frozen `\endtemplate`.
    fn scan_template_v(&mut self) -> TokenList {
        let mut tokens = Vec::new();
        loop {
            self.get_preamble_token();
            if self.done {
                break;
            }
            if self.cur_cmd <= CAR_RET && self.cur_cmd >= TAB_MARK && self.align_state == -1_000_000
            {
                break;
            }
            if self.cur_cmd == MAC_PARAM {
                self.print_err("Only one # is allowed per tab");
                self.help(&[
                    "There should be exactly one # between &'s, when an",
                    "\\halign or \\valign is being set up. In this case you had",
                    "more than one, so I'm ignoring all but the first.",
                ]);
                self.error();
                continue;
            }
            tokens.push(self.cur_tok);
        }
        tokens.push(Token::cs(CsId(FROZEN_END_TEMPLATE as u32)));
        TokenList::new(tokens)
    }

    /// §768: `align_peek`.  Called after `\cr` (and after `\everycr`) to
    /// choose the next row, a `\noalign` group, or the end of the alignment.
    pub(crate) fn align_peek(&mut self) {
        loop {
            self.align_state = 1_000_000;
            self.get_next_nonblank();
            if self.done {
                return;
            }
            if self.cur_cmd == NO_ALIGN {
                self.scan_left_brace();
                self.new_save_level(NO_ALIGN_GROUP);
                if self.mode == -VMODE {
                    self.normal_paragraph();
                }
                return;
            }
            if self.cur_cmd == RIGHT_BRACE {
                self.fin_align();
                return;
            }
            if self.cur_cmd == CAR_RET && self.cur_chr == CR_CR_CODE {
                continue; // ignore \crcr
            }
            self.init_row();
            self.init_col();
            return;
        }
    }

    fn get_next_nonblank(&mut self) {
        loop {
            self.get_x_or_protected();
            if self.cur_cmd != SPACER || self.done {
                break;
            }
        }
    }

    /// §768: `init_row`.
    fn init_row(&mut self) {
        let alignment_mode = self.mode;
        self.push_nest();
        let row_mode = -(HMODE + VMODE) - alignment_mode;
        self.mode = row_mode;
        self.cur_list.mode = row_mode;
        if row_mode == -HMODE {
            self.cur_list.space_factor = 0;
        } else {
            self.cur_list.prev_depth = 0;
        }
        let Some(first_glue) = self.preamble else {
            self.fatal_error("(this can't happen: empty alignment preamble)");
            return;
        };
        let spec = match self.nodes.get(first_glue) {
            Some(Node::Glue { spec, .. }) => *spec,
            _ => GlueSpec::default(),
        };
        let glue = self.nodes.alloc(Node::Glue {
            spec,
            subtype: TAB_SKIP_CODE as u8 + 1,
            leader: None,
        });
        self.tail_append(glue);
        self.cur_align = self.nodes.link(first_glue);
        self.cur_tail = self.cur_head;
        let cur_align = self.cur_align;
        self.init_span(cur_align);
    }

    /// §768: `init_span`.
    fn init_span(&mut self, p: Option<NodeId>) {
        let mode = self.mode;
        self.push_nest();
        self.mode = mode;
        self.cur_list.mode = mode;
        if mode == -HMODE {
            self.cur_list.space_factor = 1000;
        } else {
            self.cur_list.prev_depth = IGNORE_DEPTH;
            self.normal_paragraph();
        }
        self.cur_span = p;
    }

    /// §768: `init_col`.
    fn init_col(&mut self) {
        let Some(cur_align) = self.cur_align else {
            self.fatal_error("(interwoven alignment preambles are not allowed)");
            return;
        };
        let cmd = self.cur_cmd as i32;
        self.set_align_extra(cur_align, cmd);
        if self.cur_cmd == OMIT {
            self.align_state = 0;
        } else {
            self.back_input();
            let u_part = self
                .align_record(cur_align)
                .and_then(|u| u.u_part.clone())
                .unwrap_or_default();
            self.begin_token_list(u_part, U_TEMPLATE);
        }
    }

    /// `get_next`'s §768 hook: an alignment entry has just ended, so insert
    /// the \<v_j> template and retry the current delimiter token.
    pub(crate) fn insert_v_template(&mut self) {
        if self.scanner_status == ALIGNING || self.cur_align.is_none() {
            self.fatal_error("(interwoven alignment preambles are not allowed)");
            return;
        }
        let cur_align = self.cur_align.expect("checked above");
        let saved_cmd = self.align_extra(cur_align);
        let separator = self.cur_chr;
        self.set_align_extra(cur_align, separator);
        if saved_cmd == OMIT as i32 {
            self.begin_token_list(omit_template(), V_TEMPLATE);
        } else {
            let v_part = self
                .align_record(cur_align)
                .and_then(|u| u.v_part.clone())
                .unwrap_or_default();
            self.begin_token_list(v_part, V_TEMPLATE);
        }
        self.align_state = 1_000_000;
    }

    /// §768: `do_endv` — an `\endtemplate` reached `main_control`.
    pub(crate) fn do_endv(&mut self) {
        if !self.inside_v_template() {
            self.fatal_error("(interwoven alignment preambles are not allowed)");
            return;
        }
        if self.eqtb.cur_group == ALIGN_GROUP {
            self.end_graf();
            if self.fin_col() {
                self.fin_row();
            }
        } else {
            self.off_save();
        }
    }

    fn inside_v_template(&self) -> bool {
        let mut i = self.input_stack.len();
        while i > 0 {
            i -= 1;
            let level = &self.input_stack[i];
            if level.index == V_TEMPLATE {
                return level.state == LexState::TokenList;
            }
            if !(level.state == LexState::TokenList && level.loc >= level.token_list_len()) {
                return false;
            }
        }
        false
    }

    /// §768: `fin_col`.  Returns true when the row, as well as the column,
    /// has ended.
    fn fin_col(&mut self) -> bool {
        let Some(cur_align) = self.cur_align else {
            self.fatal_error("(this can't happen: endv without current column)");
            return false;
        };
        let Some(q_glue) = self.nodes.link(cur_align) else {
            self.fatal_error("(this can't happen: endv at end of preamble)");
            return false;
        };
        if self.align_state < 500_000 {
            self.fatal_error("(interwoven alignment preambles are not allowed)");
            return false;
        }
        let mut p = self.nodes.link(q_glue);
        if p.is_none() && self.align_extra(cur_align) < CR_CODE {
            if self.cur_loop.is_some() {
                p = self.lengthen_preamble(q_glue);
            } else {
                self.print_err("Extra alignment tab has been changed to ");
                self.print_esc("cr");
                self.help(&[
                    "You have given more \\span or & marks than there were",
                    "in the preamble to the \\halign or \\valign now in progress.",
                    "So I'll assume that you meant to type \\cr instead.",
                ]);
                self.set_align_extra(cur_align, CR_CODE);
                self.error();
            }
        }
        if self.align_extra(cur_align) != SPAN_CODE {
            self.unsave();
            self.new_save_level(ALIGN_GROUP);
            self.package_unset_column(cur_align);
            if self.done {
                return false;
            }
            // Copy the tabskip glue between columns.
            let spec = match self.nodes.get(q_glue) {
                Some(Node::Glue { spec, .. }) => *spec,
                _ => GlueSpec::default(),
            };
            let glue = self.nodes.alloc(Node::Glue {
                spec,
                subtype: TAB_SKIP_CODE as u8 + 1,
                leader: None,
            });
            self.tail_append(glue);
            if self.align_extra(cur_align) >= CR_CODE {
                return true;
            }
            self.init_span(p);
        }
        self.align_state = 1_000_000;
        self.get_next_nonblank();
        self.cur_align = p;
        self.init_col();
        false
    }

    /// §768: lengthen a periodic preamble and return the new alignrecord.
    fn lengthen_preamble(&mut self, left_glue: NodeId) -> Option<NodeId> {
        let rec = self.nodes.alloc(Node::Unset(UnsetNode {
            width: NULL_FLAG,
            height: 0,
            depth: 0,
            shift: 0,
            list: None,
            glue_stretch: 0,
            glue_shrink: 0,
            glue_order: NORMAL,
            glue_sign: NORMAL,
            span_count: 0,
            align_extra: 0,
            u_part: None,
            v_part: None,
            span_head: None,
        }));
        // Append the new alignrecord to the preamble: q is the trailing
        // tabskip glue after the last recorded column.
        self.nodes.set_link(left_glue, Some(rec));
        let cur_loop = self.cur_loop?;
        // cur_loop is the tabskip glue before the row of templates to copy.
        let source = self.nodes.link(cur_loop).unwrap_or(rec);
        let (u, v) = match self.nodes.get(source) {
            Some(Node::Unset(u)) => (u.u_part.clone(), u.v_part.clone()),
            _ => (None, None),
        };
        if let Some(u_rec) = self.align_record_mut(rec) {
            u_rec.u_part = u;
            u_rec.v_part = v;
        }
        let after = self.nodes.link(source); // tabskip glue after the source
        let spec = match after.and_then(|g| self.nodes.get(g)) {
            Some(Node::Glue { spec, .. }) => *spec,
            _ => GlueSpec::default(),
        };
        let glue = self.nodes.alloc(Node::Glue {
            spec,
            subtype: TAB_SKIP_CODE as u8 + 1,
            leader: None,
        });
        self.nodes.set_link(rec, Some(glue));
        // TeX leaves cur_loop at that following tabskip glue.
        self.cur_loop = after;
        Some(rec)
    }

    /// §768: package the current column into an unset box, record its
    /// natural width and its span entry, then append it to the row list.
    fn package_unset_column(&mut self, cur_align: NodeId) {
        let list = self.take_current_list();
        let (total_stretch, total_shrink) = self.glue_totals(list);
        let horizontal = self.mode == -HMODE;
        // §768: `adjust_tail:=cur_tail; u:=hpack(...)` collects mark,
        // insertion and adjustment nodes from the cell (and its adjusted
        // hboxes) into the alignment's adjustment list.
        self.adjust_active = true;
        self.adjust_head = self.cur_head;
        self.adjust_tail = self.cur_tail;
        let boxed = if horizontal {
            self.hpack(list, 0, PackMode::Additional)
        } else {
            self.vpack(list, 0, PackMode::Additional, 0)
        };
        self.cur_head = self.adjust_head;
        self.cur_tail = self.adjust_tail;
        self.adjust_active = false;
        self.adjust_head = None;
        self.adjust_tail = None;
        let (width, height, depth, shift, cell_list) = match self.nodes.get(boxed) {
            Some(Node::HList(b)) | Some(Node::VList(b)) => {
                (b.width, b.height, b.depth, b.shift, b.list)
            }
            _ => (0, 0, 0, 0, None),
        };
        let w = if horizontal { width } else { height };
        let n = if self.cur_span != Some(cur_align) {
            self.update_span_width(cur_align, w)
        } else {
            if w > self.align_width(cur_align) {
                self.set_align_width(cur_align, w);
            }
            0
        };
        let stretch_order = leading_order(&total_stretch);
        let shrink_order = leading_order(&total_shrink);
        let unset = UnsetNode {
            width,
            height,
            depth,
            shift,
            list: cell_list,
            glue_stretch: total_stretch[stretch_order as usize],
            glue_shrink: total_shrink[shrink_order as usize],
            glue_order: stretch_order,
            glue_sign: shrink_order,
            span_count: n,
            align_extra: 0,
            u_part: None,
            v_part: None,
            span_head: None,
        };
        self.nodes.replace_node(boxed, Node::Unset(unset));
        self.pop_nest();
        self.tail_append(boxed);
    }

    /// §768: `<Update width entry for spanned columns>`.
    fn update_span_width(&mut self, cur_align: NodeId, w: i32) -> u16 {
        let mut n: u16 = 0; // min_quarterword
        let mut q = self.cur_span;
        loop {
            n = n.saturating_add(1);
            let Some(rec) = q else {
                self.fatal_error("(this can't happen: span traversal)");
                return 0;
            };
            let Some(glue) = self.nodes.link(rec) else {
                self.fatal_error("(this can't happen: span traversal)");
                return 0;
            };
            q = self.nodes.link(glue);
            if q == Some(cur_align) {
                break;
            }
            if n > MAX_QUARTERWORD {
                self.fatal_error("(this can't happen: 256 spans)");
                return 0;
            }
        }
        // Find the insertion point in the starting column's span list.
        let mut prev: Option<NodeId> = None;
        let mut cur = self.span_head(self.cur_span.unwrap_or(cur_align));
        while let Some(node) = cur {
            let count = self.span_node(node).map(|(_, c)| c).unwrap_or(0);
            if count < n {
                prev = Some(node);
                cur = self.nodes.link(node);
            } else {
                break;
            }
        }
        let next_count = cur
            .and_then(|node| self.span_node(node).map(|(_, c)| c))
            .unwrap_or(MAX_QUARTERWORD + 1);
        if next_count > n {
            let span = self.nodes.alloc(Node::Span { width: w, span: n });
            self.nodes.set_link(span, cur);
            match prev {
                Some(node) => self.nodes.set_link(node, Some(span)),
                None => self.set_span_head(self.cur_span.unwrap_or(cur_align), Some(span)),
            }
        } else if let Some(node) = cur {
            if w > self.span_width(node) {
                self.set_span_width(node, w);
            }
        }
        n
    }

    /// §768: `fin_row`.
    fn fin_row(&mut self) {
        let list = self.take_current_list();
        let horizontal = self.mode == -HMODE;
        let packed = if horizontal {
            self.hpack(list, 0, PackMode::Additional)
        } else {
            self.vpack(list, 0, PackMode::Additional, 0)
        };
        self.pop_nest();
        if horizontal {
            self.append_to_vlist(packed);
            if let Some(head) = self.cur_head.take() {
                self.append_list(Some(head));
            }
            self.cur_tail = None;
        } else {
            self.tail_append(packed);
            self.cur_list.space_factor = 1000;
        }
        self.make_row_unset(packed);
        let every_cr = self.eqtb.toks_par(EVERY_CR_LOC);
        if !every_cr.is_empty() {
            self.begin_token_list(every_cr, EVERY_CR_TEXT);
        }
        self.align_peek();
    }

    fn make_row_unset(&mut self, packed: NodeId) {
        let (width, height, depth, shift, list, sign, order) = match self.nodes.get(packed) {
            Some(Node::HList(b)) | Some(Node::VList(b)) => (
                b.width,
                b.height,
                b.depth,
                b.shift,
                b.list,
                b.glue_sign,
                b.glue_order,
            ),
            _ => (0, 0, 0, 0, None, NORMAL, NORMAL as u8),
        };
        let unset = UnsetNode {
            width,
            height,
            depth,
            shift,
            list,
            glue_stretch: 0,
            glue_shrink: 0,
            glue_order: order,
            glue_sign: sign,
            span_count: 0,
            align_extra: 0,
            u_part: None,
            v_part: None,
            span_head: None,
        };
        // Change the node's type in place, exactly as TeX's
        // `type(p):=unset_node`; its list link is preserved.
        self.nodes.replace_node(packed, Node::Unset(unset));
    }

    // -----------------------------------------------------------------
    // §768: fin_align.
    // -----------------------------------------------------------------

    fn fin_align(&mut self) {
        if self.eqtb.cur_group != ALIGN_GROUP {
            self.fatal_error("(this can't happen: align1)");
            return;
        }
        self.unsave();
        if self.eqtb.cur_group != ALIGN_GROUP {
            self.fatal_error("(this can't happen: align0)");
            return;
        }
        self.unsave();
        let (spec_code, spec_val) = self.box_specs.pop().unwrap_or((1, 0));
        let mode = PackMode::from_spec_code(spec_code);
        let display = self.nest.last().map(|n| n.mode) == Some(MMODE);
        let o = if display {
            self.eqtb.dimen_par(DISPLAY_INDENT_CODE)
        } else {
            0
        };
        let horizontal = self.mode == -VMODE;

        self.finish_preamble();
        self.pack_begin_line = -self.cur_list.mode_line;
        let overfull_rule = self.eqtb.dimen_par(OVERFULL_RULE_CODE);
        let preamble = self.preamble;
        let prototype = if horizontal {
            self.eqtb.set_dimen_par(OVERFULL_RULE_CODE, 0);
            let p = self.hpack(preamble, spec_val, mode);
            self.eqtb.set_dimen_par(OVERFULL_RULE_CODE, overfull_rule);
            p
        } else {
            // In \valign the column sizes are heights.
            let mut q = preamble.and_then(|p| self.nodes.link(p));
            while let Some(rec) = q {
                let width = self.align_width(rec);
                if let Some(u) = self.align_record_mut(rec) {
                    u.height = width;
                    u.width = 0;
                }
                q = self.nodes.link(rec).and_then(|g| self.nodes.link(g));
            }
            let p = self.vpack(preamble, spec_val, mode, 0);
            let mut q = preamble.and_then(|p| self.nodes.link(p));
            while let Some(rec) = q {
                let height = self.align_record(rec).map(|u| u.height).unwrap_or(0);
                if let Some(u) = self.align_record_mut(rec) {
                    u.width = height;
                    u.height = 0;
                }
                q = self.nodes.link(rec).and_then(|g| self.nodes.link(g));
            }
            p
        };
        self.pack_begin_line = 0;

        self.set_alignment_glue(prototype, o, horizontal, display);

        self.nodes.flush_node_list(Some(prototype));
        self.pop_alignment();
        // fin_align: preserve aux from the finished alignment across pop_nest.
        let prev_depth = self.cur_list.prev_depth;
        let space_factor = self.cur_list.space_factor;
        let list = self.take_current_list();
        self.pop_nest();
        if self.mode == MMODE {
            // §768 `<Finish an alignment in a display>`.
            self.finish_alignment_in_display(list, prev_depth);
            return;
        }
        if self.mode.abs() == VMODE {
            self.cur_list.prev_depth = prev_depth;
        } else if self.mode.abs() == HMODE {
            self.cur_list.space_factor = space_factor;
        }
        self.append_list(list);
        // §812: `if mode=vmode then build_page` (external vertical mode
        // only; an alignment inside a vbox must not drain the main page).
        if self.mode == VMODE {
            self.build_page();
        }
    }

    /// §768 `<Finish an alignment in a display>`.  Called after the
    /// alignment nest has been popped, with the enclosing display-math level
    /// current and `list` (TeX's `p`..`q`) its finished rows.
    fn finish_alignment_in_display(&mut self, list: Option<NodeId>, aux_prev_depth: i32) {
        self.do_assignments();
        if self.done {
            return;
        }
        if self.cur_cmd != MATH_SHIFT {
            self.print_err("Missing $$ inserted");
            self.help(&[
                "Displays can use special alignments (like \\eqalignno)",
                "only if nothing but the alignment itself is between $$'s.",
            ]);
            self.back_error();
        } else {
            self.check_another_dollar();
        }
        // pdftex.web: `flush_node_list(LR_box)` destroys the display's
        // prototype box.  That prototype only exists for pdfTeX's
        // pre-display-direction machinery; this engine has no LR box, so
        // there is nothing to flush.
        self.pop_nest();
        let pre_pen = self.eqtb.int_par(PRE_DISPLAY_PENALTY_CODE);
        let pen = self.nodes.alloc(Node::Penalty { penalty: pre_pen });
        self.tail_append(pen);
        let glue = self.new_param_glue(ABOVE_DISPLAY_SKIP_CODE);
        self.tail_append(glue);
        self.append_list(list);
        let post_pen = self.eqtb.int_par(POST_DISPLAY_PENALTY_CODE);
        let pen = self.nodes.alloc(Node::Penalty { penalty: post_pen });
        self.tail_append(pen);
        let glue = self.new_param_glue(BELOW_DISPLAY_SKIP_CODE);
        self.tail_append(glue);
        self.cur_list.prev_depth = aux_prev_depth;
        self.resume_after_display();
    }

    /// §768: dismantle the preamble: destroy templates, resolve spanned
    /// widths into column widths, and turn alignrecords into unset boxes.
    fn finish_preamble(&mut self) {
        let Some(preamble) = self.preamble else {
            return;
        };
        let mut q = self.nodes.link(preamble);
        while let Some(rec) = q {
            let p = self.nodes.link(rec).and_then(|g| self.nodes.link(g));
            if let Some(u) = self.align_record_mut(rec) {
                u.u_part = None;
                u.v_part = None;
            }
            if self.align_width(rec) == NULL_FLAG {
                self.set_align_width(rec, 0);
                if let Some(glue) = self.nodes.link(rec) {
                    if let Some(Node::Glue { spec, .. }) = self.nodes.get_mut(glue) {
                        *spec = GlueSpec::shared_zero();
                    }
                }
            }
            if self.span_head(rec).is_some() {
                match p {
                    Some(target) => self.merge_span_widths(rec, target),
                    None => {
                        // Invalid input only; TeX would dereference null
                        // here.  Free the source spans so the arena stays
                        // consistent and report nothing (there is no TeX
                        // diagnostic for this impossible state).
                        let spans = self.span_head(rec);
                        self.set_span_head(rec, None);
                        self.nodes.flush_node_list(spans);
                    }
                }
            }
            if let Some(u) = self.align_record_mut(rec) {
                u.height = 0;
                u.depth = 0;
                u.glue_order = NORMAL;
                u.glue_sign = NORMAL;
                u.glue_stretch = 0;
                u.glue_shrink = 0;
                u.span_count = 0;
            }
            q = p;
        }
    }

    /// §768: `<Merge the widths in the span nodes of q with those of p>`.
    /// The target list is TeX's `info` chain rooted at the p alignrecord:
    /// conceptually p itself (whose width is w_jj), then its span nodes.
    fn merge_span_widths(&mut self, q: NodeId, p: NodeId) {
        let Some(mut r) = self.span_head(q) else {
            return;
        };
        let tabskip_width = self.nodes.link(q).map_or(0, |g| match self.nodes.get(g) {
            Some(Node::Glue { spec, .. }) => spec.width,
            _ => 0,
        });
        let t = self.align_width(q) + tabskip_width;
        let mut s: Option<NodeId> = None; // end_span sentinel
        let mut n: i32 = 1; // min_quarterword + 1
        loop {
            let width = self.span_width(r) - t;
            self.set_span_width(r, width);
            let next_source = self.nodes.link(r);
            // Advance the target pointer while this source span reaches
            // beyond the next target span.
            while self.span_node(r).map(|(_, c)| c as i32).unwrap_or(0) > n {
                let first = self.target_next(s, p);
                s = first;
                let second = self.target_next(s, p);
                n = self.target_count(second) + 1;
            }
            let next = self.target_next(s, p);
            let count = self.span_node(r).map(|(_, c)| c as i32).unwrap_or(0);
            // §768 compares `link(r) < n`; equal counts widen the target
            // entry (including width(w_jj) when the target is the
            // alignrecord itself, i.e. the `end_span` sentinel case).
            if count < n {
                match s {
                    None => {
                        let head = self.span_head(p);
                        self.nodes.set_link(r, head);
                        self.set_span_head(p, Some(r));
                    }
                    Some(id) if id == p => {
                        let head = self.span_head(p);
                        self.nodes.set_link(r, head);
                        self.set_span_head(p, Some(r));
                    }
                    Some(id) => {
                        let after = self.nodes.link(id);
                        self.nodes.set_link(r, after);
                        self.nodes.set_link(id, Some(r));
                    }
                }
                let new_count = count.saturating_sub(1).max(0) as u16;
                self.set_span_count(r, new_count);
                s = Some(r);
            } else {
                // Equal counts: keep the larger width in the target entry.
                let target = next.expect("equal span count without a target node");
                let w = self.span_width(r);
                if target == p {
                    if w > self.align_width(p) {
                        self.set_align_width(p, w);
                    }
                } else if w > self.span_width(target) {
                    self.set_span_width(target, w);
                }
                self.nodes.free_node(r);
            }
            match next_source {
                Some(next) => r = next,
                None => break,
            }
        }
        self.set_span_head(q, None);
    }

    /// TeX's `info(s)` in the span merge.  `None` is `end_span` and points at
    /// the target alignrecord `p` before its span list.
    fn target_next(&self, s: Option<NodeId>, p: NodeId) -> Option<NodeId> {
        match s {
            None => Some(p),
            Some(id) if id == p => self.span_head(p),
            Some(id) => self.nodes.link(id),
        }
    }

    fn target_count(&self, s: Option<NodeId>) -> i32 {
        match s {
            None => MAX_QUARTERWORD as i32 + 1,
            Some(id) => self
                .span_node(id)
                .map(|(_, c)| c as i32)
                .unwrap_or(MAX_QUARTERWORD as i32 + 1),
        }
    }

    /// §768: `<Package the preamble list...>` then `<Set the glue in all
    /// the unset boxes of the current list>`.
    fn set_alignment_glue(
        &mut self,
        prototype: NodeId,
        o: i32,
        horizontal: bool,
        display: bool,
    ) {
        let Some((
            proto_width,
            proto_height,
            proto_depth,
            proto_sign,
            proto_order,
            proto_set,
            proto_list,
        )) = (match self.nodes.get(prototype) {
            Some(Node::HList(b)) | Some(Node::VList(b)) => Some((
                b.width,
                b.height,
                b.depth,
                b.glue_sign,
                b.glue_order,
                b.glue_set,
                b.list,
            )),
            _ => None,
        })
        else {
            self.fatal_error("(this can't happen: alignment prototype is not a box)");
            return;
        };
        let _ = proto_list;

        let mut prev: Option<NodeId> = None;
        let mut q = self.cur_list.head;
        while let Some(node) = q {
            let next = self.nodes.link(node);
            match self.nodes.get(node) {
                Some(Node::Unset(_)) => {
                    self.set_unset_row(
                        node,
                        prototype,
                        o,
                        horizontal,
                        proto_width,
                        proto_height,
                        proto_sign,
                        proto_order,
                        proto_set,
                        display,
                    );
                }
                Some(Node::Rule {
                    width,
                    height,
                    depth,
                }) => {
                    let mut w = *width;
                    let mut h = *height;
                    let mut d = *depth;
                    if w == NULL_FLAG {
                        w = proto_width;
                    }
                    if h == NULL_FLAG {
                        h = proto_height;
                    }
                    if d == NULL_FLAG {
                        d = proto_depth;
                    }
                    if let Some(Node::Rule {
                        width,
                        height,
                        depth,
                    }) = self.nodes.get_mut(node)
                    {
                        *width = w;
                        *height = h;
                        *depth = d;
                    }
                    if o != 0 {
                        // §768: detach the rule, hpack it alone, shift the
                        // one-node hbox, and put it back at the same place.
                        self.nodes.set_link(node, None);
                        let wrapped = self.hpack(Some(node), 0, PackMode::Additional);
                        if let Some(Node::HList(b)) = self.nodes.get_mut(wrapped) {
                            b.shift = o;
                        }
                        self.nodes.set_link(wrapped, next);
                        match prev {
                            Some(p) => self.nodes.set_link(p, Some(wrapped)),
                            None => self.cur_list.head = Some(wrapped),
                        }
                        prev = Some(wrapped);
                        q = next;
                        continue;
                    }
                }
                _ => {}
            }
            prev = Some(node);
            q = next;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn set_unset_row(
        &mut self,
        row: NodeId,
        _prototype: NodeId,
        o: i32,
        horizontal: bool,
        proto_width: i32,
        proto_height: i32,
        proto_sign: u8,
        proto_order: u8,
        proto_set: f64,
        display: bool,
    ) {
        let Some((width, height, depth, list, _sign, _order)) = (match self.nodes.get(row) {
            Some(Node::Unset(u)) => Some((
                u.width,
                u.height,
                u.depth,
                u.list,
                u.glue_sign,
                u.glue_order,
            )),
            _ => None,
        }) else {
            return;
        };
        let cell_list = list;
        // TeX: r:=link(list_ptr(q)); s:=link(list_ptr(p)).
        let mut r = cell_list.and_then(|g| self.nodes.link(g));
        let prototype_cells = match self.nodes.get(_prototype) {
            Some(Node::HList(b)) | Some(Node::VList(b)) => b.list,
            _ => None,
        };
        let mut s = prototype_cells.and_then(|g| self.nodes.link(g));
        while let Some(cell) = r {
            let next_cell = self.nodes.link(cell).and_then(|g| self.nodes.link(g));
            let Some(proto) = s else {
                self.fatal_error("(this can't happen: alignment prototype ran out)");
                return;
            };
            s = self.set_unset_cell(
                cell,
                proto,
                horizontal,
                height,
                depth,
                width,
                proto_sign,
                proto_order,
                proto_set,
            );
            s = s
                .and_then(|id| self.nodes.link(id))
                .and_then(|g| self.nodes.link(g));
            r = next_cell;
        }
        // Replace the row itself by an ordinary hbox or vbox.
        if horizontal {
            let b = BoxNode {
                width: proto_width,
                height,
                depth,
                shift: o,
                list: cell_list,
                glue_set: proto_set,
                glue_sign: proto_sign,
                glue_order: proto_order,
                // tex.web §768: `if nest[nest_ptr-1].mode_field=mmode then
                // set_box_lr(q)(dlist)` for rows of a displayed alignment.
                subtype: if display { DLIST } else { 0 },
            };
            self.nodes.replace_node(row, Node::HList(b));
        } else {
            let b = BoxNode {
                width,
                height: proto_height,
                depth,
                shift: o,
                list: cell_list,
                glue_set: proto_set,
                glue_sign: proto_sign,
                glue_order: proto_order,
                subtype: 0,
            };
            self.nodes.replace_node(row, Node::VList(b));
        }
    }

    /// §768: `<Set the glue in node r...>`.
    #[allow(clippy::too_many_arguments)]
    fn set_unset_cell(
        &mut self,
        cell: NodeId,
        mut s: NodeId,
        horizontal: bool,
        row_height: i32,
        row_depth: i32,
        row_width: i32,
        proto_sign: u8,
        proto_order: u8,
        proto_set: f64,
    ) -> Option<NodeId> {
        let Some((cell_width, cell_height, cell_depth, cell_list, stretch, shrink, order, sign)) =
            (match self.nodes.get(cell) {
                Some(Node::Unset(u)) => Some((
                    u.width,
                    u.height,
                    u.depth,
                    u.list,
                    u.glue_stretch,
                    u.glue_shrink,
                    u.glue_order,
                    u.glue_sign,
                )),
                _ => None,
            })
        else {
            return Some(s);
        };
        let mut n = match self.nodes.get(cell) {
            Some(Node::Unset(u)) => u.span_count,
            _ => 0,
        };
        let mut t = self.align_width(s);
        let w = t;
        let mut held_head = None;
        let mut held_tail = None;
        while n > 0 {
            n -= 1;
            // s:=link(s) is the tabskip glue after this column.
            let Some(glue) = self.nodes.link(s) else {
                break;
            };
            let spec = match self.nodes.get(glue) {
                Some(Node::Glue { spec, .. }) => *spec,
                _ => GlueSpec::default(),
            };
            let new_glue = self.nodes.alloc(Node::Glue {
                spec,
                subtype: TAB_SKIP_CODE as u8 + 1,
                leader: None,
            });
            list_append(&mut self.nodes, &mut held_head, &mut held_tail, new_glue);
            t += spec.width;
            if proto_sign == STRETCHING {
                if spec.stretch_order == proto_order {
                    t += (proto_set * spec.stretch as f64).round() as i32;
                }
            } else if proto_sign == SHRINKING {
                if spec.shrink_order == proto_order {
                    t -= (proto_set * spec.shrink as f64).round() as i32;
                }
            }
            // s:=link(s) is the next alignrecord; append an empty box of
            // its resolved column size.
            let Some(next) = self.nodes.link(glue) else {
                break;
            };
            s = next;
            let size = self.align_width(s);
            let empty = if horizontal {
                self.nodes.alloc(Node::HList(BoxNode::empty(size)))
            } else {
                self.nodes.alloc(Node::VList(BoxNode {
                    height: size,
                    ..BoxNode::empty(0)
                }))
            };
            list_append(&mut self.nodes, &mut held_head, &mut held_tail, empty);
            t += size;
        }

        let (new_sign, new_order, new_set) = if horizontal {
            if t == cell_width {
                (NORMAL, NORMAL, 0.0)
            } else if t > cell_width {
                let set = if stretch == 0 {
                    0.0
                } else {
                    (t - cell_width) as f64 / stretch as f64
                };
                (STRETCHING, order, set)
            } else {
                let over = cell_width - t;
                let set = if shrink == 0 {
                    0.0
                } else if sign == NORMAL && over > shrink {
                    1.0
                } else {
                    over as f64 / shrink as f64
                };
                (SHRINKING, sign, set)
            }
        } else if t == cell_height {
            (NORMAL, NORMAL, 0.0)
        } else if t > cell_height {
            let set = if stretch == 0 {
                0.0
            } else {
                (t - cell_height) as f64 / stretch as f64
            };
            (STRETCHING, order, set)
        } else {
            let over = cell_height - t;
            let set = if shrink == 0 {
                0.0
            } else if sign == NORMAL && over > shrink {
                1.0
            } else {
                over as f64 / shrink as f64
            };
            (SHRINKING, sign, set)
        };

        if horizontal {
            let b = BoxNode {
                width: w,
                height: row_height,
                depth: row_depth,
                shift: 0,
                list: cell_list,
                glue_set: new_set,
                glue_sign: new_sign,
                glue_order: new_order,
                subtype: 0,
            };
            self.nodes.replace_node(cell, Node::HList(b));
        } else {
            let b = BoxNode {
                width: row_width,
                height: w,
                depth: cell_depth,
                shift: 0,
                list: cell_list,
                glue_set: new_set,
                glue_sign: new_sign,
                glue_order: new_order,
                subtype: 0,
            };
            self.nodes.replace_node(cell, Node::VList(b));
        }

        if let Some(hh) = held_head {
            let ht = held_tail.expect("held list tail");
            let old_next = self.nodes.link(cell);
            self.nodes.set_link(ht, old_next);
            self.nodes.set_link(cell, Some(hh));
        }
        Some(s)
    }

    // -----------------------------------------------------------------
    // Diagnostics for misplaced alignment tokens (§768).
    // -----------------------------------------------------------------

    pub(crate) fn align_error(&mut self) {
        if self.align_state.abs() > 2 {
            self.print_err("Misplaced ");
            self.print_cmd_chr(self.cur_cmd, self.cur_chr);
            if self.cur_tok.is_char(TAB_MARK, b'&') {
                self.help(&[
                    "I can't figure out why you would want to use a tab mark",
                    "here. If you just want an ampersand, the remedy is",
                    "simple: Just type `I\\&' now. But if some right brace",
                    "up above has ended a previous alignment prematurely,",
                    "you're probably due for more error messages, and you",
                    "might try typing `S' now just to see what is salvageable.",
                ]);
            } else {
                self.help(&[
                    "I can't figure out why you would want to use a tab mark",
                    "or \\cr or \\span just now. If something like a right brace",
                    "up above has ended a previous alignment prematurely,",
                    "you're probably due for more error messages, and you",
                    "might try typing `S' now just to see what is salvageable.",
                ]);
            }
            self.error();
        } else {
            self.back_input();
            if self.align_state < 0 {
                self.print_err("Missing { inserted");
                self.align_state += 1;
                self.cur_tok = Token::left_brace();
            } else {
                self.print_err("Missing } inserted");
                self.align_state -= 1;
                self.cur_tok = Token::right_brace();
            }
            self.help(&[
                "I've put in what seems to be necessary to fix",
                "the current column of the current alignment.",
                "Try to go on, since this might almost work.",
            ]);
            self.ins_error();
        }
    }

    pub(crate) fn no_align_error(&mut self) {
        self.print_err("Misplaced ");
        self.print_esc("noalign");
        self.help(&[
            "I expect to see \\noalign only after the \\cr of",
            "an alignment. Proceed, and I'll ignore this case.",
        ]);
        self.error();
    }

    pub(crate) fn omit_error(&mut self) {
        self.print_err("Misplaced ");
        self.print_esc("omit");
        self.help(&[
            "I expect to see \\omit only after tab marks or the \\cr of",
            "an alignment. Proceed, and I'll ignore this case.",
        ]);
        self.error();
    }

    // -----------------------------------------------------------------
    // List/total helpers.
    // -----------------------------------------------------------------

    fn glue_totals(&self, list: Option<NodeId>) -> ([i32; 4], [i32; 4]) {
        let mut stretch = [0i32; 4];
        let mut shrink = [0i32; 4];
        let mut p = list;
        while let Some(id) = p {
            if let Some(Node::Glue { spec, .. }) = self.nodes.get(id) {
                stretch[(spec.stretch_order as usize).min(3)] += spec.stretch;
                shrink[(spec.shrink_order as usize).min(3)] += spec.shrink;
            }
            p = self.nodes.link(id);
        }
        (stretch, shrink)
    }
}

/// §768: order selection (`filll`, `fill`, `fil`, `normal`).
fn leading_order(total: &[i32; 4]) -> u8 {
    if total[3] != 0 {
        3
    } else if total[2] != 0 {
        2
    } else if total[1] != 0 {
        1
    } else {
        0
    }
}

/// Register the alignment primitives this module implements.
pub fn register(r: &mut Registry) {
    r.primitive("halign", HALIGN, 0);
    r.primitive("valign", VALIGN, 0);
    r.primitive("noalign", NO_ALIGN, 0);
    r.primitive("omit", OMIT, 0);
    r.primitive("span", TAB_MARK, SPAN_CODE);
    r.primitive("cr", CAR_RET, CR_CODE);
    r.primitive("crcr", CAR_RET, CR_CR_CODE);
    r.frozen(FROZEN_CR, "cr", CAR_RET, CR_CODE);
}
