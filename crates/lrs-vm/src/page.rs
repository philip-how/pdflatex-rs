//! The page builder, `\output`, insertions and marks (`tex.web` §980-1028).
//!
//! The page builder follows TeX's split of the outermost vertical list into
//! a *current page* (`page_head`/`page_tail`) and a *contribution list*
//! (`nest[0].head`/`tail`, or `cur_list` when no semantic level is saved).
//! Nodes move from the contribution list to the page in `build_page`; a
//! page break packages the page into box 255 and hands control to the
//! user's `\output` routine, or to the default output routine.
//!
//! This is the first coherent M2e slice.  Marks, `\insert`, `\vadjust` and
//! the classic `\output` state are implemented; the M3 PDF backend is not.
//! Tests therefore use real `\output` routines that inspect and clear
//! box 255 (`\showbox255`, `\setbox0=\box255`) instead of pretending to
//! ship a PDF.  A document that falls back to the default output routine is
//! reported as depending on M3 (see [`Vm::default_output`]), never silently
//! discarded.

use crate::Vm;
use crate::arith;
use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::nodes::*;
use crate::token::{MARK_TEXT, OUTPUT_TEXT};

/// §108: TeX's `inf_bad`; also `inf_penalty`.
const INF_BAD: i32 = 10_000;
const INF_PENALTY: i32 = 10_000;
const EJECT_PENALTY: i32 = -10_000;
const DEPLORABLE: i32 = 100_000;
const AWFUL_BAD: i32 = 0x3fff_ffff;

/// `x_over_n(value, 1000) * count` as used by insertion scaling.  The
/// overflow flag is irrelevant to the page builder's own error reporting
/// (tex.web checks `arith_error` only in the scanner).
fn scaled_insertion(value: i32, count: i32) -> i32 {
    if count == 1000 {
        value
    } else {
        let mut overflow = false;
        arith::x_over_n(value, 1000, &mut overflow).0 * count
    }
}

/// §980: one insertion class on the current page.  TeX links four-word
/// records through `page_ins_head`; the typed representation is a Vec kept
/// sorted by `subtype` (0..=254).  `best_ins_ptr == None` means TeX's null.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PageInsClass {
    /// `qo(subtype(r))`, the insertion box number.
    pub subtype: u16,
    /// TeX's `type(r)`: `false` is `inserting`, `true` is `split_up`.
    pub split_up: bool,
    /// Natural height-plus-depth of the box and inserts seen so far, or the
    /// accumulated amount when `split_up`.
    pub height: i32,
    /// Most recent insertion that would be at least partially inserted.
    pub last_ins_ptr: Option<NodeId>,
    /// Optimal most recent insertion for the best page break so far.
    pub best_ins_ptr: Option<NodeId>,
    /// Where a split insertion will break, and which insertion is split.
    pub broken_ptr: Option<NodeId>,
    pub broken_ins: Option<NodeId>,
}

/// e-TeX §25.382: the five current marks of one non-zero mark class.  The
/// token lists are `Rc` handles; the snapshot preserves aliases.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkClass {
    pub top: Option<TokenList>,
    pub first: Option<TokenList>,
    pub bot: Option<TokenList>,
    pub split_first: Option<TokenList>,
    pub split_bot: Option<TokenList>,
}

impl Vm {
    // -----------------------------------------------------------------
    // e-TeX mark classes (§25.382, §45.1012).
    // -----------------------------------------------------------------

    /// The five current marks for one non-zero mark class.  Class zero is
    /// kept in the long-standing `top_mark`/`first_mark`/... fields, as in
    /// tex.web's `cur_mark` array.
    fn mark_class_mut(&mut self, class: u16) -> &mut MarkClass {
        self.mark_classes
            .entry(class)
            .or_insert_with(MarkClass::default)
    }

    fn mark_class(&self, class: u16) -> MarkClass {
        self.mark_classes.get(&class).cloned().unwrap_or_default()
    }

    /// e-TeX `do_marks(fire_up_init, ...)` for all non-zero classes.
    fn fire_up_init_marks(&mut self) {
        for class in self.mark_classes.values_mut() {
            if let Some(bot) = class.bot.clone() {
                class.first = None;
                if bot.is_empty() {
                    class.bot = None;
                    class.top = None;
                } else {
                    class.top = Some(bot);
                }
            }
        }
        self.mark_classes
            .retain(|_, class| class.bot.is_some() || class.split_bot.is_some());
    }

    /// e-TeX `do_marks(fire_up_done, ...)`.
    fn fire_up_done_marks(&mut self) {
        for class in self.mark_classes.values_mut() {
            if class.top.is_some() && class.first.is_none() {
                class.first = class.top.clone();
            }
        }
    }

    /// e-TeX `<Update the current marks for |fire_up|>` for class != 0.
    fn update_fire_up_mark_class(&mut self, class: u16, tokens: TokenList) {
        let entry = self.mark_class_mut(class);
        if entry.first.is_none() {
            entry.first = Some(tokens.clone());
        }
        entry.bot = Some(tokens);
    }

    /// e-TeX `do_marks(vsplit_init, ...)`.
    pub(crate) fn vsplit_init_marks(&mut self) {
        for class in self.mark_classes.values_mut() {
            class.split_first = None;
            class.split_bot = None;
        }
        self.mark_classes
            .retain(|_, class| class.bot.is_some() || class.split_bot.is_some());
    }

    /// e-TeX `<Update the current marks for |vsplit|>` for class != 0.
    pub(crate) fn update_vsplit_mark_class(&mut self, class: u16, tokens: TokenList) {
        let entry = self.mark_class_mut(class);
        if entry.split_first.is_none() {
            entry.split_first = Some(tokens.clone());
            entry.split_bot = Some(tokens);
        } else {
            entry.split_bot = Some(tokens);
        }
    }

    fn mark_for_class(&self, class: u16, which: i32) -> Option<TokenList> {
        let marks = if class == 0 {
            MarkClass {
                top: self.top_mark.clone(),
                first: self.first_mark.clone(),
                bot: self.bot_mark.clone(),
                split_first: self.split_first_mark.clone(),
                split_bot: self.split_bot_mark.clone(),
            }
        } else {
            self.mark_class(class)
        };
        match which {
            0 => marks.top,
            1 => marks.first,
            2 => marks.bot,
            3 => marks.split_first,
            _ => marks.split_bot,
        }
    }

    // -----------------------------------------------------------------
    // Outer vertical list (contribution list) helpers.
    // -----------------------------------------------------------------
    //
    // tex.web §980: the contribution list is `nest[0].head_field`; while
    // `nest_ptr=0`, the globals `head`/`tail` *are* that field.  Our `nest`
    // holds the saved lists, so the outermost vertical list is `nest[0]`
    // when a level is open and `cur_list` otherwise.

    pub(crate) fn outer_head(&self) -> Option<NodeId> {
        if self.nest.is_empty() {
            self.cur_list.head
        } else {
            self.nest[0].head
        }
    }

    fn outer_tail(&self) -> Option<NodeId> {
        if self.nest.is_empty() {
            self.cur_list.tail
        } else {
            self.nest[0].tail
        }
    }

    fn set_outer_head(&mut self, head: Option<NodeId>, tail: Option<NodeId>) {
        if self.nest.is_empty() {
            self.cur_list.head = head;
            self.cur_list.tail = tail;
        } else {
            self.nest[0].head = head;
            self.nest[0].tail = tail;
        }
    }

    fn set_outer_empty(&mut self) {
        self.set_outer_head(None, None);
    }

    /// Detach the first contribution node (always `build_page`'s cursor).
    fn pop_outer(&mut self) -> Option<NodeId> {
        let id = self.outer_head()?;
        let next = self.nodes.link(id);
        self.set_outer_head(
            next,
            if next.is_none() {
                None
            } else {
                self.outer_tail()
            },
        );
        self.nodes.set_link(id, None);
        Some(id)
    }

    /// Insert a fresh node before the first contribution (`\topskip`).
    fn prepend_outer(&mut self, id: NodeId) {
        let old = self.outer_head();
        let old_tail = self.outer_tail();
        self.nodes.set_link(id, old);
        if old.is_none() {
            self.set_outer_head(Some(id), Some(id));
        } else {
            self.set_outer_head(Some(id), old_tail);
        }
    }

    /// Put an already linked list at the front of the contribution list.
    fn prepend_outer_list(&mut self, head: Option<NodeId>, tail: Option<NodeId>) {
        let Some(head) = head else { return };
        let tail = tail.unwrap_or(head);
        match self.outer_head() {
            Some(old) => {
                self.nodes.set_link(tail, Some(old));
                let outer_tail = self.outer_tail();
                self.set_outer_head(Some(head), outer_tail);
            }
            None => self.set_outer_head(Some(head), Some(tail)),
        }
    }

    fn append_page(&mut self, id: NodeId) {
        self.nodes.set_link(id, None);
        match self.page_tail {
            Some(tail) => self.nodes.set_link(tail, Some(id)),
            None => self.page_head = Some(id),
        }
        self.page_tail = Some(id);
    }

    // -----------------------------------------------------------------
    // Page dimensions (`\pagegoal` ... `\pagedepth`, §980).
    // -----------------------------------------------------------------

    pub(crate) fn page_dimension(&self, code: i32) -> i32 {
        if self.page_contents == PAGE_EMPTY && !self.output_active {
            return if code == 0 { MAX_DIMEN } else { 0 };
        }
        match code {
            0 => self.page_goal,
            1 => self.page_total,
            2 => self.page_stretch[0],
            3 => self.page_stretch[1],
            4 => self.page_stretch[2],
            5 => self.page_stretch[3],
            6 => self.page_shrink,
            _ => self.page_depth,
        }
    }

    /// §1208 `alter_page_so_far`: always global, never saved.
    pub(crate) fn assign_set_page_dimen(&mut self, _a: i32, _global: bool) {
        let code = self.cur_chr;
        self.scan_optional_equals();
        self.scan_normal_dimen();
        let v = self.cur_val.int();
        match code {
            0 => self.page_goal = v,
            1 => self.page_total = v,
            2 => self.page_stretch[0] = v,
            3 => self.page_stretch[1] = v,
            4 => self.page_stretch[2] = v,
            5 => self.page_stretch[3] = v,
            6 => self.page_shrink = v,
            _ => self.page_depth = v,
        }
    }

    /// §980 `print_totals`.
    pub(crate) fn print_totals(&mut self) {
        self.print_scaled(self.page_total);
        let print_plus = |vm: &mut Vm, value: i32, suffix: &str| {
            if value != 0 {
                vm.print_str(" plus ");
                vm.print_scaled(value);
                vm.print_str(suffix);
            }
        };
        print_plus(self, self.page_stretch[0], "");
        print_plus(self, self.page_stretch[1], "fil");
        print_plus(self, self.page_stretch[2], "fill");
        print_plus(self, self.page_stretch[3], "filll");
        if self.page_shrink != 0 {
            self.print_str(" minus ");
            self.print_scaled(self.page_shrink);
        }
    }

    /// §980 `freeze_page_specs`.
    fn freeze_page_specs(&mut self, s: u8) {
        self.page_contents = s;
        self.page_goal = self.eqtb.dimen_par(VSIZE_CODE);
        self.page_max_depth = self.eqtb.dimen_par(MAX_DEPTH_CODE);
        self.page_total = 0;
        self.page_depth = 0;
        self.page_stretch = [0; 4];
        self.page_shrink = 0;
        self.least_page_cost = AWFUL_BAD;
        if self.eqtb.int_par(TRACING_PAGES_CODE) > 0 {
            self.begin_diagnostic();
            self.print_nl("%% goal height=");
            let goal = self.page_goal;
            self.print_scaled(goal);
            self.print_str(", max depth=");
            let depth = self.page_max_depth;
            self.print_scaled(depth);
            self.end_diagnostic(false);
        }
    }

    /// §314: display the current page at the start of `\showlists`.
    pub(crate) fn show_page_status(&mut self) {
        if self.page_head.is_none() {
            return;
        }
        self.print_nl("### current page:");
        if self.output_active {
            self.print_str(" (held over for next output)");
        }
        self.depth_threshold = self.eqtb.int_par(SHOW_BOX_DEPTH_CODE);
        self.breadth_max = self.eqtb.int_par(SHOW_BOX_BREADTH_CODE);
        if self.breadth_max <= 0 {
            self.breadth_max = 5;
        }
        self.display_prefix.clear();
        if let Some(head) = self.page_head {
            self.show_box(head);
        }
        if self.page_contents > PAGE_EMPTY {
            self.print_nl("total height ");
            self.print_totals();
            self.print_nl(" goal height ");
            let goal = self.page_goal;
            self.print_scaled(goal);
            if !self.page_ins.is_empty() {
                for class in self.page_ins.clone() {
                    self.print_ln();
                    self.print_esc("insert");
                    let n = class.subtype;
                    self.print_int(n as i32);
                    self.print_str(" adds ");
                    let count = self.eqtb.int_regs.get(n);
                    let shown = scaled_insertion(class.height, count);
                    self.print_scaled(shown);
                    if class.split_up {
                        let mut t = 0;
                        let mut q = self.page_head;
                        while let Some(id) = q {
                            if let Some(Node::Ins { subtype, .. }) = self.nodes.get(id) {
                                if *subtype == n {
                                    t += 1;
                                }
                            }
                            if Some(id) == class.broken_ins {
                                break;
                            }
                            q = self.nodes.link(id);
                        }
                        self.print_str(", #");
                        self.print_int(t);
                        self.print_str(" might split");
                    }
                }
            }
        }
    }

    // -----------------------------------------------------------------
    // Marks, insertions and adjustments (§1057, §1094).
    // -----------------------------------------------------------------

    /// §1057 `make_mark`, including e-TeX `\marks<n>` (§25.382).
    pub(crate) fn make_mark(&mut self) {
        let class = if self.cur_chr == 0 {
            0
        } else {
            self.scan_register_num();
            self.cur_val.int() as u16
        };
        let tokens = TokenList::new(self.scan_toks(false, true));
        let p = self.nodes.alloc(Node::Mark { class, tokens });
        self.tail_append(p);
    }

    /// §1057 `begin_insert_or_adjust`.
    pub(crate) fn begin_insert_or_adjust(&mut self) {
        let subtype = if self.cur_cmd == VADJUST {
            255u16
        } else {
            self.scan_eight_bit_int();
            let mut n = self.cur_val.int();
            if n == 255 {
                self.print_err("You can't ");
                self.print_esc("insert");
                self.print_int(255);
                self.help(&["I'm changing to \\insert0; box 255 is special."]);
                self.error();
                n = 0;
            }
            n as u16
        };
        self.insert_stack.push(subtype);
        self.new_save_level(INSERT_GROUP);
        self.scan_left_brace();
        self.normal_paragraph();
        self.push_nest();
        self.mode = -VMODE;
        self.cur_list.mode = self.mode;
        self.cur_list.prev_depth = IGNORE_DEPTH;
    }

    /// §1057 `insert_group` close.
    pub(crate) fn finish_insert_or_adjust(&mut self) {
        if self.partoken_close(2) {
            return;
        }
        self.end_graf();
        let subtype = self.insert_stack.pop().unwrap_or(0);
        // TeX reads these before `unsave` restores local values.
        let split_top = self.eqtb.glue_par(SPLIT_TOP_SKIP_CODE);
        let split_max_depth = self.eqtb.dimen_par(SPLIT_MAX_DEPTH_CODE);
        let float_cost = self.eqtb.int_par(FLOATING_PENALTY_CODE);
        self.unsave();
        let list = self.take_current_list();
        let p = self.vpack(list, 0, PackMode::Additional, MAX_DIMEN);
        self.pop_nest();
        let (height, list) = match self.nodes.get(p) {
            Some(Node::VList(b)) => (b.height + b.depth, b.list),
            _ => (0, None),
        };
        self.nodes.free_node(p);
        if subtype < 255 {
            let ins = self.nodes.alloc(Node::Ins {
                subtype,
                float_cost,
                height,
                depth: split_max_depth,
                split_top,
                list,
            });
            self.tail_append(ins);
        } else {
            let adjust = self.nodes.alloc(Node::Adjust(list));
            self.tail_append(adjust);
        }
        if self.nest.is_empty() {
            self.build_page();
        }
    }

    /// §366: `\topmark`/`\firstmark`/`\botmark`/`\splitfirstmark`/
    /// `\splitbotmark`, plus e-TeX `\topmarks<n>` etc (§25.386).  Codes
    /// 0..=4 are class zero; codes 5..=9 scan a mark class.
    pub(crate) fn expand_top_bot_mark(&mut self) {
        let which = self.cur_chr % 5;
        let class = if self.cur_chr >= 5 {
            self.scan_register_num();
            self.cur_val.int() as u16
        } else {
            0
        };
        if let Some(list) = self.mark_for_class(class, which) {
            self.begin_token_list(list, MARK_TEXT);
        }
    }

    // -----------------------------------------------------------------
    // The page builder (§980-1028).
    // -----------------------------------------------------------------

    /// §980: update `\lastskip`, `\lastpenalty` and `\lastkern` from the
    /// contribution node about to be examined.
    fn update_last_items(&mut self, p: NodeId) {
        self.last_penalty = 0;
        self.last_kern = 0;
        match self.nodes.get(p).cloned() {
            Some(Node::Glue { spec, .. }) => self.last_glue = Some(spec),
            Some(Node::Penalty { penalty }) => {
                self.last_glue = None;
                self.last_penalty = penalty;
            }
            Some(Node::Kern { width, .. }) => {
                self.last_glue = None;
                self.last_kern = width;
            }
            _ => self.last_glue = None,
        }
    }

    fn update_page_glue(&mut self, p: NodeId) {
        match self.nodes.get(p).cloned() {
            Some(Node::Kern { width, .. }) => {
                self.page_total += self.page_depth + width;
            }
            Some(Node::Glue {
                mut spec, subtype, ..
            }) => {
                let order = (spec.stretch_order as usize).min(3);
                self.page_stretch[order] += spec.stretch;
                self.page_shrink += spec.shrink;
                if spec.shrink_order != 0 && spec.shrink != 0 {
                    self.print_err("Infinite glue shrinkage found on current page");
                    self.help(&[
                        "The page about to be output contains some infinitely",
                        "shrinkable glue, e.g., `\\vss' or `\\vskip 0pt minus 1fil'.",
                        "Such glue doesn't belong there; but you can safely proceed,",
                        "since the offensive shrinkability has been made finite.",
                    ]);
                    self.error();
                    spec.shrink_order = NORMAL;
                    if let Some(Node::Glue { spec: stored, .. }) = self.nodes.get_mut(p) {
                        *stored = spec;
                    }
                    let _ = subtype;
                }
                self.page_total += self.page_depth + spec.width;
            }
            _ => {}
        }
        self.page_depth = 0;
    }

    /// §980 `<Make sure page_max_depth is not exceeded>` then link `p`.
    fn contribute(&mut self, p: NodeId) {
        if self.page_depth > self.page_max_depth {
            self.page_total += self.page_depth - self.page_max_depth;
            self.page_depth = self.page_max_depth;
        }
        let popped = self.pop_outer();
        debug_assert_eq!(popped, Some(p));
        self.append_page(p);
    }

    fn delete_outer(&mut self, p: NodeId) {
        let popped = self.pop_outer();
        debug_assert_eq!(popped, Some(p));
        self.nodes.flush_node_list(Some(p));
    }

    fn page_badness(&self) -> i32 {
        if self.page_total < self.page_goal {
            if self.page_stretch[1] != 0 || self.page_stretch[2] != 0 || self.page_stretch[3] != 0 {
                0
            } else {
                arith::badness(self.page_goal - self.page_total, self.page_stretch[0])
            }
        } else if self.page_total - self.page_goal > self.page_shrink {
            AWFUL_BAD
        } else {
            arith::badness(self.page_total - self.page_goal, self.page_shrink)
        }
    }

    /// §980 `<Check if node p is a new champion breakpoint...>`.
    /// Returns true when `fire_up` ran (the caller must leave `build_page`).
    fn check_page_break(&mut self, p: NodeId, pi: i32) -> bool {
        if pi >= INF_PENALTY {
            return false;
        }
        let b = self.page_badness();
        let mut c = if b < AWFUL_BAD {
            if pi <= EJECT_PENALTY {
                pi
            } else if b < INF_BAD {
                b + pi + self.insert_penalties
            } else {
                DEPLORABLE
            }
        } else {
            b
        };
        if self.insert_penalties >= 10_000 {
            c = AWFUL_BAD;
        }
        if self.eqtb.int_par(TRACING_PAGES_CODE) > 0 {
            self.begin_diagnostic();
            self.print_nl("%");
            self.print_str(" t=");
            self.print_totals();
            self.print_str(" g=");
            let goal = self.page_goal;
            self.print_scaled(goal);
            self.print_str(" b=");
            if b == AWFUL_BAD {
                self.print_char(b'*' as i32);
            } else {
                self.print_int(b);
            }
            self.print_str(" p=");
            self.print_int(pi);
            self.print_str(" c=");
            if c == AWFUL_BAD {
                self.print_char(b'*' as i32);
            } else {
                self.print_int(c);
            }
            if c <= self.least_page_cost {
                self.print_char(b'#' as i32);
            }
            self.end_diagnostic(false);
        }
        if c <= self.least_page_cost {
            self.best_page_break = Some(p);
            self.best_size = self.page_goal;
            self.least_page_cost = c;
            for class in &mut self.page_ins {
                class.best_ins_ptr = class.last_ins_ptr;
            }
        }
        if c == AWFUL_BAD || pi <= EJECT_PENALTY {
            self.fire_up(Some(p));
            return true;
        }
        false
    }

    /// §980 `<Append an insertion to the current page...>`.
    fn append_insertion(&mut self, p: NodeId) {
        if self.page_contents == PAGE_EMPTY {
            self.freeze_page_specs(PAGE_INSERTS_ONLY);
        }
        let Some(Node::Ins {
            subtype,
            float_cost,
            height: ins_height,
            ..
        }) = self.nodes.get(p).cloned()
        else {
            return;
        };
        let n = subtype;
        let count = self.eqtb.int_regs.get(n);
        let dimen = self.eqtb.dimen_regs.get(n);

        let mut idx = self.page_ins.len();
        for (i, class) in self.page_ins.iter().enumerate() {
            if class.subtype >= n {
                idx = i;
                break;
            }
        }
        let exists = self.page_ins.get(idx).map(|c| c.subtype) == Some(n);
        if !exists {
            self.ensure_vbox(n);
            let box_height = match self.eqtb.box_regs.get(n) {
                None => 0,
                Some(b) => match self.nodes.get(b) {
                    Some(Node::VList(v)) => v.height + v.depth,
                    _ => 0,
                },
            };
            let skip = self.eqtb.glue_regs.get(n);
            let scaled = scaled_insertion(box_height, count);
            self.page_goal -= scaled + skip.width;
            let order = (skip.stretch_order as usize).min(3);
            self.page_stretch[order] += skip.stretch;
            self.page_shrink += skip.shrink;
            if skip.shrink_order != 0 && skip.shrink != 0 {
                self.print_err("Infinite glue shrinkage inserted from ");
                self.print_esc("skip");
                self.print_int(n as i32);
                self.help(&[
                    "The correction glue for page breaking with insertions",
                    "must have finite shrinkability. But you may proceed,",
                    "since the offensive shrinkability has been made finite.",
                ]);
                self.error();
            }
            self.page_ins.insert(
                idx,
                PageInsClass {
                    subtype: n,
                    split_up: false,
                    height: box_height,
                    last_ins_ptr: None,
                    best_ins_ptr: None,
                    broken_ptr: None,
                    broken_ins: None,
                },
            );
        }

        if self.page_ins[idx].split_up {
            self.insert_penalties += float_cost;
            return;
        }

        self.page_ins[idx].last_ins_ptr = Some(p);
        let delta = self.page_goal - self.page_total - self.page_depth + self.page_shrink;
        let h = scaled_insertion(ins_height, count);
        if (h <= 0 || h <= delta) && ins_height + self.page_ins[idx].height <= dimen {
            self.page_goal -= h;
            self.page_ins[idx].height += ins_height;
            return;
        }

        // §980 `<Find the best way to split the insertion...>`.
        let mut w = if count <= 0 {
            MAX_DIMEN
        } else {
            let left = self.page_goal - self.page_total - self.page_depth;
            if count != 1000 {
                let mut overflow = false;
                arith::x_over_n(left, count, &mut overflow).0 * 1000
            } else {
                left
            }
        };
        let available = dimen - self.page_ins[idx].height;
        if w > available {
            w = available;
        }
        let depth = match self.nodes.get(p) {
            Some(Node::Ins { depth, .. }) => *depth,
            _ => 0,
        };
        let list = match self.nodes.get(p) {
            Some(Node::Ins { list, .. }) => *list,
            _ => None,
        };
        let (q, split_height) = self.vert_break(list, w, depth);
        self.page_ins[idx].height += split_height;
        // The page goal uses the scaled contribution; tracing reports the
        // original height from vert_break, as tex.web does.
        self.page_goal -= scaled_insertion(split_height, count);
        self.page_ins[idx].split_up = true;
        self.page_ins[idx].broken_ptr = q;
        self.page_ins[idx].broken_ins = Some(p);
        if let Some(q) = q {
            if let Some(Node::Penalty { penalty }) = self.nodes.get(q) {
                self.insert_penalties += *penalty;
            }
        } else {
            self.insert_penalties += EJECT_PENALTY;
        }
        if self.eqtb.int_par(TRACING_PAGES_CODE) > 0 {
            self.begin_diagnostic();
            self.print_nl("% split");
            self.print_int(n as i32);
            self.print_str(" to ");
            self.print_scaled(w);
            self.print_char(b',' as i32);
            self.print_scaled(split_height);
            self.print_str(" p=");
            match q {
                None => self.print_int(EJECT_PENALTY),
                Some(q) => match self.nodes.get(q) {
                    Some(Node::Penalty { penalty }) => self.print_int(*penalty),
                    _ => self.print_char(b'0' as i32),
                },
            }
            self.end_diagnostic(false);
        }
    }

    /// §980 `ensure_vbox`.
    fn ensure_vbox(&mut self, n: u16) {
        if let Some(b) = self.eqtb.box_regs.get(n) {
            if matches!(self.nodes.get(b), Some(Node::HList(_))) {
                self.print_err("Insertions can only be added to a vbox");
                self.help(&[
                    "Tut tut: You're trying to \\insert into a",
                    "\\box register that now contains an \\hbox.",
                    "Proceed, and I'll discard its present contents.",
                ]);
                self.box_error(n);
            }
        }
    }

    fn box_error(&mut self, n: u16) {
        self.error();
        self.begin_diagnostic();
        self.print_nl("The following box has been deleted:");
        if let Some(b) = self.eqtb.box_regs.get(n) {
            self.show_box(b);
        }
        self.end_diagnostic(true);
        let old = self.eqtb.box_regs.get(n);
        self.eqtb.replace_box_reg(n, None);
        self.nodes.flush_node_list(old);
    }

    /// §1028 `<Prepare all the boxes involved in insertions to act as
    /// queues>`.
    fn prepare_insertion_queues(&mut self) {
        for i in 0..self.page_ins.len() {
            if self.page_ins[i].best_ins_ptr.is_none() {
                continue;
            }
            let n = self.page_ins[i].subtype;
            self.ensure_vbox(n);
            if self.eqtb.box_regs.get(n).is_none() {
                let b = self.nodes.alloc(Node::VList(BoxNode::empty(0)));
                self.eqtb.replace_box_reg(n, Some(b));
            }
        }
    }

    fn append_to_insert_box(&mut self, n: u16, list: Option<NodeId>) {
        let Some(list) = list else { return };
        let Some(box_id) = self.eqtb.box_regs.get(n) else {
            return;
        };
        let existing = match self.nodes.get(box_id) {
            Some(Node::VList(b)) => b.list,
            _ => None,
        };
        match existing {
            None => {
                if let Some(Node::VList(b)) = self.nodes.get_mut(box_id) {
                    b.list = Some(list);
                }
            }
            Some(head) => {
                let mut tail = head;
                while let Some(next) = self.nodes.link(tail) {
                    tail = next;
                }
                self.nodes.set_link(tail, Some(list));
            }
        }
    }

    fn wrap_insert_box(&mut self, n: u16) {
        let Some(box_id) = self.eqtb.box_regs.get(n) else {
            return;
        };
        let list = match self.nodes.get(box_id) {
            Some(Node::VList(b)) => b.list,
            _ => None,
        };
        self.nodes.free_node(box_id);
        let wrapped = self.vpack(list, 0, PackMode::Additional, MAX_DIMEN);
        self.eqtb.replace_box_reg(n, Some(wrapped));
    }

    /// §1028 `<Either insert the material specified by node p...>`.
    /// Returns `wait` (the insertion node keeps a remainder for the next
    /// page and must be held over).
    fn fire_insertion(&mut self, p: NodeId) -> bool {
        let Some(Node::Ins {
            subtype: n,
            split_top,
            list: content,
            ..
        }) = self.nodes.get(p).cloned()
        else {
            return false;
        };
        let Some(idx) = self.page_ins.iter().position(|c| c.subtype == n) else {
            return true;
        };
        let best = self.page_ins[idx].best_ins_ptr;
        if best.is_none() {
            return true;
        }
        let mut wait = false;
        let mut append_content = content;
        if best == Some(p) {
            if self.page_ins[idx].split_up {
                if let (Some(broken_ptr), Some(broken_ins)) =
                    (self.page_ins[idx].broken_ptr, self.page_ins[idx].broken_ins)
                {
                    if broken_ins == p {
                        let mut prefix = content;
                        if prefix == Some(broken_ptr) {
                            prefix = None;
                        } else if let Some(mut prev) = prefix {
                            loop {
                                match self.nodes.link(prev) {
                                    Some(next) if next == broken_ptr => {
                                        self.nodes.set_link(prev, None);
                                        break;
                                    }
                                    Some(next) => prev = next,
                                    None => break,
                                }
                            }
                        }
                        append_content = prefix;
                        let remainder = self.prune_page_top(Some(broken_ptr), split_top);
                        if let Some(Node::Ins { list: stored, .. }) = self.nodes.get_mut(p) {
                            *stored = remainder;
                        }
                        if let Some(rem) = remainder {
                            let temp = self.vpack(Some(rem), 0, PackMode::Additional, MAX_DIMEN);
                            let (h, d, list) = match self.nodes.get(temp) {
                                Some(Node::VList(b)) => (b.height, b.depth, b.list),
                                _ => (0, 0, Some(rem)),
                            };
                            self.nodes.free_node(temp);
                            if let Some(Node::Ins {
                                height,
                                list: stored,
                                ..
                            }) = self.nodes.get_mut(p)
                            {
                                *height = h + d;
                                *stored = list;
                            }
                            wait = true;
                        }
                    }
                }
            }
            self.page_ins[idx].best_ins_ptr = None;
            self.append_to_insert_box(n, append_content);
            self.wrap_insert_box(n);
        } else {
            self.append_to_insert_box(n, content);
        }
        wait
    }

    fn append_heldover(&mut self, p: NodeId) {
        self.nodes.set_link(p, None);
        match self.hold_tail {
            Some(tail) => self.nodes.set_link(tail, Some(p)),
            None => self.hold_head = Some(p),
        }
        self.hold_tail = Some(p);
    }

    /// §980 `<Put the optimal current page into box 255...>`.
    fn package_page(&mut self, prev_p: Option<NodeId>) {
        let break_node = self.best_page_break;
        let old_head = self.outer_head();
        let old_tail = self.outer_tail();
        if let Some(bp) = break_node {
            let rem_tail = self.page_tail;
            // Append the current contribution list after the page remainder.
            if let (Some(rem_tail), Some(old_head)) = (rem_tail, old_head) {
                self.nodes.set_link(rem_tail, Some(old_head));
            }
            match prev_p {
                Some(prev) => self.nodes.set_link(prev, None),
                None => self.page_head = None,
            }
            self.page_tail = prev_p;
            let tail = old_tail.or(rem_tail);
            self.set_outer_head(Some(bp), tail);
        }
        let list = self.page_head.take();
        self.page_tail = None;
        // §1028: error messages are suppressed within vpackage because the
        // insertion glues are not actually present in box 255.
        let save_vbadness = self.eqtb.int_par(VBADNESS_CODE);
        let save_vfuzz = self.eqtb.dimen_par(VFUZZ_CODE);
        self.eqtb.set_int_par(VBADNESS_CODE, INF_BAD);
        self.eqtb.set_dimen_par(VFUZZ_CODE, MAX_DIMEN);
        let boxed = self.vpack(list, self.best_size, PackMode::Exactly, self.page_max_depth);
        self.eqtb.set_int_par(VBADNESS_CODE, save_vbadness);
        self.eqtb.set_dimen_par(VFUZZ_CODE, save_vfuzz);
        self.eqtb.replace_box_reg(255, Some(boxed));
        // §980 `<Start a new current page>`.
        self.page_contents = PAGE_EMPTY;
        self.page_depth = 0;
        self.page_max_depth = 0;
        self.last_glue = None;
        self.last_penalty = 0;
        self.last_kern = 0;
        if let Some(head) = self.hold_head.take() {
            self.page_head = Some(head);
            self.page_tail = self.hold_tail.take();
        } else {
            self.hold_tail = None;
        }
        self.page_ins.clear();
    }

    /// §1028 `fire_up`.
    fn fire_up(&mut self, c: Option<NodeId>) {
        // `<Set the value of output_penalty>`.
        if let Some(bp) = self.best_page_break {
            let penalty = match self.nodes.get(bp) {
                Some(Node::Penalty { penalty }) => Some(*penalty),
                _ => None,
            };
            if let Some(penalty) = penalty {
                self.assign_int_par(OUTPUT_PENALTY_CODE, penalty, true);
                if let Some(Node::Penalty { penalty }) = self.nodes.get_mut(bp) {
                    *penalty = INF_PENALTY;
                }
            } else {
                self.assign_int_par(OUTPUT_PENALTY_CODE, INF_PENALTY, true);
            }
        } else {
            self.assign_int_par(OUTPUT_PENALTY_CODE, INF_PENALTY, true);
        }
        // e-TeX §45.1012: discard split marks and promote bot to top for all
        // non-zero mark classes before the TeX82 class-zero action.
        self.fire_up_init_marks();
        // Marks at the previous page break become the new top mark.
        if let Some(bot) = self.bot_mark.clone() {
            self.top_mark = Some(bot);
            self.first_mark = None;
        }
        if c == self.best_page_break {
            self.best_page_break = None;
        }
        // `<Ensure that box 255 is empty before output>`.
        if self.eqtb.box_regs.get(255).is_some() {
            self.print_err("");
            self.print_esc("box");
            self.print_str("255 is not void");
            self.help(&[
                "You shouldn't use \\box255 except in \\output routines.",
                "Proceed, and I'll discard its present contents.",
            ]);
            self.box_error(255);
        }

        self.insert_penalties = 0;
        let holding = self.eqtb.int_par(HOLDING_INSERTS_CODE);
        if holding <= 0 {
            self.prepare_insertion_queues();
        }

        // `<Update first_mark and bot_mark>` and take insertions out of the
        // page list.
        let mut p = self.page_head;
        let mut prev_p: Option<NodeId> = None;
        while let Some(id) = p {
            if Some(id) == self.best_page_break {
                break;
            }
            let node = self.nodes.get(id).cloned();
            match node {
                Some(Node::Ins { .. }) if holding <= 0 => {
                    let wait = self.fire_insertion(id);
                    let next = self.nodes.link(id);
                    match prev_p {
                        Some(prev) => self.nodes.set_link(prev, next),
                        None => self.page_head = next,
                    }
                    if self.page_tail == Some(id) {
                        self.page_tail = prev_p;
                    }
                    self.nodes.set_link(id, None);
                    if wait {
                        self.insert_penalties += 1;
                        self.append_heldover(id);
                    } else {
                        self.nodes.free_node(id);
                    }
                    p = next;
                    continue;
                }
                Some(Node::Mark { class, tokens }) => {
                    if class == 0 {
                        if self.first_mark.is_none() {
                            self.first_mark = Some(tokens.clone());
                        }
                        self.bot_mark = Some(tokens);
                    } else {
                        self.update_fire_up_mark_class(class, tokens);
                    }
                }
                _ => {}
            }
            prev_p = Some(id);
            p = self.nodes.link(id);
        }

        self.package_page(prev_p);

        self.fire_up_done_marks();
        if self.top_mark.is_some() && self.first_mark.is_none() {
            self.first_mark = self.top_mark.clone();
        }

        let output = self.eqtb.toks_par(OUTPUT_ROUTINE_LOC);
        if !output.is_empty() {
            let max_dead = self.eqtb.int_par(MAX_DEAD_CYCLES_CODE);
            if self.dead_cycles >= max_dead {
                self.print_err("Output loop---");
                self.print_int(self.dead_cycles);
                self.print_str(" consecutive dead cycles");
                self.help(&[
                    "I've concluded that your \\output is awry; it never does a",
                    "\\shipout, so I'm shipping \\box255 out myself. Next time",
                    "increase \\maxdeadcycles if you want me to be more patient!",
                ]);
                self.error();
                self.default_output();
            } else {
                self.output_active = true;
                self.dead_cycles += 1;
                self.push_nest();
                self.mode = -VMODE;
                self.cur_list.mode = self.mode;
                self.cur_list.prev_depth = IGNORE_DEPTH;
                self.cur_list.mode_line = -self.current_line();
                self.begin_token_list(output, OUTPUT_TEXT);
                self.new_save_level(OUTPUT_GROUP);
                self.normal_paragraph();
                self.scan_left_brace();
            }
        } else {
            self.default_output();
        }
    }

    /// §1028 `<Perform the default output routine>`: move the held-over
    /// insertions to the contribution list and hand box 255 to the same
    /// consuming shipout hook as an explicit `\shipout`.
    fn default_output(&mut self) {
        if let Some(head) = self.page_head.take() {
            let tail = self.page_tail.take();
            self.prepend_outer_list(Some(head), tail);
            self.page_tail = None;
        }
        let boxed = self.eqtb.box_regs.get(255);
        self.eqtb.replace_box_reg(255, None);
        if let Some(boxed) = boxed {
            self.ship_out_box(boxed, crate::pdf::ShipoutSource::DefaultOutput);
        }
    }

    /// §1028 `<Resume the page builder after an output routine...>`.
    pub(crate) fn resume_after_output(&mut self) {
        if self.partoken_close(2) {
            return;
        }
        let (loc, len, index) = {
            let input = self.cur_input();
            (input.loc, input.list.len(), input.index)
        };
        if loc < len || (index != OUTPUT_TEXT && index != crate::token::BACKED_UP) {
            self.print_err("Unbalanced output routine");
            self.help(&[
                "Your sneaky output routine has problematic {'s and/or }'s.",
                "I can't handle that very well; good luck.",
            ]);
            self.error();
            loop {
                let (loc, len) = {
                    let input = self.cur_input();
                    (input.loc, input.list.len())
                };
                if loc >= len {
                    break;
                }
                self.get_token();
                if self.done {
                    break;
                }
            }
        }
        self.end_token_list();
        self.end_graf();
        self.unsave();
        self.output_active = false;
        self.insert_penalties = 0;
        if self.eqtb.box_regs.get(255).is_some() {
            self.print_err("Output routine didn't use all of ");
            self.print_esc("box");
            self.print_int(255);
            self.help(&[
                "Your \\output commands should empty \\box255,",
                "e.g., by saying `\\shipout\\box255'.",
                "Proceed; I'll discard its present contents.",
            ]);
            self.box_error(255);
        }
        // The output routine's vlist goes after the held-over insertions.
        if self.cur_list.head.is_some() {
            let head = self.cur_list.head.take();
            let tail = self.cur_list.tail.take();
            match self.page_tail {
                Some(page_tail) if head.is_some() => {
                    self.nodes.set_link(page_tail, head);
                    self.page_tail = tail;
                }
                None => {
                    self.page_head = head;
                    self.page_tail = tail;
                }
                _ => {}
            }
        }
        // Held-over insertions plus that vlist go before contributions.
        if let Some(head) = self.page_head.take() {
            let tail = self.page_tail.take();
            self.prepend_outer_list(Some(head), tail);
        }
        self.pop_nest();
        self.build_page();
    }

    /// §980: append contributions to the current page.  Called after
    /// `\par`/box completion/alignment/insertion/output, exactly as in
    /// tex.web.  It may hand control to the user's output routine; the
    /// main loop resumes only after that routine's closing brace.
    pub fn build_page(&mut self) {
        if self.output_active || self.outer_head().is_none() {
            return;
        }
        loop {
            let Some(p) = self.outer_head() else { break };
            self.update_last_items(p);
            let node = self.nodes.get(p).cloned();
            match node {
                Some(Node::HList(ref b)) | Some(Node::VList(ref b))
                    if self.page_contents < PAGE_BOX_THERE =>
                {
                    let height = b.height;
                    self.start_page_with_topskip(p, height);
                    continue;
                }
                Some(Node::Rule { height, .. }) if self.page_contents < PAGE_BOX_THERE => {
                    self.start_page_with_topskip(p, height);
                    continue;
                }
                Some(Node::HList(b)) | Some(Node::VList(b)) => {
                    self.page_total += self.page_depth + b.height;
                    self.page_depth = b.depth;
                    self.contribute(p);
                }
                Some(Node::Rule { height, depth, .. }) => {
                    self.page_total += self.page_depth + height;
                    self.page_depth = depth;
                    self.contribute(p);
                }
                Some(Node::Whatsit(_)) => self.contribute(p),
                Some(Node::Glue { .. }) => {
                    if self.page_contents < PAGE_BOX_THERE {
                        self.delete_outer(p);
                        continue;
                    }
                    if !self.precedes_break(self.page_tail) {
                        self.update_page_glue(p);
                        self.contribute(p);
                        continue;
                    }
                    if self.check_page_break(p, 0) {
                        return;
                    }
                    self.update_page_glue(p);
                    self.contribute(p);
                }
                Some(Node::Kern { .. }) => {
                    if self.page_contents < PAGE_BOX_THERE {
                        self.delete_outer(p);
                        continue;
                    }
                    let next = self.nodes.link(p);
                    let Some(next) = next else { return };
                    let glue_follows = matches!(self.nodes.get(next), Some(Node::Glue { .. }));
                    if !glue_follows {
                        self.update_page_glue(p);
                        self.contribute(p);
                        continue;
                    }
                    if self.check_page_break(p, 0) {
                        return;
                    }
                    self.update_page_glue(p);
                    self.contribute(p);
                }
                Some(Node::Penalty { penalty }) => {
                    if self.page_contents < PAGE_BOX_THERE {
                        self.delete_outer(p);
                        continue;
                    }
                    if self.check_page_break(p, penalty) {
                        return;
                    }
                    self.contribute(p);
                }
                Some(Node::Mark { .. }) => self.contribute(p),
                Some(Node::Ins { .. }) => {
                    self.append_insertion(p);
                    self.contribute(p);
                }
                _ => {
                    self.contribute(p);
                }
            }
        }
        self.set_outer_empty();
    }

    /// §980 `<Initialize the current page, insert the \.{\\topskip}
    /// glue ahead of p, and goto continue>`.
    fn start_page_with_topskip(&mut self, p: NodeId, height: i32) {
        if self.page_contents == PAGE_EMPTY {
            self.freeze_page_specs(PAGE_BOX_THERE);
        } else {
            self.page_contents = PAGE_BOX_THERE;
        }
        let mut spec = self.eqtb.glue_par(TOP_SKIP_CODE);
        spec.width = if spec.width > height {
            spec.width - height
        } else {
            0
        };
        // §980 `new_skip_param` produces a fresh specification.
        spec.shared_zero = false;
        let q = self.nodes.alloc(Node::Glue {
            spec,
            subtype: TOP_SKIP_CODE as u8 + 1,
            leader: None,
        });
        self.nodes.set_link(q, Some(p));
        self.prepend_outer(q);
    }

    /// True when every remaining contribution would be deleted by
    /// `build_page` on an empty page (leading glue/kern/penalty).
    fn outer_is_all_discardable(&self) -> bool {
        let mut p = self.outer_head();
        while let Some(id) = p {
            match self.nodes.get(id) {
                Some(Node::Glue { .. }) | Some(Node::Kern { .. }) | Some(Node::Penalty { .. }) => {
                    p = self.nodes.link(id)
                }
                _ => return false,
            }
        }
        true
    }

    fn discard_outer_discardables(&mut self) {
        while let Some(id) = self.pop_outer() {
            self.nodes.free_node(id);
        }
    }

    /// §1039 `its_all_over`.
    pub(crate) fn its_all_over(&mut self) -> bool {
        if self.mode > 0 {
            if self.page_head.is_none() && self.outer_head().is_none() && self.dead_cycles == 0 {
                return true;
            }
            // The default output routine ships inline.  After it, the only
            // remaining contributions can be the discardable filler and
            // breakpoint TeX would delete when starting the next empty page;
            // dropping them here avoids manufacturing a blank final page.
            // An explicit `\output` routine must still see box 255, even
            // when every remaining contribution is discardable.
            if self.eqtb.toks_par(OUTPUT_ROUTINE_LOC).is_empty()
                && self.page_head.is_none()
                && self.dead_cycles == 0
                && self.outer_head().is_some()
                && self.outer_is_all_discardable()
            {
                self.discard_outer_discardables();
                if self.outer_head().is_none() {
                    return true;
                }
            }
            self.back_input();
            let hsize = self.eqtb.dimen_par(HSIZE_CODE);
            let null_box = self.nodes.alloc(Node::HList(BoxNode::empty(hsize)));
            self.tail_append(null_box);
            let fill = self.nodes.alloc(Node::Glue {
                spec: GlueSpec {
                    stretch: 65536,
                    stretch_order: 2,
                    ..GlueSpec::default()
                },
                subtype: NORMAL,
                leader: None,
            });
            self.tail_append(fill);
            // tex.web `-@'10000000000`: a forced break.
            let penalty = self.nodes.alloc(Node::Penalty {
                penalty: -1_073_741_824,
            });
            self.tail_append(penalty);
            self.build_page();
        }
        false
    }
}

/// §980/§1208/§1057: register the page-builder primitives and handlers.
pub fn register(r: &mut crate::registry::Registry) {
    r.primitive("pagegoal", SET_PAGE_DIMEN, 0);
    r.primitive("pagetotal", SET_PAGE_DIMEN, 1);
    r.primitive("pagestretch", SET_PAGE_DIMEN, 2);
    r.primitive("pagefilstretch", SET_PAGE_DIMEN, 3);
    r.primitive("pagefillstretch", SET_PAGE_DIMEN, 4);
    r.primitive("pagefilllstretch", SET_PAGE_DIMEN, 5);
    r.primitive("pageshrink", SET_PAGE_DIMEN, 6);
    r.primitive("pagedepth", SET_PAGE_DIMEN, 7);
    r.assign_handler(SET_PAGE_DIMEN, Vm::assign_set_page_dimen);
    r.primitive("mark", MARK, 0);
    r.primitive("marks", MARK, 5);
    r.primitive("insert", INSERT, 0);
    r.primitive("vadjust", VADJUST, 0);
    r.primitive("topmark", TOP_BOT_MARK, 0);
    r.primitive("firstmark", TOP_BOT_MARK, 1);
    r.primitive("botmark", TOP_BOT_MARK, 2);
    r.primitive("splitfirstmark", TOP_BOT_MARK, 3);
    r.primitive("splitbotmark", TOP_BOT_MARK, 4);
    r.primitive("topmarks", TOP_BOT_MARK, 5);
    r.primitive("firstmarks", TOP_BOT_MARK, 6);
    r.primitive("botmarks", TOP_BOT_MARK, 7);
    r.primitive("splitfirstmarks", TOP_BOT_MARK, 8);
    r.primitive("splitbotmarks", TOP_BOT_MARK, 9);
    r.expand_handler(TOP_BOT_MARK, Vm::expand_top_bot_mark);
}
