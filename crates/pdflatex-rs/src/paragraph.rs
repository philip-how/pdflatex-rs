//! Paragraphs and line breaking (`tex.web` §1029-1046, §813-890).
//!
//! This is the first bounded slice of the paragraph builder: horizontal-mode
//! character runs with the ligature/kern program, `\indent`/`\noindent`,
//! `\everypar`, interword glue and space factors, discretionary nodes, and
//! Knuth-Plass line breaking with TeX's active/passive/delta node machinery,
//! fitness classes, demerits and three passes (pre-tolerance, tolerance with
//! hyphenation, emergency stretch).
//!
//! pdfTeX's font expansion and protrusion feed the line breaker's width and
//! badness calculations, then `hpack` applies the selected adjustments.

use crate::Vm;
use crate::arith;
use crate::cmd::*;
use crate::eqtb::*;
use crate::fonts::{LigKern, NON_CHAR};
use crate::ids::*;
use crate::nodes::{BoxNode, Node, PackMode};
use crate::registry::Registry;
use crate::token::*;

pub const INF_PENALTY: i32 = 10_000;
pub const EJECT_PENALTY: i32 = -10_000;
const AWFUL_BAD: i32 = 0x3fff_ffff;
const MAX_HALFWORD: i32 = 65_535;
const KERN_FLAG: u8 = 128;
const STOP_FLAG: u8 = 128;
/// `pdftex.web` §3615: math nodes at or above this subtype are the
/// direction (`\beginL`/`\endL`) markers, not ordinary math shifts.
const L_CODE: u8 = 4;

const VERY_LOOSE_FIT: u8 = 0;
const LOOSE_FIT: u8 = 1;
const DECENT_FIT: u8 = 2;
const TIGHT_FIT: u8 = 3;

const HYPHENATED: bool = true;

#[derive(Clone, Copy, Debug)]
enum LigItem {
    /// A character token that has been looked ahead but not yet placed in
    /// the list (`character(lig_stack)`).
    Char { font: FontId, character: u8 },
    /// A pseudo-ligature (`new_lig_item`); `char_node` is TeX's `lig_ptr`.
    Pseudo {
        character: u16,
        char_node: Option<NodeId>,
    },
}

impl LigItem {
    fn character(&self) -> u16 {
        match self {
            LigItem::Char { character, .. } => *character as u16,
            LigItem::Pseudo { character, .. } => *character,
        }
    }
}

fn push_pending(
    chars: &[u8],
    font: FontId,
    false_bchar: u16,
    stack: &mut Vec<LigItem>,
    pos: &mut usize,
    right_bchar: &mut u16,
    cur_r: &mut u16,
) {
    if *pos < chars.len() {
        let c = chars[*pos];
        *pos += 1;
        stack.push(LigItem::Char { font, character: c });
        *cur_r = if c as u16 == false_bchar {
            NON_CHAR
        } else {
            c as u16
        };
    } else {
        *cur_r = *right_bchar;
    }
}

impl Vm {
    // ---------------------------------------------------------------
    // Paragraph start and end (§1084, §1092-1095, §1139).
    // ---------------------------------------------------------------

    /// §1092: `new_graf`.
    pub fn new_graf(&mut self, indented: bool) {
        self.cur_list.prev_graf = 0;
        // tex.web §1092: `(mode=vmode) or (head<>tail)`; the latter means a
        // nonempty internal vertical list even when head and tail name the
        // same single node.
        if self.mode == VMODE || self.cur_list.head.is_some() {
            let glue = self.new_param_glue(PAR_SKIP_CODE);
            self.tail_append(glue);
        }
        self.push_nest();
        self.mode = HMODE;
        self.cur_list.mode = HMODE;
        self.cur_list.space_factor = 1000;
        let language = self.eqtb.int_par(LANGUAGE_CODE);
        self.hyph.set_cur_lang(language);
        let l = crate::hyph::norm_min(self.eqtb.int_par(LEFT_HYPHEN_MIN_CODE)) as i32;
        let r = crate::hyph::norm_min(self.eqtb.int_par(RIGHT_HYPHEN_MIN_CODE)) as i32;
        let lang = if (0..=255).contains(&language) {
            language
        } else {
            0
        };
        // tex.web `@'100` and `@'200000` are octal 64 and 65536.
        self.cur_list.prev_graf = (l * 64 + r) * 65_536 + lang;
        self.cur_list.clang = lang;
        if indented {
            let indent = self.eqtb.dimen_par(PAR_INDENT_CODE);
            let b = self.nodes.alloc(Node::HList(BoxNode::empty(indent)));
            self.tail_append(b);
        }
        let every = self.eqtb.toks_par(EVERY_PAR_LOC);
        if !every.is_empty() {
            self.begin_token_list(every, EVERY_PAR_TEXT);
        }
        // §1092: `if nest_ptr=1 then build_page` (put parskip glue on page).
        if self.nest.len() == 1 {
            self.build_page();
        }
    }

    /// §1084: `normal_paragraph`.
    pub fn normal_paragraph(&mut self) {
        if self.eqtb.int_par(LOOSENESS_CODE) != 0 {
            self.assign_int_par(LOOSENESS_CODE, 0, false);
        }
        if self.eqtb.dimen_par(HANG_INDENT_CODE) != 0 {
            self.assign_dimen_par(HANG_INDENT_CODE, 0, false);
        }
        if self.eqtb.int_par(HANG_AFTER_CODE) != 1 {
            self.assign_int_par(HANG_AFTER_CODE, 1, false);
        }
        if self.eqtb.par_shape().is_some() {
            self.eqtb.assign_par_shape(None, false);
        }
    }

    /// §1095: `end_graf`.
    pub fn end_graf(&mut self) {
        if self.mode == HMODE {
            if self.cur_list.head.is_none() {
                self.pop_nest();
            } else {
                let widow = self.eqtb.int_par(WIDOW_PENALTY_CODE);
                self.line_break(widow);
            }
            self.normal_paragraph();
            self.error_count = 0;
        }
    }

    // ---------------------------------------------------------------
    // The chief executive's horizontal-mode cases (§1030-1046).
    // ---------------------------------------------------------------

    /// §1038: append the current character and the following run of
    /// character tokens to the current hlist, running the ligature/kern
    /// program.  On return the first non-character token is in
    /// `cur_cmd`/`cur_chr` and `reswitch` is set, matching TeX's
    /// `reswitch` label.
    pub fn main_loop(&mut self) {
        self.fix_language_if_needed();
        let font = self.eqtb.cur_font();
        let mut chars = Vec::new();
        let mut right_bchar = self.font(font).bchar;
        loop {
            let c = self.cur_chr as u8;
            self.adjust_space_factor(c);
            chars.push(c);
            // §1042: `get_next`, then `x_token` only when necessary.
            self.get_next();
            if matches!(self.cur_cmd, LETTER | OTHER_CHAR | CHAR_GIVEN) {
                continue;
            }
            self.x_token();
            if matches!(self.cur_cmd, LETTER | OTHER_CHAR | CHAR_GIVEN) {
                continue;
            }
            if self.cur_cmd == CHAR_NUM {
                self.scan_char_num();
                self.cur_chr = self.cur_val.int();
                continue;
            }
            if self.cur_cmd == NO_BOUNDARY {
                // TeX suppresses the right boundary of the current word;
                // the `\noboundary` token is left to be dispatched, which
                // then sets `cancel_boundary` for the following run.
                right_bchar = NON_CHAR;
                break;
            }
            break;
        }
        let use_left = !self.cancel_boundary && self.font(font).bchar_label.is_some();
        self.cancel_boundary = false;
        self.process_char_run(&chars, font, use_left, right_bchar);
        self.reswitch = true;
    }

    /// `tex.web` §1054 / partoken.ch: a `\language` change while an
    /// unrestricted paragraph is being built contributes a language whatsit
    /// carrying the current hyphen minima (`fix_language`).
    fn fix_language_if_needed(&mut self) {
        if self.mode <= 0 {
            return;
        }
        let language = self.eqtb.int_par(LANGUAGE_CODE);
        let language = if (0..=255).contains(&language) {
            language
        } else {
            0
        };
        if language != self.cur_list.clang {
            let left = crate::hyph::norm_min(self.eqtb.int_par(LEFT_HYPHEN_MIN_CODE));
            let right = crate::hyph::norm_min(self.eqtb.int_par(RIGHT_HYPHEN_MIN_CODE));
            let w = self
                .nodes
                .alloc(Node::Whatsit(crate::nodes::Whatsit::Language {
                    number: language,
                    left_hyphen_min: left,
                    right_hyphen_min: right,
                }));
            self.tail_append(w);
            self.cur_list.clang = language;
        }
    }

    /// §1038: `adjust_space_factor`.
    fn adjust_space_factor(&mut self, c: u8) {
        let s = self.eqtb.sf_code(c);
        if s == 1000 {
            self.cur_list.space_factor = 1000;
        } else if s < 1000 {
            if s > 0 {
                self.cur_list.space_factor = s;
            }
        } else if self.cur_list.space_factor < 1000 {
            self.cur_list.space_factor = 1000;
        } else {
            self.cur_list.space_factor = s;
        }
    }

    /// The main loop's ligature/kern state machine.  TeX drives it from the
    /// input stream; the same algorithm over a collected run of characters
    /// is equivalent because ligature lookahead never crosses a non-character
    /// token.
    fn process_char_run(
        &mut self,
        chars: &[u8],
        main_f: FontId,
        use_left_boundary: bool,
        right_bchar: u16,
    ) {
        if chars.is_empty() {
            return;
        }
        let false_bchar = self.font(main_f).false_bchar;
        let mut right_bchar = right_bchar;
        let mut stack: Vec<LigItem> = Vec::new();
        let mut cur_l: u16 = NON_CHAR;
        let mut cur_r: u16 = NON_CHAR;
        let mut cur_q = self.cur_list.tail;
        let mut ligature_present = false;
        let mut lft_hit = false;
        let mut rt_hit = false;
        let mut ins_disc = false;
        let mut pos = 1usize;

        if use_left_boundary {
            stack.push(LigItem::Char {
                font: main_f,
                character: chars[0],
            });
            // tex.web does not apply `false_bchar` to the first character;
            // that check exists only in the lookahead path.
            cur_r = chars[0] as u16;
        } else {
            // `goto main_loop_move+2`: place the first character directly.
            cur_q = self.cur_list.tail;
            cur_l = chars[0] as u16;
            if !self.append_char_node(main_f, chars[0]) {
                return;
            }
            push_pending(
                chars,
                main_f,
                false_bchar,
                &mut stack,
                &mut pos,
                &mut right_bchar,
                &mut cur_r,
            );
        }

        loop {
            // §1044: find the ligature/kern instruction at the cursor.
            let action = if cur_r != NON_CHAR {
                self.lookup_lig_kern(main_f, cur_l, cur_r)
            } else {
                None
            };
            if let Some(inst) = action {
                if inst.op_byte >= KERN_FLAG {
                    let mark_rt = rt_hit;
                    self.wrapup_lig(
                        main_f,
                        cur_l,
                        cur_q,
                        &mut ligature_present,
                        &mut lft_hit,
                        &mut rt_hit,
                        &mut ins_disc,
                        mark_rt,
                        &stack,
                    );
                    let kern_index = 256 * (inst.op_byte as usize - KERN_FLAG as usize)
                        + inst.remainder as usize;
                    let width = self.font(main_f).kern.get(kern_index).copied().unwrap_or(0);
                    let k = self.nodes.alloc(Node::Kern {
                        width,
                        subtype: crate::nodes::NORMAL,
                    });
                    self.tail_append(k);
                    if !self.move_cursor(
                        main_f,
                        chars,
                        false_bchar,
                        false,
                        &mut stack,
                        &mut pos,
                        &mut cur_l,
                        &mut cur_q,
                        &mut cur_r,
                        &mut ligature_present,
                        &mut right_bchar,
                    ) {
                        break;
                    }
                    continue;
                }
                // Ligature replacement (`tex.web` §1045).
                if cur_l == NON_CHAR {
                    lft_hit = true;
                } else if stack.is_empty() {
                    rt_hit = true;
                }
                match inst.op_byte {
                    1 | 5 => {
                        cur_l = inst.remainder as u16;
                        ligature_present = true;
                    }
                    2 | 6 => {
                        cur_r = inst.remainder as u16;
                        if let Some(top) = stack.last_mut() {
                            match top {
                                LigItem::Char { font, character } => {
                                    let node = self.nodes.alloc(Node::Char {
                                        font: *font,
                                        character: *character,
                                    });
                                    *top = LigItem::Pseudo {
                                        character: cur_r,
                                        char_node: Some(node),
                                    };
                                }
                                LigItem::Pseudo { character, .. } => *character = cur_r,
                            }
                        } else {
                            stack.push(LigItem::Pseudo {
                                character: cur_r,
                                char_node: None,
                            });
                            right_bchar = NON_CHAR;
                        }
                    }
                    3 => {
                        cur_r = inst.remainder as u16;
                        stack.push(LigItem::Pseudo {
                            character: cur_r,
                            char_node: None,
                        });
                    }
                    7 | 11 => {
                        self.wrapup_lig(
                            main_f,
                            cur_l,
                            cur_q,
                            &mut ligature_present,
                            &mut lft_hit,
                            &mut rt_hit,
                            &mut ins_disc,
                            false,
                            &stack,
                        );
                        cur_q = self.cur_list.tail;
                        cur_l = inst.remainder as u16;
                        ligature_present = true;
                    }
                    _ => {
                        cur_l = inst.remainder as u16;
                        ligature_present = true;
                        if stack.is_empty() {
                            let mark_rt = rt_hit;
                            self.wrapup_lig(
                                main_f,
                                cur_l,
                                cur_q,
                                &mut ligature_present,
                                &mut lft_hit,
                                &mut rt_hit,
                                &mut ins_disc,
                                mark_rt,
                                &stack,
                            );
                            if !self.move_cursor(
                                main_f,
                                chars,
                                false_bchar,
                                false,
                                &mut stack,
                                &mut pos,
                                &mut cur_l,
                                &mut cur_q,
                                &mut cur_r,
                                &mut ligature_present,
                                &mut right_bchar,
                            ) {
                                break;
                            }
                            continue;
                        }
                        if !self.move_cursor(
                            main_f,
                            chars,
                            false_bchar,
                            true,
                            &mut stack,
                            &mut pos,
                            &mut cur_l,
                            &mut cur_q,
                            &mut cur_r,
                            &mut ligature_present,
                            &mut right_bchar,
                        ) {
                            break;
                        }
                        continue;
                    }
                }
                if inst.op_byte > 4 && inst.op_byte != 7 && inst.op_byte != 11 {
                    let mark_rt = rt_hit;
                    self.wrapup_lig(
                        main_f,
                        cur_l,
                        cur_q,
                        &mut ligature_present,
                        &mut lft_hit,
                        &mut rt_hit,
                        &mut ins_disc,
                        mark_rt,
                        &stack,
                    );
                    if !self.move_cursor(
                        main_f,
                        chars,
                        false_bchar,
                        false,
                        &mut stack,
                        &mut pos,
                        &mut cur_l,
                        &mut cur_q,
                        &mut cur_r,
                        &mut ligature_present,
                        &mut right_bchar,
                    ) {
                        break;
                    }
                }
                continue;
            }

            // No ligature/kern: `main_loop_wrapup`, then move.
            let mark_rt = rt_hit;
            self.wrapup_lig(
                main_f,
                cur_l,
                cur_q,
                &mut ligature_present,
                &mut lft_hit,
                &mut rt_hit,
                &mut ins_disc,
                mark_rt,
                &stack,
            );
            if !self.move_cursor(
                main_f,
                chars,
                false_bchar,
                false,
                &mut stack,
                &mut pos,
                &mut cur_l,
                &mut cur_q,
                &mut cur_r,
                &mut ligature_present,
                &mut right_bchar,
            ) {
                break;
            }
        }
    }

    /// §1042 `main_loop_move`: advance the cursor one character and append
    /// its node.  Returns false when the run is finished.
    #[allow(clippy::too_many_arguments)]
    fn move_cursor(
        &mut self,
        main_f: FontId,
        chars: &[u8],
        false_bchar: u16,
        keep_cur_l: bool,
        stack: &mut Vec<LigItem>,
        pos: &mut usize,
        cur_l: &mut u16,
        cur_q: &mut Option<NodeId>,
        cur_r: &mut u16,
        ligature_present: &mut bool,
        right_bchar: &mut u16,
    ) -> bool {
        if stack.is_empty() {
            return false;
        }
        let item = stack.pop().unwrap();
        if !keep_cur_l {
            *cur_q = self.cur_list.tail;
        }
        match item {
            LigItem::Char { font, character } => {
                if !keep_cur_l {
                    *cur_l = character as u16;
                }
                if !self.append_char_node(font, character) {
                    return false;
                }
            }
            LigItem::Pseudo {
                character,
                char_node,
            } => {
                if let Some(node) = char_node {
                    self.tail_append(node);
                }
                *cur_l = character;
                *ligature_present = true;
            }
        }
        if stack.is_empty() {
            push_pending(chars, main_f, false_bchar, stack, pos, right_bchar, cur_r);
        } else {
            *cur_r = stack.last().unwrap().character();
        }
        true
    }

    /// §1044: `lig_kern_start`/`lig_kern_restart` scan for `cur_r`.
    fn lookup_lig_kern(&self, main_f: FontId, cur_l: u16, cur_r: u16) -> Option<LigKern> {
        let font = self.font(main_f);
        let mut k = if cur_l == NON_CHAR {
            font.bchar_label?
        } else {
            let ci = font.char_info(cur_l as u8);
            if ci.tag != crate::fonts::LIG_TAG {
                return None;
            }
            ci.remainder as usize
        };
        let first = *font.lig_kern.get(k)?;
        if first.skip_byte > STOP_FLAG {
            k = 256 * first.op_byte as usize + first.remainder as usize;
        }
        loop {
            let inst = *font.lig_kern.get(k)?;
            if inst.next_char as u16 == cur_r && inst.skip_byte <= STOP_FLAG {
                return Some(inst);
            }
            if inst.skip_byte == 0 {
                k += 1;
            } else if inst.skip_byte >= STOP_FLAG {
                return None;
            } else {
                k += inst.skip_byte as usize + 1;
            }
        }
    }

    /// §1045 `wrapup`/`pack_lig`: turn the characters consumed since
    /// `cur_q` into a ligature node when one was formed.
    #[allow(clippy::too_many_arguments)]
    fn wrapup_lig(
        &mut self,
        main_f: FontId,
        cur_l: u16,
        cur_q: Option<NodeId>,
        ligature_present: &mut bool,
        lft_hit: &mut bool,
        rt_hit: &mut bool,
        ins_disc: &mut bool,
        mark_rt: bool,
        stack: &[LigItem],
    ) {
        if cur_l >= NON_CHAR {
            return;
        }
        let has_consumed = match cur_q {
            Some(q) => self.nodes.link(q).is_some(),
            None => self.cur_list.head.is_some(),
        };
        if has_consumed {
            let tail_char = self.cur_list.tail.and_then(|t| self.node_character(t));
            if tail_char == Some(self.font(main_f).hyphen_char as u8) {
                *ins_disc = true;
            }
        }
        if *ligature_present {
            let list = match cur_q {
                Some(q) => self.nodes.link(q),
                None => self.cur_list.head,
            };
            let mut subtype = 0u8;
            if *lft_hit {
                subtype = 2;
                *lft_hit = false;
            }
            if mark_rt && stack.is_empty() {
                subtype += 1;
                *rt_hit = false;
            }
            let lig = self.nodes.alloc(Node::Ligature {
                font: main_f,
                character: cur_l as u8,
                list,
                subtype,
            });
            if let Some(q) = cur_q {
                self.nodes.set_link(q, Some(lig));
            } else {
                self.cur_list.head = Some(lig);
            }
            self.cur_list.tail = Some(lig);
            *ligature_present = false;
        }
        if *ins_disc {
            *ins_disc = false;
            if self.mode > 0 {
                let d = self.new_disc(Node::Disc {
                    replace_count: 0,
                    pre_break: None,
                    post_break: None,
                });
                self.tail_append(d);
            }
        }
    }

    fn node_character(&self, id: NodeId) -> Option<u8> {
        match self.nodes.get(id) {
            Some(Node::Char { character, .. }) | Some(Node::Ligature { character, .. }) => {
                Some(*character)
            }
            _ => None,
        }
    }

    fn append_char_node(&mut self, font: FontId, character: u8) -> bool {
        if !self.font(font).char_exists(character) {
            self.char_warning(font, character);
            return false;
        }
        let n = self.nodes.alloc(Node::Char { font, character });
        self.tail_append(n);
        true
    }

    /// §1121: `char_warning`.
    pub fn char_warning(&mut self, font: FontId, character: u8) {
        if self.eqtb.int_par(TRACING_LOST_CHARS_CODE) <= 0 {
            return;
        }
        self.begin_diagnostic();
        self.print_nl("Missing character: There is no ");
        self.print_char(character as i32);
        self.print_str(" in font ");
        let name = self.font(font).name.clone();
        self.print_str(&name);
        self.print_char(b'!' as i32);
        self.end_diagnostic(false);
    }

    /// §1032: `append_normal_space`.
    pub fn append_normal_space(&mut self) {
        let spec = self.interword_space();
        let n = if self.eqtb.glue_par(SPACE_SKIP_CODE) == GlueSpec::default() {
            self.nodes.alloc(Node::Glue {
                spec,
                subtype: crate::nodes::NORMAL,
                leader: None,
            })
        } else {
            self.nodes.alloc(Node::Glue {
                spec,
                subtype: SPACE_SKIP_CODE as u8 + 1,
                leader: None,
            })
        };
        self.tail_append(n);
    }

    /// §1033: `app_space` when `space_factor<>1000`.
    pub fn app_space(&mut self) {
        let space_factor = self.cur_list.space_factor;
        let mut spec = self.eqtb.glue_par(SPACE_SKIP_CODE);
        if space_factor >= 2000 {
            let x = self.eqtb.glue_par(XSPACE_SKIP_CODE);
            if x != GlueSpec::default() {
                let n = self.nodes.alloc(Node::Glue {
                    spec: x,
                    subtype: XSPACE_SKIP_CODE as u8 + 1,
                    leader: None,
                });
                self.tail_append(n);
                return;
            }
        }
        if spec == GlueSpec::default() {
            spec = self.interword_space();
        }
        if space_factor >= 2000 {
            let extra = self.font_param(self.eqtb.cur_font(), 7).unwrap_or(0);
            spec.width += extra;
        }
        let mut arith_error = false;
        spec.stretch = arith::xn_over_d(spec.stretch, space_factor, 1000, &mut arith_error).0;
        spec.shrink = arith::xn_over_d(spec.shrink, 1000, space_factor, &mut arith_error).0;
        let n = self.nodes.alloc(Node::Glue {
            spec,
            subtype: crate::nodes::NORMAL,
            leader: None,
        });
        self.tail_append(n);
    }

    /// §1095: italic correction.
    pub fn append_italic_correction(&mut self) {
        let Some(tail) = self.cur_list.tail else {
            return;
        };
        let (font, character) = match self.nodes.get(tail) {
            Some(Node::Char { font, character }) => (*font, *character),
            Some(Node::Ligature {
                font,
                character,
                list,
                ..
            }) => {
                let _ = list;
                (*font, *character)
            }
            _ => return,
        };
        let ital = self.font(font).char_italic(character);
        let n = self.nodes.alloc(Node::Kern {
            width: ital,
            subtype: crate::nodes::EXPLICIT,
        });
        self.tail_append(n);
    }

    /// §1109: `\discretionary` and `\-`.
    pub fn append_discretionary(&mut self) {
        let d = self.new_disc(Node::Disc {
            replace_count: 0,
            pre_break: None,
            post_break: None,
        });
        self.tail_append(d);
        if self.cur_chr == 1 {
            let font = self.eqtb.cur_font();
            let c = self.font(font).hyphen_char;
            if (0..256).contains(&c) {
                if self.font(font).char_exists(c as u8) {
                    let ch = self.nodes.alloc(Node::Char {
                        font,
                        character: c as u8,
                    });
                    if let Some(Node::Disc { pre_break, .. }) = self.nodes.get_mut(d) {
                        *pre_break = Some(ch);
                    }
                } else {
                    self.char_warning(font, c as u8);
                }
            }
        } else {
            self.disc_stack.push((d, 0));
            self.new_save_level(DISC_GROUP);
            self.scan_left_brace();
            self.push_nest();
            self.mode = -HMODE;
            self.cur_list.mode = -HMODE;
            self.cur_list.space_factor = 1000;
        }
    }

    /// §1109: `build_discretionary`, called at each closing brace.
    pub fn build_discretionary(&mut self) {
        self.unsave();
        // Prune anything that is not allowed in a discretionary list.
        let head = self.cur_list.head;
        if let Some(mut p) = head {
            let mut prev = None;
            loop {
                let allowed = matches!(
                    self.nodes.get(p),
                    Some(Node::Char { .. })
                        | Some(Node::Kern { .. })
                        | Some(Node::HList(_))
                        | Some(Node::VList(_))
                        | Some(Node::Rule { .. })
                        | Some(Node::Ligature { .. })
                );
                if !allowed {
                    self.print_err("Improper discretionary list");
                    self.help(&["Discretionary lists must contain only boxes and kerns."]);
                    self.error();
                    self.begin_diagnostic();
                    self.print_nl("The following discretionary sublist has been deleted:");
                    self.show_box(p);
                    self.end_diagnostic(true);
                    match prev {
                        Some(q) => self.nodes.set_link(q, None),
                        None => self.cur_list.head = None,
                    }
                    self.cur_list.tail = prev;
                    self.nodes.flush_node_list(Some(p));
                    break;
                }
                prev = Some(p);
                match self.nodes.link(p) {
                    Some(n) => p = n,
                    None => break,
                }
            }
        }
        let n = self.list_length(self.cur_list.head);
        let list = self.take_current_list();
        self.pop_nest();
        let Some((d, stage)) = self.disc_stack.pop() else {
            return;
        };
        if stage == 2 {
            let mut n = n;
            if n > 0 && self.mode.abs() == MMODE {
                self.print_err("Illegal math ");
                self.print_esc("discretionary");
                self.help(&[
                    "Sorry: The third part of a discretionary break must be",
                    "empty, in math formulas. I had to delete your third part.",
                ]);
                self.nodes.flush_node_list(list);
                n = 0;
                self.error();
            } else {
                self.append_list_after_tail(list);
            }
            if n <= 255 {
                if let Some(Node::Disc { replace_count, .. }) = self.nodes.get_mut(d) {
                    *replace_count = n as u8;
                }
            } else {
                self.print_err("Discretionary list is too long");
                self.help(&[
                    "Wow---I never thought anybody would tweak me here.",
                    "You can't seriously need such a huge discretionary list?",
                ]);
                self.error();
            }
        } else {
            if stage == 0 {
                if let Some(Node::Disc { pre_break, .. }) = self.nodes.get_mut(d) {
                    *pre_break = list;
                }
            } else if let Some(Node::Disc { post_break, .. }) = self.nodes.get_mut(d) {
                *post_break = list;
            }
            self.disc_stack.push((d, stage + 1));
            self.new_save_level(DISC_GROUP);
            self.scan_left_brace();
            self.push_nest();
            self.mode = -HMODE;
            self.cur_list.mode = -HMODE;
            self.cur_list.space_factor = 1000;
        }
    }

    fn list_length(&self, list: Option<NodeId>) -> i32 {
        let mut n = 0;
        let mut p = list;
        while let Some(id) = p {
            n += 1;
            p = self.nodes.link(id);
        }
        n
    }

    fn append_list_after_tail(&mut self, list: Option<NodeId>) {
        let Some(head) = list else {
            return;
        };
        match self.cur_list.tail {
            Some(tail) => self.nodes.set_link(tail, Some(head)),
            None => self.cur_list.head = Some(head),
        }
        let mut tail = head;
        while let Some(n) = self.nodes.link(tail) {
            tail = n;
        }
        self.cur_list.tail = Some(tail);
    }

    fn new_disc(&mut self, node: Node) -> NodeId {
        self.nodes.alloc(node)
    }

    /// §1096: `\indent`/`\noindent` in horizontal or math mode.
    pub fn indent_in_hmode(&mut self) {
        if self.cur_chr > 0 {
            let width = self.eqtb.dimen_par(PAR_INDENT_CODE);
            let p = self.nodes.alloc(Node::HList(BoxNode::empty(width)));
            if self.mode.abs() == HMODE {
                self.cur_list.space_factor = 1000;
                self.tail_append(p);
            } else {
                // tex.web §1096: in math mode the paragraph-indent box is
                // the nucleus of an Ord noad (`math_type:=sub_box`), not a
                // bare hlist on the math list.
                let q = self.nodes.alloc(Node::Noad(crate::nodes::NoadNode::new(
                    crate::nodes::ORD_NOAD,
                )));
                if let Some(Node::Noad(noad)) = self.nodes.get_mut(q) {
                    noad.nucleus = crate::nodes::MathField::SubBox(p);
                }
                self.tail_append(q);
            }
        }
    }

    /// §1121: `new_character`.  The caller gets `None` after the
    /// `\tracinglostchars` warning when the glyph is absent.
    fn new_text_character(&mut self, font: FontId, code: i32) -> Option<NodeId> {
        let character = (code & 0xFF) as u8;
        if self.font(font).char_exists(character) {
            Some(self.nodes.alloc(Node::Char { font, character }))
        } else {
            self.char_warning(font, character);
            None
        }
    }

    /// §1120: `make_accent` (`hmode+accent`).  Text accents differ from math
    /// accents: the accent and base are ordinary character nodes separated
    /// by two `acc_kern` kerns, with a whole-character hpack and shift only
    /// when the base height differs from the accent font's x-height.
    pub fn make_accent(&mut self) {
        self.scan_char_num();
        let accent_font = self.eqtb.cur_font();
        let accent_code = self.cur_val.int();
        let Some(mut p) = self.new_text_character(accent_font, accent_code) else {
            // TeX returns without touching the token after the number; if
            // `scan_char_num` backed it up, the main loop reads it normally.
            return;
        };
        let x = self.font_param(accent_font, 5).unwrap_or(0);
        let s = self.font_param(accent_font, 1).unwrap_or(0) as f64 / 65536.0;
        let a = self
            .font(accent_font)
            .char_width((accent_code & 0xFF) as u8);
        // Intervening assignments may change the current font, so the base
        // character is created after they have run.
        self.do_assignments();
        let base_font = self.eqtb.cur_font();
        let mut q = None;
        match self.cur_cmd {
            LETTER | OTHER_CHAR | CHAR_GIVEN => {
                q = self.new_text_character(base_font, self.cur_chr as i32);
            }
            CHAR_NUM => {
                self.scan_char_num();
                q = self.new_text_character(base_font, self.cur_val.int());
            }
            // tex.web §1120: a non-character token is rescanned by the main
            // loop after the accent has been appended on its own.
            _ => self.back_input(),
        }
        if let Some(q) = q {
            let base_char = match self.nodes.get(q) {
                Some(Node::Char { character, .. }) => *character,
                _ => return,
            };
            let t = self.font_param(base_font, 1).unwrap_or(0) as f64 / 65536.0;
            let w = self.font(base_font).char_width(base_char);
            let h = self.font(base_font).char_height(base_char);
            if h != x {
                // The accent must be shifted up or down; hpack gives TeX's
                // height/depth repair around the whole character.
                let boxed = self.hpack(Some(p), 0, PackMode::Additional);
                if let Some(Node::HList(b)) = self.nodes.get_mut(boxed) {
                    b.shift = x - h;
                }
                p = boxed;
            }
            let delta = (((w - a) as f64) / 2.0 + (h as f64) * t - (x as f64) * s).round() as i32;
            let r = self.nodes.alloc(Node::Kern {
                width: delta,
                subtype: crate::nodes::ACC_KERN,
            });
            self.tail_append(r);
            self.nodes.set_link(r, Some(p));
            let second = self.nodes.alloc(Node::Kern {
                width: -a - delta,
                subtype: crate::nodes::ACC_KERN,
            });
            self.nodes.set_link(p, Some(second));
            self.cur_list.tail = Some(second);
            p = q;
        }
        self.tail_append(p);
        self.cur_list.space_factor = 1000;
    }

    /// pdftex.web §17: `\setlanguage`, implemented as an `extension` command.
    /// It always appends a language whatsit in horizontal mode (including
    /// restricted horizontal mode); out-of-range values select language 0.
    pub fn set_language(&mut self) {
        if self.mode.abs() != HMODE {
            self.report_illegal_case();
            return;
        }
        let w = self
            .nodes
            .alloc(Node::Whatsit(crate::nodes::Whatsit::Language {
                number: 0,
                left_hyphen_min: 1,
                right_hyphen_min: 1,
            }));
        self.tail_append(w);
        self.scan_int();
        let value = self.cur_val.int();
        let language = if value <= 0 || value > 255 { 0 } else { value };
        self.cur_list.clang = language;
        let left = crate::hyph::norm_min(self.eqtb.int_par(LEFT_HYPHEN_MIN_CODE));
        let right = crate::hyph::norm_min(self.eqtb.int_par(RIGHT_HYPHEN_MIN_CODE));
        if let Some(Node::Whatsit(crate::nodes::Whatsit::Language {
            number,
            left_hyphen_min,
            right_hyphen_min,
        })) = self.nodes.get_mut(w)
        {
            *number = language;
            *left_hyphen_min = left;
            *right_hyphen_min = right;
        }
    }

    // ---------------------------------------------------------------
    // Line breaking (§813-890).
    // ---------------------------------------------------------------

    /// §813: `line_break`.  Consumes the current horizontal list and leaves
    /// the enclosure in vertical mode with the justified lines appended.
    /// Returns TeX's `just_box` (the final line), still owned by the
    /// enclosure.
    pub fn line_break(&mut self, final_widow_penalty: i32) -> Option<NodeId> {
        let list = self.take_current_list();
        let prev_graf = self.cur_list.prev_graf;
        let mode_line = self.cur_list.mode_line;
        let temp_head = self.nodes.alloc(Node::Penalty { penalty: 0 });
        self.nodes.set_link(temp_head, list);
        self.pop_nest();
        // §813 <Get ready>: the encoded language/hyphenmin data comes from
        // the hmode level; the line base is the enclosing level's prev_graf
        // (normally zero), because TeX has already popped the nest when it
        // creates the starting active node.
        let line_base = self.cur_list.prev_graf;
        let mut breaker = LineBreaker::new(self, temp_head, prev_graf, line_base);
        breaker.run(mode_line, final_widow_penalty);
        let just_box = breaker.last_box;
        breaker.vm.nodes.free_node(temp_head);
        breaker.vm.pack_begin_line = 0;
        just_box
    }

    /// partoken.ch: at the end of a vbox/vtop/vcenter, `\partokencontext>0`
    /// reinserts the paragraph token instead of calling `end_graf`
    /// directly.  Returns true when the caller must leave the box open so
    /// the reinserted token can finish the paragraph first.
    pub fn partoken_box_close(&mut self) -> bool {
        self.partoken_close(1)
    }

    /// Defer closure while the configured paragraph token ends horizontal
    /// mode. Insertions and output routines require context 2, boxes use 1.
    pub(crate) fn partoken_close(&mut self, minimum_context: i32) -> bool {
        if self.eqtb.int_par(PART_TOKEN_CONTEXT_CODE) >= minimum_context && self.mode == HMODE {
            self.back_input();
            self.cur_tok = Token::cs(self.par_loc);
            self.cur_cs = self.par_loc;
            self.back_input();
            if let Some(level) = self.input_stack.last_mut() {
                level.index = INSERTED;
            }
            true
        } else {
            false
        }
    }

    /// §1078: `head_for_vmode`.
    pub fn head_for_vmode(&mut self) {
        if self.mode < 0 {
            if self.cur_cmd != HRULE {
                self.off_save();
            } else {
                self.print_err("You can't use `");
                self.print_esc("hrule");
                self.print_str("' here except with leaders");
                self.help(&[
                    "To put a horizontal rule in an hbox or an alignment,",
                    "you should use \\leaders or \\hrulefill (see The TeXbook).",
                ]);
                self.error();
            }
        } else {
            self.back_input();
            self.cur_tok = Token::cs(self.par_loc);
            self.cur_cs = self.par_loc;
            self.back_input();
            if let Some(level) = self.input_stack.last_mut() {
                level.index = INSERTED;
            }
        }
    }

    /// §1029: `vmode+...` starts a paragraph with the current token
    /// reinserted.
    pub fn start_paragraph_from_token(&mut self) {
        self.back_input();
        self.new_graf(true);
    }
}

/// One active or delta node of the line breaker.  Links are indices into the
/// breaker's `entries` vector; 0 is TeX's `last_active` sentinel.
enum Entry {
    Active {
        link: usize,
        break_node: Option<usize>,
        line_number: i32,
        fitness: u8,
        hyphenated: bool,
        total_demerits: i32,
    },
    Delta {
        link: usize,
        width: [i32; 8],
    },
    Free,
}

struct Passive {
    cur_break: Option<NodeId>,
    prev_break: Option<usize>,
    next_break: Option<usize>,
    serial: i32,
}

/// Identity of an edge-character pointer recorded by pdfTeX's `char_pw`
/// (`pdftex.web:20866-20896`).  The source stores a raw `pointer`: either a
/// one-word `char_node`, or the interior `lig_char(p)` word of a
/// `ligature_node`.  The interior word is *not* in the one-word memory
/// region, and its `type` field is the font number. For font numbers other
/// than the ligature node-type value, source `char_pw` returns zero.
/// The valid font-ID-6 collision remains an unresolved compatibility gap.
///
/// That distinction is observable in `cal_margin_kern_var`
/// (`pdftex.web:20623-20644`): it copies the edge's font/character into a
/// scratch char node, substitutes an expanded font, and then compares
/// `left_pw(#)` with `left_pw(cp)`.  For a ligature edge `left_pw(#)` is
/// zero, so the whole base protrusion becomes margin-kern shrink capacity.
/// A plain char edge gives equal values and contributes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EdgeChar {
    Char { font: FontId, character: u8 },
    LigatureInterior { font: FontId, character: u8 },
}

impl EdgeChar {
    fn font(self) -> FontId {
        match self {
            EdgeChar::Char { font, .. } | EdgeChar::LigatureInterior { font, .. } => font,
        }
    }

    fn character(self) -> u8 {
        match self {
            EdgeChar::Char { character, .. } | EdgeChar::LigatureInterior { character, .. } => {
                character
            }
        }
    }

    /// pdfTeX `left_pw(#)` on the stored pointer.  `char_pw` resets
    /// `last_leftmost_char`, sees a non-char node, and returns zero unless
    /// its `type` field happens to equal `ligature_node`. With font ID 6,
    /// source reads a further physical word, which may belong to another
    /// live node. This is reachable on valid input and is not yet modelled.
    /// Returning zero here preserves a known gap; it is not an exact port
    /// of that path. See FONT6-REFERENCE-DEBUG-2026-11-13.md.
    fn left_pw(self, vm: &Vm) -> i32 {
        match self {
            EdgeChar::Char { font, character } => {
                vm.font_char_pw(font, character, crate::nodes::MarginSide::Left)
            }
            EdgeChar::LigatureInterior { .. } => 0,
        }
    }

    /// One edge's contribution to `cal_margin_kern_var` (`pdftex.web:20623`).
    /// pdfTeX uses `left_pw` for both margins, including for ligature interiors.
    fn margin_kern_variations(self, vm: &mut Vm) -> ((i32, i32), bool) {
        use crate::nodes::MarginSide::Left;
        let (font, character) = (self.font(), self.character());
        let base = self.left_pw(vm);
        let expanded = vm.subst_font_for(font, character, 1000);
        let stretch = if expanded != font {
            base - vm.font_char_pw(expanded, character, Left)
        } else {
            0
        };
        let shrunk = vm.subst_font_for(font, character, -1000);
        let shrink = if shrunk != font {
            vm.font_char_pw(shrunk, character, Left) - base
        } else {
            0
        };
        (
            (stretch, shrink),
            expanded != FontId::NULL && shrunk != FontId::NULL && !vm.done,
        )
    }
}

/// The right margin usually depends only on the current breakpoint. A
/// skippable tail or nested hlist can require a search bounded by the active
/// line's start.
enum BreakRightEdge {
    Fixed(Option<NodeId>),
    Search(NodeId),
}

/// Memoized measurements of one edge during a call to `try_break_inner`.
#[derive(Default)]
struct EdgeProtrusion {
    node: Option<NodeId>,
    character: Option<EdgeChar>,
    width: i32,
    width_generation: u64,
    variations: Option<(u64, (i32, i32))>,
}

impl EdgeProtrusion {
    fn width(&mut self, vm: &Vm, node: Option<NodeId>, side: crate::nodes::MarginSide) -> i32 {
        let generation = vm.font_expand.cache_generation();
        if self.node != node || self.width_generation != generation {
            let (character, width) = LineBreaker::char_pw(vm, node, side);
            *self = Self {
                node,
                character,
                width,
                width_generation: generation,
                variations: None,
            };
        }
        self.width
    }

    fn variations(&mut self, vm: &mut Vm, cache: &mut MarginKernVarCache) -> (i32, i32) {
        let Some(character) = self.character else {
            return (0, 0);
        };
        let generation = vm.font_expand.cache_generation();
        if let Some((cached_generation, result)) = self.variations {
            if generation == cached_generation {
                return result;
            }
        }
        let (result, succeeded) = cache.resolve(vm, character, generation);
        // A missing TFM can report a recoverable error without stopping the VM.
        if succeeded && generation == vm.font_expand.cache_generation() {
            self.variations = Some((generation, result));
        }
        result
    }
}

/// Paragraph-scoped direct-mapped cache for [`EdgeChar::margin_kern_variations`].
///
/// Keyed by `(EdgeChar, cache_generation)` so any font-expansion chain mutation
/// invalidates all entries in O(1), and failed/uninitialized lookups are never cached.
struct MarginKernVarCache {
    generation: u64,
    entries: [Option<(EdgeChar, (i32, i32))>; 128],
}

impl MarginKernVarCache {
    fn new(generation: u64) -> Self {
        Self {
            generation,
            entries: [None; 128],
        }
    }

    #[inline]
    fn resolve(&mut self, vm: &mut Vm, edge: EdgeChar, generation: u64) -> ((i32, i32), bool) {
        if self.generation != generation {
            self.entries.fill(None);
            self.generation = generation;
        }
        let slot = &mut self.entries[edge.character() as usize & 127];
        if let Some((cached_edge, result)) = *slot {
            if cached_edge == edge {
                return (result, true);
            }
        }
        let (result, succeeded) = edge.margin_kern_variations(vm);
        // A missing TFM, uninitialized `elink`, or font rebind can emit diagnostics
        // or change subsequent lookups; only cache clean, side-effect-free hits.
        let elink_ok = vm.font_expand.get(edge.font()).is_none_or(|info| {
            (info.stretch.is_none() && info.shrink.is_none()) || info.elink.is_some()
        });
        if succeeded && elink_ok && generation == vm.font_expand.cache_generation() {
            *slot = Some((edge, result));
        }
        (result, succeeded)
    }
}

struct LineBreaker<'a> {
    vm: &'a mut Vm,
    temp_head: NodeId,
    prev_graf: i32,
    entries: Vec<Entry>,
    passives: Vec<Passive>,
    passive: Option<usize>,
    printed_node: Option<NodeId>,
    pass_number: i32,

    /// pdfTeX `active_width[1..8]`; the last two entries are the total
    /// font stretch/shrink (`pdftex.web:24372-24378`).
    active_width: [i32; 8],
    cur_active_width: [i32; 8],
    background: [i32; 8],
    break_width: [i32; 8],
    disc_width: i32,
    disc_font_stretch: i32,
    disc_font_shrink: i32,
    /// `max_stretch_ratio`/`max_shrink_ratio`/`cur_font_step`
    /// (`pdftex.web:20543-20546`).  Initialized once per `line_break`, not
    /// per pass.
    max_stretch_ratio: i32,
    max_shrink_ratio: i32,
    cur_font_step: i32,
    /// `prev_char_p`: predecessor used by `kern_stretch`/`kern_shrink`.
    prev_char_p: Option<NodeId>,

    threshold: i32,
    second_pass: bool,
    final_pass: bool,
    no_shrink_error_yet: bool,
    cur_p: Option<NodeId>,
    /// The node preceding `cur_p` in the paragraph list, as pdfTeX's global
    /// `prev_p` is used by `total_pw` (`pdftex.web:24665`).
    prev_p: Option<NodeId>,

    easy_line: i32,
    last_special_line: i32,
    first_width: i32,
    second_width: i32,
    first_indent: i32,
    second_indent: i32,

    minimum_demerits: i32,
    minimal_demerits: [i32; 4],
    best_place: [Option<usize>; 4],
    best_pl_line: [i32; 4],

    best_bet: Option<usize>,
    fewest_demerits: i32,
    best_line: i32,
    actual_looseness: i32,

    init_cur_lang: u8,
    init_l_hyf: u8,
    init_r_hyf: u8,
    cur_lang: u8,
    l_hyf: u8,
    r_hyf: u8,
    /// The last line box appended by `post_line_break` (tex.web's global
    /// `just_box`), borrowed by the display-math builder to measure the
    /// interrupted paragraph's final line.
    last_box: Option<NodeId>,
    margin_kern_vars: Option<MarginKernVarCache>,
}

impl<'a> LineBreaker<'a> {
    fn new(
        vm: &'a mut Vm,
        temp_head: NodeId,
        encoded_prev_graf: i32,
        line_base: i32,
    ) -> LineBreaker<'a> {
        let mut sentinel = Entry::Active {
            link: 0,
            break_node: None,
            line_number: MAX_HALFWORD,
            fitness: 0,
            hyphenated: HYPHENATED,
            total_demerits: 0,
        };
        let mut entries = Vec::with_capacity(32);
        entries.push(std::mem::replace(&mut sentinel, Entry::Free));
        // tex.web §813: `prev_graf mod @'200000` (65536), div @'20000000
        // (4194304), and (div @'200000) mod @'100 (mod 64).
        let init_cur_lang = (encoded_prev_graf % 65_536).clamp(0, 255) as u8;
        let init_l_hyf = ((encoded_prev_graf / 4_194_304) as u8).min(63);
        let init_r_hyf = (((encoded_prev_graf / 65_536) % 64) as u8).min(63);
        LineBreaker {
            vm,
            temp_head,
            prev_graf: line_base,
            entries,
            passives: Vec::with_capacity(32),
            passive: None,
            printed_node: Some(temp_head),
            pass_number: 0,
            active_width: [0; 8],
            cur_active_width: [0; 8],
            background: [0; 8],
            break_width: [0; 8],
            disc_width: 0,
            disc_font_stretch: 0,
            disc_font_shrink: 0,
            max_stretch_ratio: -1,
            max_shrink_ratio: -1,
            cur_font_step: -1,
            prev_char_p: None,
            threshold: 0,
            second_pass: false,
            final_pass: false,
            no_shrink_error_yet: true,
            cur_p: None,
            prev_p: None,
            easy_line: 0,
            last_special_line: 0,
            first_width: 0,
            second_width: 0,
            first_indent: 0,
            second_indent: 0,
            minimum_demerits: AWFUL_BAD,
            minimal_demerits: [AWFUL_BAD; 4],
            best_place: [None; 4],
            best_pl_line: [0; 4],
            best_bet: None,
            fewest_demerits: AWFUL_BAD,
            best_line: 0,
            actual_looseness: 0,
            init_cur_lang,
            init_l_hyf,
            init_r_hyf,
            cur_lang: init_cur_lang,
            l_hyf: init_l_hyf,
            r_hyf: init_r_hyf,
            last_box: None,
            margin_kern_vars: None,
        }
    }

    fn run(&mut self, mode_line: i32, final_widow_penalty: i32) {
        self.vm.pack_begin_line = mode_line;
        self.append_par_fill();
        self.init_line_widths();
        // tex.web §816 <Get ready to start>: the background is computed once
        // per paragraph, before the pass loop.  The emergency pass adds its
        // stretch to this array and later passes must keep it.
        self.init_background();
        // pdftex.web `<Get ready to start>`: these are initialized once per
        // line_break, not per pass.
        let level2 = self.vm.eqtb.int_par(PDF_ADJUST_SPACING_CODE) > 1;
        if level2 {
            self.max_stretch_ratio = -1;
            self.max_shrink_ratio = -1;
            self.cur_font_step = -1;
        }

        self.threshold = self.vm.eqtb.int_par(PRETOLERANCE_CODE);
        if self.threshold >= 0 {
            if self.tracing() > 0 {
                self.vm.begin_diagnostic();
                self.vm.print_nl("@firstpass");
            }
            self.second_pass = false;
            self.final_pass = false;
        } else {
            self.threshold = self.vm.eqtb.int_par(TOLERANCE_CODE);
            self.second_pass = true;
            self.final_pass = self.vm.eqtb.dimen_par(EMERGENCY_STRETCH_CODE) <= 0;
            if self.tracing() > 0 {
                self.vm.begin_diagnostic();
            }
        }

        'passes: loop {
            if self.threshold > arith::INF_BAD {
                self.threshold = arith::INF_BAD;
            }
            if self.second_pass {
                self.cur_lang = self.init_cur_lang;
                self.l_hyf = self.init_l_hyf;
                self.r_hyf = self.init_r_hyf;
                self.vm.ensure_trie();
            }
            self.create_initial_active();
            let mut cur_p = self.vm.nodes.link(self.temp_head);
            self.prev_p = cur_p;
            let mut auto_breaking = true;
            while let Some(p) = cur_p {
                if self.vm.done {
                    break;
                }
                if self.entry_link(0) == 0 {
                    break;
                }
                self.cur_p = Some(p);
                let action = match self.vm.nodes.get(p) {
                    Some(Node::Char { font, character }) => {
                        Some((0u8, *font, *character, 0, 0, None, None))
                    }
                    Some(Node::HList(b)) | Some(Node::VList(b)) => {
                        self.active_width[0] += b.width;
                        None
                    }
                    Some(Node::Rule { width, .. }) => {
                        self.active_width[0] += *width;
                        None
                    }
                    Some(Node::Whatsit(crate::nodes::Whatsit::Language {
                        number,
                        left_hyphen_min,
                        right_hyphen_min,
                    })) => {
                        self.cur_lang = (*number).clamp(0, 255) as u8;
                        self.l_hyf = *left_hyphen_min;
                        self.r_hyf = *right_hyphen_min;
                        None
                    }
                    Some(Node::Glue { .. }) => Some((1, FontId::NULL, 0, 0, 0, None, None)),
                    Some(Node::Kern { width, subtype }) => {
                        Some((2, FontId::NULL, *subtype, *width, 0, None, None))
                    }
                    Some(Node::Ligature {
                        font, character, ..
                    }) => Some((3, *font, *character, 0, 0, None, None)),
                    Some(Node::Disc {
                        replace_count,
                        pre_break,
                        post_break,
                    }) => Some((
                        4,
                        FontId::NULL,
                        *replace_count,
                        0,
                        0,
                        *pre_break,
                        *post_break,
                    )),
                    Some(Node::Math { subtype, width }) => {
                        Some((5, FontId::NULL, *subtype, *width, 0, None, None))
                    }
                    Some(Node::Penalty { penalty }) => {
                        Some((6, FontId::NULL, 0, *penalty, 0, None, None))
                    }
                    _ => None,
                };
                match action {
                    Some((0, first_font, first_char, _, _, _, _)) => {
                        let mut last = p;
                        let mut expand_font = None;
                        let mut expand_limits: Option<(Option<FontId>, Option<FontId>)> = None;
                        let mut cur_font = first_font;
                        let mut cur_metrics = self.vm.font(cur_font);
                        let first_width = cur_metrics.char_width(first_char);
                        // Preserve the original addition order for signed widths.
                        let mut width_sum = self.active_width[0] + first_width;
                        let mut stretch_sum = self.active_width[6];
                        let mut shrink_sum = self.active_width[7];
                        if level2 {
                            expand_limits = self.check_expand_pars(first_font);
                            expand_font = Some(first_font);
                            if let Some((sf, kf)) = expand_limits {
                                self.prev_char_p = Some(p);
                                let (st, sh) = self.vm.char_expansion_with_limits(
                                    first_font, sf, kf, first_char, first_width,
                                );
                                stretch_sum += st;
                                shrink_sum += sh;
                            }
                            cur_metrics = self.vm.font(cur_font);
                        }
                        let mut q = self.vm.nodes.link(p);
                        if !level2 {
                            while let Some(c) = q {
                                let Some(Node::Char { font, character }) = self.vm.nodes.get(c)
                                else {
                                    break;
                                };
                                let (font, character) = (*font, *character);
                                if font != cur_font {
                                    cur_font = font;
                                    cur_metrics = self.vm.font(cur_font);
                                }
                                width_sum += cur_metrics.char_width(character);
                                last = c;
                                q = self.vm.nodes.link(c);
                            }
                        } else {
                            while let Some(c) = q {
                                if self.vm.done {
                                    break;
                                }
                                let Some(Node::Char { font, character }) = self.vm.nodes.get(c)
                                else {
                                    break;
                                };
                                let (font, character) = (*font, *character);
                                let w = self.vm.font(font).char_width(character);
                                width_sum += w;
                                // This character run cannot change font
                                // parameters or trigger font substitution.
                                if expand_font != Some(font) {
                                    expand_limits = self.check_expand_pars(font);
                                    expand_font = Some(font);
                                }
                                if let Some((sf, kf)) = expand_limits {
                                    self.prev_char_p = Some(c);
                                    let (st, sh) = self.vm.char_expansion_with_limits(
                                        font, sf, kf, character, w,
                                    );
                                    stretch_sum += st;
                                    shrink_sum += sh;
                                }
                                last = c;
                                q = self.vm.nodes.link(c);
                            }
                            self.active_width[6] = stretch_sum;
                            self.active_width[7] = shrink_sum;
                        }
                        self.active_width[0] = width_sum;
                        // The next breakpoint can start its right-edge scan
                        // here instead of following the same run again.
                        self.prev_p = Some(last);
                        cur_p = q;
                        continue;
                    }
                    Some((1, _, _, _, _, _, _)) => {
                        if auto_breaking {
                            let legal = Self::glue_break_legal(
                                self.prev_p.and_then(|q| self.vm.nodes.get(q)),
                            );
                            if legal {
                                self.try_break(0, false);
                            }
                        }
                        self.check_shrinkage(p);
                        let Some(Node::Glue { spec, .. }) = self.vm.nodes.get(p) else {
                            break;
                        };
                        let spec = *spec;
                        self.active_width[0] += spec.width;
                        self.active_width[1 + spec.stretch_order as usize] += spec.stretch;
                        self.active_width[5] += spec.shrink;
                        if self.second_pass && auto_breaking {
                            self.try_hyphenate(p);
                        }
                    }
                    Some((2, _, subtype, width, _, _, _)) => {
                        if subtype == crate::nodes::EXPLICIT {
                            let legal = auto_breaking
                                && match self.vm.nodes.link(p) {
                                    Some(next) => {
                                        matches!(self.vm.nodes.get(next), Some(Node::Glue { .. }))
                                    }
                                    None => false,
                                };
                            if legal {
                                self.try_break(0, false);
                            }
                        }
                        self.active_width[0] += width;
                        if level2 && subtype == crate::nodes::NORMAL {
                            self.active_width[6] += self.vm.kern_stretch(self.prev_char_p, p);
                            self.active_width[7] += self.vm.kern_shrink(self.prev_char_p, p);
                        }
                    }
                    Some((3, font, character, _, _, _, _)) => {
                        let w = self.vm.font(font).char_width(character);
                        self.active_width[0] += w;
                        if level2 {
                            if let Some((sf, kf)) = self.check_expand_pars(font) {
                                self.prev_char_p = Some(p);
                                let (stretch, shrink) = self
                                    .vm
                                    .char_expansion_with_limits(font, sf, kf, character, w);
                                self.active_width[6] += stretch;
                                self.active_width[7] += shrink;
                            }
                        }
                    }
                    Some((4, _, replace_count, _, _, pre_break, post_break)) => {
                        let mut disc_width = 0;
                        let mut disc_stretch = 0;
                        let mut disc_shrink = 0;
                        if let Some(first) = pre_break {
                            let mut s = Some(first);
                            while let Some(id) = s {
                                self.accumulate_node(
                                    id,
                                    &mut disc_width,
                                    &mut disc_stretch,
                                    &mut disc_shrink,
                                    level2,
                                    1,
                                );
                                s = self.vm.nodes.link(id);
                            }
                            self.disc_width = disc_width;
                            self.disc_font_stretch = disc_stretch;
                            self.disc_font_shrink = disc_shrink;
                            self.active_width[0] += disc_width;
                            self.active_width[6] += disc_stretch;
                            self.active_width[7] += disc_shrink;
                            self.try_break(self.vm.eqtb.int_par(HYPHEN_PENALTY_CODE), true);
                            self.active_width[0] -= disc_width;
                            self.active_width[6] -= disc_stretch;
                            self.active_width[7] -= disc_shrink;
                        } else {
                            self.disc_width = 0;
                            self.disc_font_stretch = 0;
                            self.disc_font_shrink = 0;
                            self.try_break(self.vm.eqtb.int_par(EX_HYPHEN_PENALTY_CODE), true);
                        }
                        let mut r = replace_count;
                        let mut s = self.vm.nodes.link(p);
                        while r > 0 {
                            if let Some(id) = s {
                                let mut w = 0;
                                let mut st = 0;
                                let mut sh = 0;
                                self.accumulate_node(id, &mut w, &mut st, &mut sh, level2, 1);
                                self.active_width[0] += w;
                                self.active_width[6] += st;
                                self.active_width[7] += sh;
                                s = self.vm.nodes.link(id);
                            }
                            r -= 1;
                        }
                        let _ = post_break;
                        self.prev_p = Some(p);
                        cur_p = s;
                        continue;
                    }
                    Some((5, _, subtype, width, _, _, _)) => {
                        auto_breaking = subtype == 1;
                        let legal = auto_breaking
                            && match self.vm.nodes.link(p) {
                                Some(next) => {
                                    matches!(self.vm.nodes.get(next), Some(Node::Glue { .. }))
                                }
                                None => false,
                            };
                        if legal {
                            self.try_break(0, false);
                        }
                        self.active_width[0] += width;
                    }
                    Some((6, _, _, penalty, _, _, _)) => {
                        self.try_break(penalty, false);
                    }
                    _ => {}
                }
                self.prev_p = Some(p);
                cur_p = self.vm.nodes.link(p);
            }

            if self.vm.done {
                break 'passes;
            }
            if cur_p.is_none() {
                self.cur_p = None;
                self.try_break(EJECT_PENALTY, true);
                if self.entry_link(0) != 0 {
                    self.find_best_bet();
                    if self.vm.eqtb.int_par(LOOSENESS_CODE) == 0 {
                        break 'passes;
                    }
                    self.find_best_looseness();
                    if self.actual_looseness == self.vm.eqtb.int_par(LOOSENESS_CODE)
                        || self.final_pass
                    {
                        break 'passes;
                    }
                }
            }
            self.clean_entries();
            if !self.second_pass {
                if self.tracing() > 0 {
                    self.vm.print_nl("@secondpass");
                }
                self.threshold = self.vm.eqtb.int_par(TOLERANCE_CODE);
                self.second_pass = true;
                self.final_pass = self.vm.eqtb.dimen_par(EMERGENCY_STRETCH_CODE) <= 0;
            } else {
                if self.tracing() > 0 {
                    self.vm.print_nl("@emergencypass");
                }
                let e = self.vm.eqtb.dimen_par(EMERGENCY_STRETCH_CODE);
                self.background[1] += e;
                self.final_pass = true;
            }
        }

        if self.vm.done {
            return;
        }
        if self.tracing() > 0 {
            self.vm.end_diagnostic(true);
            self.vm.normalize_selector();
        }
        self.post_line_break(final_widow_penalty);
    }

    fn tracing(&self) -> i32 {
        self.vm.eqtb.int_par(TRACING_PARAGRAPHS_CODE)
    }

    fn append_par_fill(&mut self) {
        let mut tail = self.temp_head;
        while let Some(n) = self.vm.nodes.link(tail) {
            tail = n;
        }
        // §813: an existing final glue node becomes the infinite penalty;
        // otherwise a fresh penalty is appended.
        let tail_glue_leader = match self.vm.nodes.get(tail) {
            Some(Node::Glue { leader, .. }) if tail != self.temp_head => Some(*leader),
            _ => None,
        };
        if let Some(leader) = tail_glue_leader {
            // tex.web §813 changes that glue node into the penalty in place.
            self.vm.nodes.flush_node_list(leader);
            self.vm.nodes.replace_node(
                tail,
                Node::Penalty {
                    penalty: INF_PENALTY,
                },
            );
        } else {
            let p = self.vm.nodes.alloc(Node::Penalty {
                penalty: INF_PENALTY,
            });
            self.vm.nodes.set_link(tail, Some(p));
            tail = p;
        }
        let fill = self.vm.eqtb.glue_par(PAR_FILL_SKIP_CODE);
        let p = self.vm.nodes.alloc(Node::Glue {
            spec: fill,
            subtype: PAR_FILL_SKIP_CODE as u8 + 1,
            leader: None,
        });
        self.vm.nodes.set_link(tail, Some(p));
    }

    fn init_line_widths(&mut self) {
        let par_shape = self.vm.eqtb.par_shape();
        if let Some(shape) = par_shape {
            if !shape.is_empty() {
                self.last_special_line = shape.len() as i32 - 1;
                let last = *shape.last().unwrap();
                self.second_width = last.1;
                self.second_indent = last.0;
            } else {
                self.last_special_line = 0;
                self.second_width = self.vm.eqtb.dimen_par(HSIZE_CODE);
                self.second_indent = 0;
            }
        } else {
            let hang_indent = self.vm.eqtb.dimen_par(HANG_INDENT_CODE);
            if hang_indent == 0 {
                self.last_special_line = 0;
                self.second_width = self.vm.eqtb.dimen_par(HSIZE_CODE);
                self.second_indent = 0;
            } else {
                let hang_after = self.vm.eqtb.int_par(HANG_AFTER_CODE);
                self.last_special_line = hang_after.abs();
                let hsize = self.vm.eqtb.dimen_par(HSIZE_CODE);
                if hang_after < 0 {
                    self.first_width = hsize - hang_indent.abs();
                    self.first_indent = if hang_indent >= 0 { hang_indent } else { 0 };
                    self.second_width = hsize;
                    self.second_indent = 0;
                } else {
                    self.first_width = hsize;
                    self.first_indent = 0;
                    self.second_width = hsize - hang_indent.abs();
                    self.second_indent = if hang_indent >= 0 { hang_indent } else { 0 };
                }
            }
        }
        let looseness = self.vm.eqtb.int_par(LOOSENESS_CODE);
        self.easy_line = if looseness == 0 {
            self.last_special_line
        } else {
            MAX_HALFWORD
        };
    }

    fn init_background(&mut self) {
        // tex.web §816 `<Get ready to start>` / §817 `check_shrinkage`:
        // `\leftskip`/`\rightskip` background is measured once per paragraph,
        // before the pass loop, so the emergency pass can add to it.
        let mut background = [0i32; 8];
        let mut left = self.vm.eqtb.glue_par(LEFT_SKIP_CODE);
        let mut right = self.vm.eqtb.glue_par(RIGHT_SKIP_CODE);
        for spec in [&mut left, &mut right] {
            if spec.shrink_order != 0 && spec.shrink != 0 {
                if self.no_shrink_error_yet {
                    self.no_shrink_error_yet = false;
                    if self.tracing() > 0 {
                        self.vm.end_diagnostic(true);
                    }
                    self.vm
                        .print_err("Infinite glue shrinkage found in a paragraph");
                    self.vm.help(&[
                        "The paragraph just ended includes some glue that has",
                        "infinite shrinkability, e.g., `\\hskip 0pt minus 1fil'.",
                        "Such glue doesn't belong there---it allows a paragraph",
                        "of any length to fit on one line. But it's safe to proceed,",
                        "since the offensive shrinkability has been made finite.",
                    ]);
                    self.vm.error();
                    if self.tracing() > 0 {
                        self.vm.begin_diagnostic();
                    }
                }
                spec.shrink_order = 0;
            }
        }
        background[0] = left.width + right.width;
        background[1] = 0;
        background[2] = 0;
        background[3] = 0;
        background[4] = 0;
        background[1 + left.stretch_order as usize] += left.stretch;
        background[1 + right.stretch_order as usize] += right.stretch;
        background[5] = left.shrink + right.shrink;
        background[6] = 0;
        background[7] = 0;
        self.background = background;
    }

    fn create_initial_active(&mut self) {
        // §818: the starting active node needs no passive node.
        self.active_width = self.background;

        self.entries.truncate(1);
        self.entries[0] = Entry::Active {
            link: 0,
            break_node: None,
            line_number: MAX_HALFWORD,
            fitness: 0,
            hyphenated: HYPHENATED,
            total_demerits: 0,
        };
        self.passives.clear();
        self.passive = None;
        self.printed_node = Some(self.temp_head);
        self.pass_number = 0;
        self.vm.font_in_short_display = FontId::NULL;
        self.minimum_demerits = AWFUL_BAD;
        self.minimal_demerits = [AWFUL_BAD; 4];
        let q = self.entries.len();
        self.entries.push(Entry::Active {
            link: 0,
            break_node: None,
            line_number: self.prev_graf + 1,
            fitness: DECENT_FIT,
            hyphenated: false,
            total_demerits: 0,
        });
        self.set_entry_link(0, q);
        // TeX's `<Initialize the special list heads>` also resets the
        // minimal demerits (done above) and the pass counter.
        self.minimum_demerits = AWFUL_BAD;
        self.best_bet = None;
        self.best_line = 0;
        self.actual_looseness = 0;
        self.fewest_demerits = AWFUL_BAD;
        self.prev_char_p = None;
        self.disc_font_stretch = 0;
        self.disc_font_shrink = 0;
    }

    fn clean_entries(&mut self) {
        self.entries.truncate(1);
        self.entries[0] = Entry::Active {
            link: 0,
            break_node: None,
            line_number: MAX_HALFWORD,
            fitness: 0,
            hyphenated: HYPHENATED,
            total_demerits: 0,
        };
        self.passives.clear();
    }

    #[inline]
    fn entry_link(&self, i: usize) -> usize {
        match self.entries.get(i) {
            Some(Entry::Active { link, .. }) | Some(Entry::Delta { link, .. }) => *link,
            _ => usize::MAX,
        }
    }

    #[inline]
    fn set_entry_link(&mut self, i: usize, link: usize) {
        match self.entries.get_mut(i) {
            Some(Entry::Active { link: l, .. }) | Some(Entry::Delta { link: l, .. }) => *l = link,
            _ => {}
        }
    }

    fn line_number(&self, i: usize) -> i32 {
        match self.entries.get(i) {
            Some(Entry::Active { line_number, .. }) => *line_number,
            _ => MAX_HALFWORD,
        }
    }

    fn total_demerits(&self, i: usize) -> i32 {
        match self.entries.get(i) {
            Some(Entry::Active { total_demerits, .. }) => *total_demerits,
            _ => 0,
        }
    }

    fn break_node(&self, i: usize) -> Option<usize> {
        match self.entries.get(i) {
            Some(Entry::Active { break_node, .. }) => *break_node,
            _ => None,
        }
    }

    /// pdftex.web:25602-25609 `<If node |cur_p| is a legal breakpoint...@>`:
    /// a glue node is a legal breakpoint after a character, after any node
    /// that `precedes_break` accepts, or after a non-explicit kern. The
    /// normal-kern clause is separate from `precedes_break` because that
    /// macro is `type(p) < math_node` and therefore excludes kern nodes.
    fn glue_break_legal(prev: Option<&Node>) -> bool {
        match prev {
            Some(Node::Char { .. }) => true,
            Some(node) => {
                Self::precedes_break(node)
                    || matches!(
                        node,
                        Node::Kern { subtype, .. } if *subtype != crate::nodes::EXPLICIT
                    )
            }
            None => false,
        }
    }

    fn precedes_break(node: &Node) -> bool {
        matches!(
            node,
            Node::HList(_)
                | Node::VList(_)
                | Node::Rule { .. }
                | Node::Ins { .. }
                | Node::Mark { .. }
                | Node::Adjust(_)
                | Node::Ligature { .. }
                | Node::Disc { .. }
                | Node::Whatsit(_)
        )
    }

    fn non_discardable(node: &Node) -> bool {
        Self::precedes_break(node)
    }

    fn node_width(&self, id: NodeId) -> i32 {
        match self.vm.nodes.get(id) {
            Some(Node::Char { font, character }) => self.vm.font(*font).char_width(*character),
            Some(Node::Ligature {
                font, character, ..
            }) => self.vm.font(*font).char_width(*character),
            Some(Node::HList(b)) | Some(Node::VList(b)) => b.width,
            Some(Node::Rule { width, .. }) => *width,
            Some(Node::Kern { width, .. }) => *width,
            Some(Node::Whatsit(crate::nodes::Whatsit::Pdf(
                crate::nodes::PdfWhatsit::RefXform { width, .. },
            )))
            | Some(Node::Whatsit(crate::nodes::Whatsit::Pdf(
                crate::nodes::PdfWhatsit::RefXimage { width, .. },
            ))) => *width,
            _ => 0,
        }
    }

    /// `check_expand_pars` (`pdftex.web:20662`): paragraph-wide step and
    /// limit agreement.  `max_stretch_ratio`/`max_shrink_ratio`/
    /// `cur_font_step` are initialized once by `run`.
    fn check_expand_pars(&mut self, font: FontId) -> Option<(Option<FontId>, Option<FontId>)> {
        if self.vm.done {
            return None;
        }
        let info = match self.vm.font_expand.get(font) {
            Some(info) => *info,
            None => return None,
        };
        if info.step == 0 || (info.stretch.is_none() && info.shrink.is_none()) {
            return None;
        }
        if self.cur_font_step < 0 {
            self.cur_font_step = info.step;
        } else if self.cur_font_step != info.step {
            self.vm.pdf_error_scan(
                "font expansion",
                "using fonts with different step of expansion in one paragraph is not allowed",
            );
            return None;
        }
        if let Some(k) = info.stretch {
            let ratio = self
                .vm
                .font_expand
                .get(k)
                .map(|k| k.expand_ratio)
                .unwrap_or(0);
            if self.max_stretch_ratio < 0 {
                self.max_stretch_ratio = ratio;
            } else if self.max_stretch_ratio != ratio {
                self.vm.pdf_error_scan(
                    "font expansion",
                    "using fonts with different limit of expansion in one paragraph is not allowed",
                );
                return None;
            }
        }
        if let Some(k) = info.shrink {
            let ratio = -self
                .vm
                .font_expand
                .get(k)
                .map(|k| k.expand_ratio)
                .unwrap_or(0);
            if self.max_shrink_ratio < 0 {
                self.max_shrink_ratio = ratio;
            } else if self.max_shrink_ratio != ratio {
                self.vm.pdf_error_scan(
                    "font expansion",
                    "using fonts with different limit of expansion in one paragraph is not allowed",
                );
                return None;
            }
        }
        Some((info.stretch, info.shrink))
    }

    /// `@<Add the width of node |s| to |disc_width|@>` and its subtract
    /// variants (`pdftex.web:24950-25020`, `25554-25695`).  Characters and
    /// ligatures contribute their expansion-width difference; normal kerns
    /// contribute the implicit-kern stretch through `prev_char_p`.
    fn accumulate_node(
        &mut self,
        id: NodeId,
        width: &mut i32,
        stretch: &mut i32,
        shrink: &mut i32,
        level2: bool,
        sign: i32,
    ) {
        let kind = match self.vm.nodes.get(id) {
            Some(Node::Char { font, character })
            | Some(Node::Ligature {
                font, character, ..
            }) => Some((0u8, *font, *character, 0)),
            Some(Node::Kern { width: kw, subtype }) => Some((1, FontId::NULL, *subtype, *kw)),
            _ => None,
        };
        match kind {
            Some((0, font, character, _)) => {
                let w = self.vm.font(font).char_width(character);
                *width += sign * w;
                if level2 {
                    if let Some((sf, kf)) = self.check_expand_pars(font) {
                        self.prev_char_p = Some(id);
                        let (st, sh) = self
                            .vm
                            .char_expansion_with_limits(font, sf, kf, character, w);
                        *stretch += sign * st;
                        *shrink += sign * sh;
                    }
                }
            }
            Some((1, _, subtype, kw)) => {
                *width += sign * kw;
                if level2 && subtype == crate::nodes::NORMAL {
                    *stretch += sign * self.vm.kern_stretch(self.prev_char_p, id);
                    *shrink += sign * self.vm.kern_shrink(self.prev_char_p, id);
                }
            }
            _ => *width += sign * self.node_width(id),
        }
    }

    fn check_shrinkage(&mut self, id: NodeId) {
        let Some(Node::Glue { spec, .. }) = self.vm.nodes.get(id) else {
            return;
        };
        if spec.shrink_order != 0 && spec.shrink != 0 {
            if self.no_shrink_error_yet {
                self.no_shrink_error_yet = false;
                if self.tracing() > 0 {
                    self.vm.end_diagnostic(true);
                }
                self.vm
                    .print_err("Infinite glue shrinkage found in a paragraph");
                self.vm.help(&[
                    "The paragraph just ended includes some glue that has",
                    "infinite shrinkability, e.g., `\\hskip 0pt minus 1fil'.",
                    "Such glue doesn't belong there---it allows a paragraph",
                    "of any length to fit on one line. But it's safe to proceed,",
                    "since the offensive shrinkability has been made finite.",
                ]);
                self.vm.error();
                if self.tracing() > 0 {
                    self.vm.begin_diagnostic();
                }
            }
            if let Some(Node::Glue { spec, .. }) = self.vm.nodes.get_mut(id) {
                spec.shrink_order = 0;
            }
        }
    }

    // ----- try_break (§816-829) ------------------------------------

    fn try_break(&mut self, pi_in: i32, break_type: bool) {
        self.try_break_inner(pi_in, break_type);
        // tex.web §828: after displaying a discretionary break, skip its
        // replacement list so the next display starts after it.
        if self.tracing() > 0 && self.cur_p == self.printed_node {
            if let Some(p) = self.cur_p {
                if let Some(Node::Disc { replace_count, .. }) = self.vm.nodes.get(p) {
                    for _ in 0..*replace_count {
                        if let Some(next) = self
                            .printed_node
                            .and_then(|printed| self.vm.nodes.link(printed))
                        {
                            self.printed_node = Some(next);
                        }
                    }
                }
            }
        }
    }

    fn try_break_inner(&mut self, pi_in: i32, break_type: bool) {
        let mut pi = pi_in;
        if pi.abs() >= INF_PENALTY {
            if pi > 0 {
                return;
            }
            pi = EJECT_PENALTY;
        }
        let mut no_break_yet = true;
        let mut prev_r = 0usize;
        let mut prev_prev_r = 0usize;
        let mut old_l = 0i32;
        let mut line_width = 0i32;
        self.cur_active_width = self.active_width;
        let protrude = self.vm.eqtb.int_par(PDF_PROTRUDE_CHARS_CODE) > 1;
        let expand = self.vm.eqtb.int_par(PDF_ADJUST_SPACING_CODE) > 1;
        let tracing = self.tracing() > 0;
        let line_penalty = self.vm.eqtb.int_par(LINE_PENALTY_CODE);
        let adj_demerits = self.vm.eqtb.int_par(ADJ_DEMERITS_CODE);
        let hyphen_demerits = if self.cur_p.is_some() {
            self.vm.eqtb.int_par(DOUBLE_HYPHEN_DEMERITS_CODE)
        } else {
            self.vm.eqtb.int_par(FINAL_HYPHEN_DEMERITS_CODE)
        };
        let mut right_edge = None;
        let mut line_edges = None;
        let mut left_protrusion = EdgeProtrusion::default();
        let mut right_protrusion = EdgeProtrusion::default();

        loop {
            let r = self.entry_link(prev_r);
            let (r_link, r_break_node, l, r_fitness, r_hyphenated, r_total_demerits) =
                match self.entries.get(r) {
                    Some(Entry::Delta { width, .. }) => {
                        for k in 0..8 {
                            self.cur_active_width[k] += width[k];
                        }
                        prev_prev_r = prev_r;
                        prev_r = r;
                        continue;
                    }
                    Some(Entry::Active {
                        link,
                        break_node,
                        line_number,
                        fitness,
                        hyphenated,
                        total_demerits,
                    }) => (
                        *link,
                        *break_node,
                        *line_number,
                        *fitness,
                        *hyphenated,
                        *total_demerits,
                    ),
                    _ => (usize::MAX, None, MAX_HALFWORD, 0, false, 0),
                };
            if l > old_l {
                if self.minimum_demerits < AWFUL_BAD && (old_l != self.easy_line || r == 0) {
                    self.create_new_active_nodes(
                        r,
                        &mut prev_r,
                        &mut prev_prev_r,
                        &mut no_break_yet,
                        break_type,
                    );
                }
                if r == 0 {
                    return;
                }
                self.compute_new_line_width(l, &mut old_l, &mut line_width);
            }
            let mut shortfall = line_width - self.cur_active_width[0];
            if protrude {
                use crate::nodes::MarginSide::{Left, Right};
                let start = match r_break_node {
                    Some(passive) => self.passives[passive].cur_break,
                    None => self.vm.nodes.link(self.temp_head),
                };
                let right_edge = right_edge.get_or_insert_with(|| self.break_right_edge());
                // Fitness classes may have the same preceding breakpoint.
                let (left, right) = match line_edges {
                    Some((cached_start, left, right)) if cached_start == start => (left, right),
                    _ => {
                        let right = match *right_edge {
                            BreakRightEdge::Fixed(node) => node,
                            BreakRightEdge::Search(tail) => {
                                self.find_protchar_right(start, Some(tail))
                            }
                        };
                        let left = self.break_left_edge(start);
                        line_edges = Some((start, left, right));
                        (left, right)
                    }
                };
                let left = left_protrusion.width(self.vm, left, Left);
                let right = right_protrusion.width(self.vm, right, Right);
                shortfall += left + right;
            }
            if expand && shortfall != 0 {
                let mut margin_kern_stretch = 0;
                let mut margin_kern_shrink = 0;
                if protrude {
                    let cache = self.margin_kern_vars.get_or_insert_with(|| {
                        MarginKernVarCache::new(self.vm.font_expand.cache_generation())
                    });
                    let (left_stretch, left_shrink) = left_protrusion.variations(self.vm, cache);
                    let (right_stretch, right_shrink) = right_protrusion.variations(self.vm, cache);
                    margin_kern_stretch = left_stretch + right_stretch;
                    margin_kern_shrink = left_shrink + right_shrink;
                }
                let total_font_stretch = self.cur_active_width[6] + margin_kern_stretch;
                let total_font_shrink = self.cur_active_width[7] + margin_kern_shrink;
                if shortfall > 0 && total_font_stretch > 0 {
                    let max = self.max_stretch_ratio / self.cur_font_step;
                    if total_font_stretch > shortfall {
                        shortfall = (total_font_stretch / max) / 2;
                    } else {
                        shortfall -= total_font_stretch;
                    }
                } else if shortfall < 0 && total_font_shrink > 0 {
                    let max = self.max_shrink_ratio / self.cur_font_step;
                    if total_font_shrink > -shortfall {
                        shortfall = -((total_font_shrink / max) / 2);
                    } else {
                        shortfall += total_font_shrink;
                    }
                }
            }
            let (b, fit_class) = self.badness_and_fitness(shortfall);
            let mut artificial_demerits = false;
            let node_r_stays_active;
            if b > arith::INF_BAD || pi == EJECT_PENALTY {
                if self.final_pass
                    && self.minimum_demerits == AWFUL_BAD
                    && r_link == 0
                    && prev_r == 0
                {
                    artificial_demerits = true;
                } else if b > self.threshold {
                    self.deactivate(r, &mut prev_r, &mut prev_prev_r);
                    continue;
                }
                node_r_stays_active = false;
            } else {
                prev_r = r;
                if b > self.threshold {
                    continue;
                }
                node_r_stays_active = true;
            }

            let d0 = if artificial_demerits {
                0
            } else {
                let mut d = line_penalty + b;
                if d.abs() >= 10_000 {
                    d = 100_000_000;
                } else {
                    d *= d;
                }
                if pi != 0 {
                    if pi > 0 {
                        d += pi * pi;
                    } else if pi > EJECT_PENALTY {
                        d -= pi * pi;
                    }
                }
                if break_type == HYPHENATED && r_hyphenated {
                    d += hyphen_demerits;
                }
                if (fit_class as i32 - r_fitness as i32).abs() > 1 {
                    d += adj_demerits;
                }
                d
            };
            if tracing {
                self.trace_feasible_break(b, pi, d0, artificial_demerits, r);
            }
            let d = d0 + r_total_demerits;
            if d <= self.minimal_demerits[fit_class as usize] {
                self.minimal_demerits[fit_class as usize] = d;
                self.best_place[fit_class as usize] = r_break_node;
                self.best_pl_line[fit_class as usize] = l;
                if d < self.minimum_demerits {
                    self.minimum_demerits = d;
                }
            }
            if node_r_stays_active {
                continue;
            }
            self.deactivate(r, &mut prev_r, &mut prev_prev_r);
        }
    }

    // ----- character protrusion edge finders (pdftex.web §... ) -----

    /// `prev_rightmost(s,e)` (`pdftex.web:34368`), shared with the margin
    /// kern queries.
    fn prev_rightmost(&self, start: Option<NodeId>, end: Option<NodeId>) -> Option<NodeId> {
        self.vm.nodes.prev_rightmost(start, end)
    }

    /// `cp_skipable` (`pdftex.web:24548`), shared with the margin kern
    /// queries.
    fn cp_skipable(&self, id: Option<NodeId>) -> bool {
        self.vm.nodes.cp_skipable(id)
    }

    /// `find_protchar_left` (`pdftex.web:24591`): the first non-skippable
    /// node from the line head, descending into hlists.
    fn find_protchar_left(&self, start: Option<NodeId>, discardables: bool) -> Option<NodeId> {
        let mut l = start?;
        let empty_hlist = matches!(
            self.vm.nodes.get(l),
            Some(Node::HList(b))
                if b.width == 0 && b.height == 0 && b.depth == 0 && b.list.is_none()
        );
        if self.vm.nodes.link(l).is_some() && empty_hlist {
            l = self.vm.nodes.link(l)?;
        } else if discardables {
            while let Some(next) = self.vm.nodes.link(l) {
                let Some(node) = self.vm.nodes.get(l) else {
                    break;
                };
                if matches!(node, Node::Char { .. }) || Self::non_discardable(node) {
                    break;
                }
                l = next;
            }
        }
        let mut stack: Vec<NodeId> = Vec::new();
        let mut run = true;
        loop {
            let t = l;
            while run {
                let Some(Node::HList(b)) = self.vm.nodes.get(l) else {
                    break;
                };
                let Some(inner) = b.list else { break };
                stack.push(l);
                l = inner;
            }
            while run && self.cp_skipable(Some(l)) {
                while self.vm.nodes.link(l).is_none() && !stack.is_empty() {
                    l = stack.pop().expect("protchar stack level");
                }
                if let Some(next) = self.vm.nodes.link(l) {
                    l = next;
                } else if stack.is_empty() {
                    run = false;
                }
            }
            if t == l {
                break;
            }
        }
        Some(l)
    }

    /// `find_protchar_right` (`pdftex.web:24612`): the last non-skippable
    /// node at the line tail, descending into hlists.
    fn find_protchar_right(&self, start: Option<NodeId>, r: Option<NodeId>) -> Option<NodeId> {
        let mut l = start;
        let mut r = r?;
        let mut stack: Vec<Option<NodeId>> = Vec::new();
        let mut run = true;
        loop {
            let t = r;
            while run {
                let Some(Node::HList(b)) = self.vm.nodes.get(r) else {
                    break;
                };
                let Some(inner) = b.list else { break };
                stack.push(l);
                stack.push(Some(r));
                l = Some(inner);
                r = inner;
                while let Some(next) = self.vm.nodes.link(r) {
                    r = next;
                }
            }
            while run && self.cp_skipable(Some(r)) {
                while Some(r) == l && !stack.is_empty() {
                    r = stack.pop().flatten().expect("protchar right pop");
                    l = stack.pop().expect("protchar left pop");
                }
                if Some(r) != l {
                    let Some(previous) = self.prev_rightmost(l, Some(r)) else {
                        run = false;
                        continue;
                    };
                    r = previous;
                } else if stack.is_empty() {
                    run = false;
                }
            }
            if t == r {
                break;
            }
        }
        Some(r)
    }

    /// The right half of `total_pw` (`pdftex.web:24664`). A nonempty
    /// discretionary pre-break list supplies the edge directly. Otherwise
    /// the scan starts at the node whose link points to the breakpoint.
    fn break_right_edge(&self) -> BreakRightEdge {
        if let Some(Node::Disc {
            pre_break: Some(first),
            ..
        }) = self.cur_p.and_then(|id| self.vm.nodes.get(id))
        {
            let mut last = *first;
            while let Some(next) = self.vm.nodes.link(last) {
                last = next;
            }
            return BreakRightEdge::Fixed(Some(last));
        }
        let tail = self.prev_rightmost(self.prev_p, self.cur_p);
        if let Some(id) = tail {
            if matches!(self.vm.nodes.get(id), Some(Node::HList(b)) if b.list.is_some())
                || self.cp_skipable(Some(id))
            {
                return BreakRightEdge::Search(id);
            }
        }
        BreakRightEdge::Fixed(tail)
    }

    /// The left half of `total_pw`. A discretionary post-break list
    /// supplies its first node directly. Without one, skip its replacement.
    fn break_left_edge(&self, mut start: Option<NodeId>) -> Option<NodeId> {
        if let Some(id) = start {
            if let Some(Node::Disc {
                post_break,
                replace_count,
                ..
            }) = self.vm.nodes.get(id)
            {
                if post_break.is_some() {
                    return *post_break;
                }
                start = self.vm.nodes.link(id);
                for _ in 0..*replace_count {
                    start = start.and_then(|id| self.vm.nodes.link(id));
                }
            }
        }
        self.find_protchar_left(start, true)
    }

    /// `char_pw` (`pdftex.web:20866`) returns the protrusion width and
    /// records whether the edge pointer is a char or a ligature interior.
    fn char_pw(
        vm: &Vm,
        p: Option<NodeId>,
        side: crate::nodes::MarginSide,
    ) -> (Option<EdgeChar>, i32) {
        let edge = match p.and_then(|id| vm.nodes.get(id)) {
            Some(Node::Char { font, character }) => EdgeChar::Char {
                font: *font,
                character: *character,
            },
            Some(Node::Ligature {
                font, character, ..
            }) => EdgeChar::LigatureInterior {
                font: *font,
                character: *character,
            },
            _ => return (None, 0),
        };
        (
            Some(edge),
            vm.font_char_pw(edge.font(), edge.character(), side),
        )
    }

    fn badness_and_fitness(&self, shortfall: i32) -> (i32, u8) {
        if shortfall > 0 {
            if self.cur_active_width[2] != 0
                || self.cur_active_width[3] != 0
                || self.cur_active_width[4] != 0
            {
                (0, DECENT_FIT)
            } else {
                if shortfall > 7_230_584 && self.cur_active_width[1] < 1_663_497 {
                    return (arith::INF_BAD, VERY_LOOSE_FIT);
                }
                let b = arith::badness(shortfall, self.cur_active_width[1]);
                let fit = if b > 12 {
                    if b > 99 { VERY_LOOSE_FIT } else { LOOSE_FIT }
                } else {
                    DECENT_FIT
                };
                (b, fit)
            }
        } else if -shortfall > self.cur_active_width[5] {
            (arith::INF_BAD + 1, TIGHT_FIT)
        } else {
            let b = arith::badness(-shortfall, self.cur_active_width[5]);
            let fit = if b > 12 { TIGHT_FIT } else { DECENT_FIT };
            (b, fit)
        }
    }

    fn compute_new_line_width(&mut self, l: i32, old_l: &mut i32, line_width: &mut i32) {
        if l > self.easy_line {
            *line_width = self.second_width;
            *old_l = MAX_HALFWORD - 1;
        } else {
            *old_l = l;
            if l > self.last_special_line {
                *line_width = self.second_width;
            } else if self.vm.eqtb.par_shape().is_none() {
                *line_width = self.first_width;
            } else if let Some(shape) = self.vm.eqtb.par_shape() {
                *line_width = shape
                    .get((l - 1) as usize)
                    .map(|(_, w)| *w)
                    .unwrap_or(self.first_width);
            }
        }
    }

    fn create_new_active_nodes(
        &mut self,
        r: usize,
        prev_r: &mut usize,
        prev_prev_r: &mut usize,
        no_break_yet: &mut bool,
        break_type: bool,
    ) {
        if *no_break_yet {
            self.compute_break_width(break_type);
            *no_break_yet = false;
        }
        // Insert a delta node to prepare for breaks at cur_p.
        if let Some(Entry::Delta { width, .. }) = self.entries.get_mut(*prev_r) {
            for k in 0..8 {
                width[k] = width[k] - self.cur_active_width[k] + self.break_width[k];
            }
        } else if *prev_r == 0 {
            self.active_width = self.break_width;
        } else {
            let mut width = [0i32; 8];
            for k in 0..8 {
                width[k] = self.break_width[k] - self.cur_active_width[k];
            }
            let q = self.entries.len();
            self.entries.push(Entry::Delta { link: r, width });
            self.set_entry_link(*prev_r, q);
            *prev_prev_r = *prev_r;
            *prev_r = q;
        }

        // Cap the sum before storing it. The subtraction form in
        // WEB can exceed i32 when the best demerits are strongly negative.
        let adj = i64::from(self.vm.eqtb.int_par(ADJ_DEMERITS_CODE)).abs();
        let limit = i64::from(self.minimum_demerits) + adj;
        self.minimum_demerits = limit.min(i64::from(AWFUL_BAD - 1)) as i32;
        for fit_class in 0..4u8 {
            if self.minimal_demerits[fit_class as usize] <= self.minimum_demerits {
                let passive = self.passives.len();
                self.pass_number += 1;
                self.passives.push(Passive {
                    cur_break: self.cur_p,
                    prev_break: self.best_place[fit_class as usize],
                    next_break: None,
                    serial: self.pass_number,
                });
                let q = self.entries.len();
                let line_number = self.best_pl_line[fit_class as usize] + 1;
                let demerits = self.minimal_demerits[fit_class as usize];
                self.entries.push(Entry::Active {
                    link: r,
                    break_node: Some(passive),
                    line_number,
                    fitness: fit_class,
                    hyphenated: break_type,
                    total_demerits: demerits,
                });
                self.set_entry_link(*prev_r, q);
                *prev_r = q;
                if self.tracing() > 0 {
                    self.trace_new_break(passive, line_number, fit_class, break_type, demerits);
                }
            }
            self.minimal_demerits[fit_class as usize] = AWFUL_BAD;
        }
        self.minimum_demerits = AWFUL_BAD;

        if r != 0 {
            let mut width = [0i32; 8];
            for k in 0..8 {
                width[k] = self.cur_active_width[k] - self.break_width[k];
            }
            let q = self.entries.len();
            self.entries.push(Entry::Delta { link: r, width });
            self.set_entry_link(*prev_r, q);
            *prev_prev_r = *prev_r;
            *prev_r = q;
        }
    }

    fn compute_break_width(&mut self, break_type: bool) {
        self.break_width = self.background;
        let mut s = self.cur_p;
        if break_type == HYPHENATED {
            if let Some(cur) = self.cur_p {
                if let Some(Node::Disc {
                    replace_count,
                    post_break,
                    ..
                }) = self.vm.nodes.get(cur)
                {
                    let (replace_count, post_break) = (*replace_count, *post_break);
                    let level2 = self.vm.eqtb.int_par(PDF_ADJUST_SPACING_CODE) > 1;
                    let mut width = self.break_width[0];
                    let mut stretch = self.break_width[6];
                    let mut shrink = self.break_width[7];
                    let mut v = cur;
                    let mut t = replace_count;
                    while t > 0 {
                        if let Some(n) = self.vm.nodes.link(v) {
                            v = n;
                        }
                        self.accumulate_node(v, &mut width, &mut stretch, &mut shrink, level2, -1);
                        t -= 1;
                    }
                    let mut p = post_break;
                    while let Some(n) = p {
                        self.accumulate_node(n, &mut width, &mut stretch, &mut shrink, level2, 1);
                        p = self.vm.nodes.link(n);
                    }
                    width += self.disc_width;
                    stretch += self.disc_font_stretch;
                    shrink += self.disc_font_shrink;
                    self.break_width[0] = width;
                    self.break_width[6] = stretch;
                    self.break_width[7] = shrink;
                    s = if post_break.is_none() {
                        self.vm.nodes.link(v)
                    } else {
                        self.cur_p
                    };
                }
            }
        }
        while let Some(id) = s {
            let Some(node) = self.vm.nodes.get(id) else {
                break;
            };
            match node {
                Node::Char { .. } => break,
                Node::Glue { spec, .. } => {
                    self.break_width[0] -= spec.width;
                    self.break_width[1 + spec.stretch_order as usize] -= spec.stretch;
                    self.break_width[5] -= spec.shrink;
                }
                Node::Penalty { .. } => {}
                Node::Math { width, .. } => self.break_width[0] -= *width,
                Node::Kern { width, subtype } => {
                    if *subtype != crate::nodes::EXPLICIT {
                        break;
                    }
                    self.break_width[0] -= *width;
                }
                _ => break,
            }
            s = self.vm.nodes.link(id);
        }
    }

    fn deactivate(&mut self, r: usize, prev_r: &mut usize, prev_prev_r: &mut usize) {
        self.set_entry_link(*prev_r, self.entry_link(r));
        self.entries[r] = Entry::Free;
        if *prev_r == 0 {
            let r2 = self.entry_link(0);
            if let Some(Entry::Delta { link, width }) = self.entries.get(r2) {
                let (r2_link, r2_width) = (*link, *width);
                for k in 0..8 {
                    self.active_width[k] += r2_width[k];
                }
                self.cur_active_width = self.active_width;
                self.set_entry_link(0, r2_link);
                self.entries[r2] = Entry::Free;
            }
        } else if let Some(Entry::Delta { link, width }) = self.entries.get(*prev_r) {
            let (r2, prev_width) = (*link, *width);
            if r2 == 0 {
                for k in 0..8 {
                    self.cur_active_width[k] -= prev_width[k];
                }
                self.set_entry_link(*prev_prev_r, 0);
                self.entries[*prev_r] = Entry::Free;
                *prev_r = *prev_prev_r;
            } else if let Some(Entry::Delta {
                link: r2_link,
                width: r2_width,
            }) = self.entries.get(r2)
            {
                let (r2_link, r2_width) = (*r2_link, *r2_width);
                for k in 0..8 {
                    self.cur_active_width[k] += r2_width[k];
                }
                if let Some(Entry::Delta { link, width }) = self.entries.get_mut(*prev_r) {
                    for k in 0..8 {
                        width[k] += r2_width[k];
                    }
                    *link = r2_link;
                }
                self.entries[r2] = Entry::Free;
            }
        }
    }

    // ----- break width helpers -------------------------------------

    fn find_best_bet(&mut self) {
        let mut r = self.entry_link(0);
        self.fewest_demerits = AWFUL_BAD;
        while r != 0 {
            if !matches!(self.entries.get(r), Some(Entry::Delta { .. })) {
                if self.total_demerits(r) < self.fewest_demerits {
                    self.fewest_demerits = self.total_demerits(r);
                    self.best_bet = Some(r);
                }
            }
            r = self.entry_link(r);
        }
        self.best_line = self.line_number(self.best_bet.expect("a final active node"));
    }

    fn find_best_looseness(&mut self) {
        let mut r = self.entry_link(0);
        self.actual_looseness = 0;
        let looseness = self.vm.eqtb.int_par(LOOSENESS_CODE);
        while r != 0 {
            if !matches!(self.entries.get(r), Some(Entry::Delta { .. })) {
                let line_diff = self.line_number(r) - self.best_line;
                if (line_diff < self.actual_looseness && looseness <= line_diff)
                    || (line_diff > self.actual_looseness && looseness >= line_diff)
                {
                    self.best_bet = Some(r);
                    self.actual_looseness = line_diff;
                    self.fewest_demerits = self.total_demerits(r);
                } else if line_diff == self.actual_looseness
                    && self.total_demerits(r) < self.fewest_demerits
                {
                    self.best_bet = Some(r);
                    self.fewest_demerits = self.total_demerits(r);
                }
            }
            r = self.entry_link(r);
        }
        self.best_line = self.line_number(self.best_bet.expect("an active node"));
    }

    // ----- post_line_break (§867-897) ------------------------------

    fn post_line_break(&mut self, final_widow_penalty: i32) {
        let mut q = self.break_node(self.best_bet.expect("best bet"));
        let mut cur_p = None;
        while let Some(r) = q {
            q = self.passives[r].prev_break;
            self.passives[r].next_break = cur_p;
            cur_p = Some(r);
        }
        let mut cur_line = self.prev_graf + 1;
        while let Some(p) = cur_p {
            let post_disc_break = self.justify_line(p, cur_line, final_widow_penalty);
            cur_line += 1;
            cur_p = self.passives[p].next_break;
            if cur_p.is_some() && !post_disc_break {
                self.prune_line_start(cur_p.unwrap());
            }
        }
        if cur_line != self.best_line || self.vm.nodes.link(self.temp_head).is_some() {
            self.vm.print_err("Confusion in line breaking");
            self.vm
                .help(&["This can't happen, so we'll just keep going."]);
            self.vm.error();
        }
        self.vm.cur_list.prev_graf = self.best_line - 1;
    }

    fn justify_line(&mut self, passive: usize, cur_line: i32, final_widow_penalty: i32) -> bool {
        let mut q = self.passives[passive].cur_break;
        let mut disc_break = false;
        let mut post_disc_break = false;
        let mut add_rightskip = true;
        if let Some(id) = q {
            let kind = match self.vm.nodes.get(id) {
                Some(Node::Glue { .. }) => 1u8,
                Some(Node::Disc { .. }) => 2,
                Some(Node::Math { .. }) | Some(Node::Kern { .. }) => 3,
                _ => 0,
            };
            match kind {
                1 => {
                    let right = self.vm.eqtb.glue_par(RIGHT_SKIP_CODE);
                    if let Some(Node::Glue { spec, subtype, .. }) = self.vm.nodes.get_mut(id) {
                        *spec = right;
                        *subtype = RIGHT_SKIP_CODE as u8 + 1;
                    }
                    add_rightskip = false;
                }
                2 => {
                    let (head, post) = self.change_disc_to_compulsory(id);
                    if head.is_some() {
                        q = head;
                    }
                    post_disc_break = post;
                    disc_break = true;
                }
                3 => {
                    if let Some(Node::Math { width, .. }) = self.vm.nodes.get_mut(id) {
                        *width = 0;
                    } else if let Some(Node::Kern { width, .. }) = self.vm.nodes.get_mut(id) {
                        *width = 0;
                    }
                }
                _ => {}
            }
        } else {
            let mut t = self.temp_head;
            while let Some(n) = self.vm.nodes.link(t) {
                t = n;
            }
            q = Some(t);
        }
        let mut q = q.unwrap();
        // pdftex.web:25908-25927: insert the right margin kern before the
        // rightskip is attached, using the actual non-skippable edge node.
        if self.vm.eqtb.int_par(PDF_PROTRUDE_CHARS_CODE) > 0 {
            let (prot, ptmp) = if disc_break
                && (matches!(self.vm.nodes.get(q), Some(Node::Char { .. }))
                    || !matches!(self.vm.nodes.get(q), Some(Node::Disc { .. })))
            {
                (Some(q), Some(q))
            } else {
                let first = self.vm.nodes.link(self.temp_head);
                let ptmp = self.prev_rightmost(first, Some(q));
                (self.find_protchar_right(first, ptmp), ptmp)
            };
            let (edge, w) = Self::char_pw(self.vm, prot, crate::nodes::MarginSide::Right);
            if w != 0 {
                if let (Some(ptmp), Some(edge)) = (ptmp, edge) {
                    let k = self.vm.nodes.alloc(Node::MarginKern {
                        width: -w,
                        font: edge.font(),
                        character: edge.character(),
                        side: crate::nodes::MarginSide::Right,
                    });
                    let next = self.vm.nodes.link(ptmp);
                    self.vm.nodes.set_link(k, next);
                    self.vm.nodes.set_link(ptmp, Some(k));
                    if ptmp == q {
                        q = k;
                    }
                }
            }
        }
        // §868: a break at glue has already become \rightskip; otherwise
        // append a fresh \rightskip after q.
        if add_rightskip {
            let right = self.vm.eqtb.glue_par(RIGHT_SKIP_CODE);
            let rs = self.vm.nodes.alloc(Node::Glue {
                spec: right,
                subtype: RIGHT_SKIP_CODE as u8 + 1,
                leader: None,
            });
            let next = self.vm.nodes.link(q);
            self.vm.nodes.set_link(q, Some(rs));
            self.vm.nodes.set_link(rs, next);
            q = rs;
        }

        // §869: put \leftskip at the left and detach this line.
        let rest = self.vm.nodes.link(q);
        self.vm.nodes.set_link(q, None);
        let mut line = self.vm.nodes.link(self.temp_head);
        self.vm.nodes.set_link(self.temp_head, rest);
        // pdftex.web:25988-25998: the left margin kern goes before any
        // leftskip glue and owns the actual edge character.
        if self.vm.eqtb.int_par(PDF_PROTRUDE_CHARS_CODE) > 0 {
            let prot = self.find_protchar_left(line, false);
            let (edge, w) = Self::char_pw(self.vm, prot, crate::nodes::MarginSide::Left);
            if w != 0 {
                if let Some(edge) = edge {
                    let k = self.vm.nodes.alloc(Node::MarginKern {
                        width: -w,
                        font: edge.font(),
                        character: edge.character(),
                        side: crate::nodes::MarginSide::Left,
                    });
                    self.vm.nodes.set_link(k, line);
                    line = Some(k);
                }
            }
        }
        let left = self.vm.eqtb.glue_par(LEFT_SKIP_CODE);
        if left != GlueSpec::default() {
            let ls = self.vm.nodes.alloc(Node::Glue {
                spec: left,
                subtype: LEFT_SKIP_CODE as u8 + 1,
                leader: None,
            });
            self.vm.nodes.set_link(ls, line);
            line = Some(ls);
        }

        // §870: compute the line width and indent.
        let (cur_width, cur_indent) = if cur_line > self.last_special_line {
            (self.second_width, self.second_indent)
        } else if let Some(shape) = self.vm.eqtb.par_shape() {
            shape
                .get((cur_line - 1) as usize)
                .copied()
                .map(|(i, w)| (w, i))
                .unwrap_or((self.first_width, self.first_indent))
        } else {
            (self.first_width, self.first_indent)
        };
        self.vm.adjust_active = true;
        self.vm.adjust_head = None;
        self.vm.adjust_tail = None;
        // `pdftex.web:26044`: level 1 expands after the break, level 2 has
        // already shaped the break with the font stretch/shrink widths.
        let pack_mode = if self.vm.eqtb.int_par(PDF_ADJUST_SPACING_CODE) > 0 {
            PackMode::CalExpandRatio
        } else {
            PackMode::Exactly
        };
        let just_box = self.vm.hpack(line, cur_width, pack_mode);
        self.vm.adjust_active = false;
        if let Some(Node::HList(b)) = self.vm.nodes.get_mut(just_box) {
            b.shift = cur_indent;
        }
        // §871: append the box and any adjustment material.
        self.vm.append_to_vlist(just_box);
        self.last_box = Some(just_box);
        if let Some(head) = self.vm.adjust_head.take() {
            self.vm.append_list(Some(head));
        }
        self.vm.adjust_tail = None;

        // §872: interline/club/widow/broken penalties.
        if cur_line + 1 != self.best_line {
            let mut pen = self.vm.eqtb.int_par(INTER_LINE_PENALTY_CODE);
            if cur_line == self.prev_graf + 1 {
                pen += self.vm.eqtb.int_par(CLUB_PENALTY_CODE);
            }
            if cur_line + 2 == self.best_line {
                pen += final_widow_penalty;
            }
            if disc_break {
                pen += self.vm.eqtb.int_par(BROKEN_PENALTY_CODE);
            }
            if pen != 0 {
                let p = self.vm.nodes.alloc(Node::Penalty { penalty: pen });
                self.vm.tail_append(p);
            }
        }
        post_disc_break
    }

    /// §869 `Change discretionary to compulsory`.
    fn change_disc_to_compulsory(&mut self, q: NodeId) -> (Option<NodeId>, bool) {
        let Some(Node::Disc {
            replace_count,
            pre_break,
            post_break,
        }) = self.vm.nodes.get(q)
        else {
            return (None, false);
        };
        let (replace_count, pre_break, post_break) = (*replace_count, *pre_break, *post_break);
        let mut post_disc_break = false;
        let mut r = if replace_count == 0 {
            self.vm.nodes.link(q)
        } else {
            let mut t = replace_count;
            let mut p = q;
            while t > 1 {
                if let Some(n) = self.vm.nodes.link(p) {
                    p = n;
                }
                t -= 1;
            }
            let s = self.vm.nodes.link(p).expect("disc replacement node");
            let r = self.vm.nodes.link(s);
            self.vm.nodes.set_link(s, None);
            let following = self.vm.nodes.link(q);
            self.vm.nodes.set_link(q, None);
            self.vm.nodes.flush_node_list(following);
            if let Some(Node::Disc {
                replace_count: rc, ..
            }) = self.vm.nodes.get_mut(q)
            {
                *rc = 0;
            }
            r
        };

        if let Some(mut s) = post_break {
            while let Some(n) = self.vm.nodes.link(s) {
                s = n;
            }
            self.vm.nodes.set_link(s, r);
            r = post_break;
            if let Some(Node::Disc { post_break, .. }) = self.vm.nodes.get_mut(q) {
                *post_break = None;
            }
            post_disc_break = true;
        }
        let mut q = q;
        if let Some(mut s) = pre_break {
            self.vm.nodes.set_link(q, Some(s));
            while let Some(n) = self.vm.nodes.link(s) {
                s = n;
            }
            let _ = s;
            if let Some(Node::Disc { pre_break, .. }) = self.vm.nodes.get_mut(q) {
                *pre_break = None;
            }
            q = s;
        }
        self.vm.nodes.set_link(q, r);
        (Some(q), post_disc_break)
    }

    fn prune_line_start(&mut self, next_passive: usize) {
        let cur_break = self.passives[next_passive].cur_break;
        let mut r = self.temp_head;
        loop {
            let Some(q) = self.vm.nodes.link(r) else {
                break;
            };
            if Some(q) == cur_break {
                break;
            }
            let Some(node) = self.vm.nodes.get(q) else {
                break;
            };
            if node.is_char() || Self::non_discardable(node) {
                break;
            }
            if matches!(node, Node::Kern { subtype, .. } if *subtype != crate::nodes::EXPLICIT) {
                break;
            }
            r = q;
        }
        if r != self.temp_head {
            let kept = self.vm.nodes.link(r);
            self.vm.nodes.set_link(r, None);
            let head = self.vm.nodes.link(self.temp_head);
            self.vm.nodes.flush_node_list(head);
            self.vm.nodes.set_link(self.temp_head, kept);
        }
    }

    // ----- tracing (§825-831) -------------------------------------

    fn trace_feasible_break(&mut self, b: i32, pi: i32, d: i32, artificial: bool, r: usize) {
        if self.printed_node != self.cur_p {
            self.print_list_between();
            self.printed_node = self.cur_p;
        }
        self.vm.print_nl("@");
        match self.cur_p.and_then(|p| self.vm.nodes.get(p)) {
            None => self.vm.print_esc("par"),
            Some(Node::Glue { .. }) => {}
            Some(Node::Penalty { .. }) => self.vm.print_esc("penalty"),
            Some(Node::Disc { .. }) => self.vm.print_esc("discretionary"),
            Some(Node::Kern { .. }) => self.vm.print_esc("kern"),
            Some(Node::Math { .. }) => self.vm.print_esc("math"),
            _ => self.vm.print_esc("math"),
        }
        self.vm.print_str(" via @@");
        match self.break_node(r) {
            None => self.vm.print_char(b'0' as i32),
            Some(p) => self.vm.print_int(self.passives[p].serial),
        }
        self.vm.print_str(" b=");
        if b > arith::INF_BAD {
            self.vm.print_char(b'*' as i32);
        } else {
            self.vm.print_int(b);
        }
        self.vm.print_str(" p=");
        self.vm.print_int(pi);
        self.vm.print_str(" d=");
        if artificial {
            self.vm.print_char(b'*' as i32);
        } else {
            self.vm.print_int(d);
        }
    }

    fn trace_new_break(
        &mut self,
        passive: usize,
        line_number: i32,
        fit_class: u8,
        break_type: bool,
        demerits: i32,
    ) {
        self.vm.print_nl("@@");
        self.vm.print_int(self.passives[passive].serial);
        self.vm.print_str(": line ");
        self.vm.print_int(line_number - 1);
        self.vm.print_char(b'.' as i32);
        self.vm.print_int(fit_class as i32);
        if break_type {
            self.vm.print_char(b'-' as i32);
        }
        self.vm.print_str(" t=");
        self.vm.print_int(demerits);
        self.vm.print_str(" -> @@");
        match self.passives[passive].prev_break {
            None => self.vm.print_char(b'0' as i32),
            Some(p) => self.vm.print_int(self.passives[p].serial),
        }
    }

    fn print_list_between(&mut self) {
        self.vm.print_nl("");
        match self.cur_p {
            None => {
                let start = self.printed_node.and_then(|p| self.vm.nodes.link(p));
                self.vm.short_display(start);
            }
            Some(cur) => {
                let save = self.vm.nodes.link(cur);
                self.vm.nodes.set_link(cur, None);
                let start = self.printed_node.and_then(|p| self.vm.nodes.link(p));
                self.vm.short_display(start);
                self.vm.nodes.set_link(cur, save);
            }
        }
    }

    // ----- hyphenation (§890-916) ---------------------------------

    fn try_hyphenate(&mut self, glue: NodeId) {
        let mut prev_s = glue;
        let mut s = self.vm.nodes.link(glue);
        let Some(mut cur) = s else {
            return;
        };
        let mut hf;
        let mut c;
        loop {
            match self.vm.nodes.get(cur) {
                Some(Node::Char { font, character }) => {
                    c = *character;
                    hf = *font;
                }
                Some(Node::Ligature { list, .. }) => {
                    let Some(first) = *list else {
                        s = self.vm.nodes.link(cur);
                        if let Some(n) = s {
                            prev_s = cur;
                            cur = n;
                            continue;
                        } else {
                            return;
                        }
                    };
                    let Some(Node::Char {
                        font: f,
                        character: ch,
                    }) = self.vm.nodes.get(first)
                    else {
                        return;
                    };
                    c = *ch;
                    hf = *f;
                }
                Some(Node::Kern { subtype, .. }) if *subtype == crate::nodes::NORMAL => {
                    s = self.vm.nodes.link(cur);
                    if let Some(n) = s {
                        prev_s = cur;
                        cur = n;
                        continue;
                    } else {
                        return;
                    }
                }
                Some(Node::Whatsit(crate::nodes::Whatsit::Language {
                    number,
                    left_hyphen_min,
                    right_hyphen_min,
                })) => {
                    self.cur_lang = (*number).clamp(0, 255) as u8;
                    self.l_hyf = *left_hyphen_min;
                    self.r_hyf = *right_hyphen_min;
                    s = self.vm.nodes.link(cur);
                    if let Some(n) = s {
                        prev_s = cur;
                        cur = n;
                        continue;
                    } else {
                        return;
                    }
                }
                Some(Node::Whatsit(_)) => {
                    s = self.vm.nodes.link(cur);
                    if let Some(n) = s {
                        prev_s = cur;
                        cur = n;
                        continue;
                    } else {
                        return;
                    }
                }
                // pdftex.web §894: a left/right math node belongs to the
                // punctuation that may precede a word; ordinary math
                // on/off nodes end the search.
                Some(Node::Math { subtype, .. }) if *subtype >= L_CODE => {
                    s = self.vm.nodes.link(cur);
                    if let Some(n) = s {
                        prev_s = cur;
                        cur = n;
                        continue;
                    } else {
                        return;
                    }
                }
                _ => return,
            }
            let lc = self.vm.hyph_lc_code(c);
            if lc == 0 {
                // §894: nonletters are skipped while looking for the first
                // letter.  This is how quoted words (` ``physical'' ') and
                // words after punctuation reach the pattern matcher.
                s = self.vm.nodes.link(cur);
                if let Some(n) = s {
                    prev_s = cur;
                    cur = n;
                    continue;
                } else {
                    return;
                }
            }
            if lc == c || self.vm.eqtb.int_par(UC_HYPH_CODE) > 0 {
                break;
            }
            return;
        }
        let hyphen_char = self.vm.font(hf).hyphen_char;
        if !(0..256).contains(&hyphen_char) {
            return;
        }
        let ha = prev_s;

        // Which characters belong to the word?
        let mut hu = [NON_CHAR; 66];
        let mut hc = [0u8; 66];
        let mut hn = 0usize;
        let mut hb = None;
        let mut hyf_bchar = self.vm.font(hf).bchar;
        loop {
            match self.vm.nodes.get(cur) {
                Some(Node::Char { font, character }) => {
                    let (font, character) = (*font, *character);
                    if font != hf {
                        break;
                    }
                    hyf_bchar = character as u16;
                    let lc = self.vm.hyph_lc_code(character);
                    if lc == 0 {
                        break;
                    }
                    if hn == 63 {
                        break;
                    }
                    hb = Some(cur);
                    hn += 1;
                    hu[hn] = character as u16;
                    hc[hn] = lc;
                    hyf_bchar = NON_CHAR;
                }
                Some(Node::Ligature {
                    font,
                    list,
                    subtype,
                    ..
                }) => {
                    let (font, list, subtype) = (*font, *list, *subtype);
                    if font != hf {
                        break;
                    }
                    let mut j = hn;
                    let mut q = list;
                    if let Some(first) = q {
                        if let Some(Node::Char { character, .. }) = self.vm.nodes.get(first) {
                            hyf_bchar = *character as u16;
                        }
                    }
                    let mut ok = true;
                    while let Some(id) = q {
                        let Some(Node::Char { character, .. }) = self.vm.nodes.get(id) else {
                            break;
                        };
                        let character = *character;
                        let lc = self.vm.hyph_lc_code(character);
                        if lc == 0 {
                            ok = false;
                            break;
                        }
                        if j == 63 {
                            ok = false;
                            break;
                        }
                        j += 1;
                        hu[j] = character as u16;
                        hc[j] = lc;
                        q = self.vm.nodes.link(id);
                    }
                    if !ok {
                        break;
                    }
                    hb = Some(cur);
                    hn = j;
                    hyf_bchar = if subtype % 2 == 1 {
                        self.vm.font(hf).bchar
                    } else {
                        NON_CHAR
                    };
                }
                Some(Node::Kern { subtype, .. }) if *subtype == crate::nodes::NORMAL => {
                    hb = Some(cur);
                    hyf_bchar = self.vm.font(hf).bchar;
                }
                _ => break,
            }
            s = self.vm.nodes.link(cur);
            let Some(n) = s else {
                break;
            };
            cur = n;
        }
        if hn < (self.l_hyf as usize + self.r_hyf as usize) {
            return;
        }
        // §897: nodes after hb must permit hyphenation.
        loop {
            let Some(node) = self.vm.nodes.get(cur) else {
                break;
            };
            match node {
                Node::Char { .. } => {}
                Node::Ligature { .. } => {}
                Node::Kern { subtype, .. } if *subtype == crate::nodes::NORMAL => {}
                Node::Math { subtype, .. } if *subtype >= L_CODE => break,
                Node::Kern { .. }
                | Node::Whatsit(_)
                | Node::Glue { .. }
                | Node::Penalty { .. }
                | Node::Ins { .. }
                | Node::Adjust(_)
                | Node::Mark { .. } => break,
                _ => return,
            }
            match self.vm.nodes.link(cur) {
                Some(n) => cur = n,
                None => break,
            }
        }
        let Some(hb) = hb else {
            return;
        };

        self.vm.ensure_trie();
        let mut hyf = [0u8; 66];
        self.vm.hyph.hyphenate_into(
            &hc[1..=hn],
            self.cur_lang,
            self.l_hyf,
            self.r_hyf,
            &mut hyf[..=hn],
        );
        if !(self.l_hyf as usize..=hn - self.r_hyf as usize).any(|j| hyf[j] % 2 == 1) {
            return;
        }

        self.replace_hyphenated_word(ha, hb, hf, hyphen_char as u8, hyf_bchar, hu, hc, hyf, hn);
    }

    #[allow(clippy::too_many_arguments)]
    fn replace_hyphenated_word(
        &mut self,
        ha: NodeId,
        hb: NodeId,
        hf: FontId,
        hyf_char: u8,
        hyf_bchar: u16,
        mut hu: [u16; 66],
        hc: [u8; 66],
        mut hyf: [u8; 66],
        hn: usize,
    ) {
        let q = self.vm.nodes.link(hb);
        self.vm.nodes.set_link(hb, None);
        let r = self.vm.nodes.link(ha);
        self.vm.nodes.set_link(ha, None);
        let mut bchar = hyf_bchar;
        let init_list: Option<NodeId>;
        let mut init_lig = false;
        let mut init_lft = false;
        let s;
        let j;
        let ha_kind = match self.vm.nodes.get(ha) {
            Some(Node::Char { font, character }) => Some((0u8, *font, *character, None, 0)),
            Some(Node::Ligature {
                font,
                list,
                subtype,
                character,
            }) => Some((1, *font, *character, *list, *subtype)),
            _ => None,
        };
        match ha_kind {
            Some((0, font, character, _, _)) => {
                if font != hf {
                    // found2
                    s = ha;
                    j = 0;
                    hu[0] = NON_CHAR;
                    init_lig = false;
                    init_list = None;
                    self.vm.nodes.flush_node_list(r);
                    self.reconstitute_discs(
                        s, q, hf, hyf_char, &mut bchar, &mut hu, &hc, &mut hyf, hn, j, init_list,
                        init_lig, init_lft,
                    );
                    return;
                }
                init_list = Some(ha);
                init_lig = false;
                hu[0] = character as u16;
            }
            Some((1, font, character, list, subtype)) => {
                if font != hf {
                    s = ha;
                    j = 0;
                    hu[0] = NON_CHAR;
                    init_lig = false;
                    init_list = None;
                    self.vm.nodes.flush_node_list(r);
                    self.reconstitute_discs(
                        s, q, hf, hyf_char, &mut bchar, &mut hu, &hc, &mut hyf, hn, j, init_list,
                        init_lig, init_lft,
                    );
                    return;
                }
                init_list = list;
                init_lig = true;
                init_lft = subtype > 1;
                hu[0] = character as u16;
                if init_list.is_none() && init_lft {
                    hu[0] = NON_CHAR;
                    init_lig = false;
                }
                self.vm.nodes.free_node(ha);
            }
            _ => {
                if let Some(first) = r {
                    if let Some(Node::Ligature { subtype, .. }) = self.vm.nodes.get(first) {
                        if *subtype > 1 {
                            s = ha;
                            j = 0;
                            hu[0] = NON_CHAR;
                            init_lig = false;
                            init_list = None;
                            self.vm.nodes.flush_node_list(r);
                            self.reconstitute_discs(
                                s, q, hf, hyf_char, &mut bchar, &mut hu, &hc, &mut hyf, hn, j,
                                init_list, init_lig, init_lft,
                            );
                            return;
                        }
                    }
                }
                j = 1;
                s = ha;
                init_list = None;
                self.vm.nodes.flush_node_list(r);
                self.reconstitute_discs(
                    s, q, hf, hyf_char, &mut bchar, &mut hu, &hc, &mut hyf, hn, j, init_list,
                    init_lig, init_lft,
                );
                return;
            }
        }
        // Find the node before ha.
        let mut p = self.temp_head;
        while let Some(n) = self.vm.nodes.link(p) {
            if n == ha {
                break;
            }
            p = n;
        }
        s = p;
        j = 0;
        self.vm.nodes.flush_node_list(r);
        self.reconstitute_discs(
            s, q, hf, hyf_char, &mut bchar, &mut hu, &hc, &mut hyf, hn, j, init_list, init_lig,
            init_lft,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn reconstitute_discs(
        &mut self,
        mut s: NodeId,
        q: Option<NodeId>,
        hf: FontId,
        hyf_char: u8,
        bchar: &mut u16,
        hu: &mut [u16; 66],
        _hc: &[u8; 66],
        hyf: &mut [u8; 66],
        hn: usize,
        mut j: usize,
        init_list: Option<NodeId>,
        init_lig: bool,
        init_lft: bool,
    ) {
        let hold_head = self.vm.nodes.alloc(Node::Penalty { penalty: 0 });
        let mut ctx = HyphCtx {
            hf,
            hu: *hu,
            hyf: *hyf,
            hold_head,
            init_list,
            init_lig,
            init_lft,
            hyphen_passed: 0,
        };
        let mut l;
        loop {
            l = j;
            j = self.reconstitute(&mut ctx, j, hn, *bchar, hyf_char as u16) + 1;
            if ctx.hyphen_passed == 0 {
                let head = self.vm.nodes.link(hold_head);
                self.vm.nodes.set_link(s, head);
                while let Some(n) = self.vm.nodes.link(s) {
                    s = n;
                }
                if ctx.hyf.get(j.wrapping_sub(1)).map(|v| v % 2 == 1) == Some(true) {
                    l = j;
                    ctx.hyphen_passed = j - 1;
                    self.vm.nodes.set_link(hold_head, None);
                }
            }
            if ctx.hyphen_passed > 0 {
                loop {
                    let r = self.vm.nodes.alloc(Node::Disc {
                        replace_count: 0,
                        pre_break: None,
                        post_break: None,
                    });
                    let hold = self.vm.nodes.link(hold_head);
                    self.vm.nodes.set_link(r, hold);
                    let mut major_tail = r;
                    let mut r_count = 0i32;
                    while let Some(n) = self.vm.nodes.link(major_tail) {
                        major_tail = n;
                        r_count += 1;
                    }
                    let mut i = ctx.hyphen_passed;
                    ctx.hyf[i] = 0;

                    // §914: put hu[l..i] and a hyphen into pre_break.
                    let hyf_node = self.new_character(hf, hyf_char);
                    let mut c_saved = 0u16;
                    if hyf_node.is_some() {
                        i += 1;
                        c_saved = ctx.hu[i];
                        ctx.hu[i] = hyf_char as u16;
                    }
                    let mut minor_tail: Option<NodeId> = None;
                    let mut pre_head: Option<NodeId> = None;
                    while l <= i {
                        let next =
                            self.reconstitute(&mut ctx, l, i, self.vm.font(hf).bchar, NON_CHAR) + 1;
                        let hold = self.vm.nodes.link(hold_head);
                        append_hyph_list(&mut self.vm.nodes, &mut pre_head, &mut minor_tail, hold);
                        if next == l {
                            break;
                        }
                        l = next;
                    }
                    if hyf_node.is_some() {
                        ctx.hu[i] = c_saved;
                        l = i;
                    }
                    if let Some(Node::Disc { pre_break, .. }) = self.vm.nodes.get_mut(r) {
                        *pre_break = pre_head;
                    }

                    // §915: put hu[i+1..] into post_break until the
                    // branches synchronize, extending the replacement list.
                    let mut post_head: Option<NodeId> = None;
                    minor_tail = None;
                    let mut c_loc = 0usize;
                    if self.vm.font(hf).bchar_label.is_some() && l > 0 {
                        l -= 1;
                        c_saved = ctx.hu[l];
                        c_loc = l;
                        ctx.hu[l] = NON_CHAR;
                    }
                    while l < j {
                        loop {
                            let next = self.reconstitute(&mut ctx, l, hn, *bchar, NON_CHAR) + 1;
                            l = next;
                            if c_loc > 0 {
                                ctx.hu[c_loc] = c_saved;
                                c_loc = 0;
                            }
                            let hold = self.vm.nodes.link(hold_head);
                            append_hyph_list(
                                &mut self.vm.nodes,
                                &mut post_head,
                                &mut minor_tail,
                                hold,
                            );
                            if l >= j {
                                break;
                            }
                        }
                        while l > j {
                            j = self.reconstitute(&mut ctx, j, hn, *bchar, NON_CHAR) + 1;
                            let hold = self.vm.nodes.link(hold_head);
                            self.vm.nodes.set_link(major_tail, hold);
                            while let Some(n) = self.vm.nodes.link(major_tail) {
                                major_tail = n;
                                r_count += 1;
                            }
                        }
                    }
                    if let Some(Node::Disc { post_break, .. }) = self.vm.nodes.get_mut(r) {
                        *post_break = post_head;
                    }

                    if r_count > 127 {
                        let next = self.vm.nodes.link(r);
                        self.vm.nodes.set_link(s, next);
                        self.vm.nodes.set_link(r, None);
                        self.vm.nodes.flush_node_list(Some(r));
                    } else {
                        self.vm.nodes.set_link(s, Some(r));
                        if let Some(Node::Disc { replace_count, .. }) = self.vm.nodes.get_mut(r) {
                            *replace_count = r_count as u8;
                        }
                    }
                    s = major_tail;
                    ctx.hyphen_passed = j.saturating_sub(1);
                    self.vm.nodes.set_link(hold_head, None);
                    if ctx.hyf.get(j.wrapping_sub(1)).map(|v| v % 2 == 1) != Some(true) {
                        break;
                    }
                }
            }
            if j > hn {
                break;
            }
        }
        self.vm.nodes.set_link(s, q);
        let init = ctx.init_list;
        self.vm.nodes.free_node(hold_head);
        // tex.web flushes `init_list` after reconstituting the word; its
        // character nodes were copied into the translation list.
        self.vm.nodes.flush_node_list(init);
    }

    fn new_character(&mut self, font: FontId, c: u8) -> Option<NodeId> {
        if self.vm.font(font).char_exists(c) {
            Some(self.vm.nodes.alloc(Node::Char { font, character: c }))
        } else {
            self.vm.char_warning(font, c);
            None
        }
    }

    /// §913: `reconstitute`.
    #[allow(clippy::too_many_arguments)]
    fn reconstitute(
        &mut self,
        ctx: &mut HyphCtx,
        j_in: usize,
        n: usize,
        bchar: u16,
        hchar: u16,
    ) -> usize {
        ctx.hyphen_passed = 0;
        let hold_head = ctx.hold_head;
        let mut t = hold_head;
        self.vm.nodes.set_link(hold_head, None);
        let mut w = 0i32;
        let mut j = j_in;
        let mut cur_l: u16;
        let mut cur_r: u16;
        let mut cur_rh: u16;
        let mut cur_q = t;
        let mut ligature_present = false;
        let mut lft_hit = false;
        let mut rt_hit = false;
        let mut bchar_local = bchar;
        let mut hchar_local = hchar;
        let mut lig_stack: Vec<LigItem> = Vec::new();

        cur_l = ctx.hu[j];
        if j == 0 {
            ligature_present = ctx.init_lig;
            let mut p = ctx.init_list;
            if ligature_present {
                lft_hit = ctx.init_lft;
            }
            while let Some(id) = p {
                let Some(Node::Char { character, .. }) = self.vm.nodes.get(id) else {
                    break;
                };
                let character = *character;
                self.append_char_to(&mut t, ctx.hf, character);
                p = self.vm.nodes.link(id);
            }
        } else if cur_l < NON_CHAR {
            self.append_char_to(&mut t, ctx.hf, cur_l as u8);
        }

        let (r0, rh0) = hyph_set_cur_r(j, n, bchar_local, hchar_local, &ctx.hu, &ctx.hyf);
        cur_r = r0;
        cur_rh = rh0;

        'outer: loop {
            // Set up the lig/kern instruction at the cursor.  A missing
            // program is TeX's `goto done`: still run the append-translation
            // step below (it may hold a pending ligature/kern).
            let mut q_inst = LigKern::default();
            let mut _k = 0usize;
            let mut have_instruction = true;
            if cur_l == NON_CHAR {
                if let Some(k0) = self.vm.font(ctx.hf).bchar_label {
                    _k = k0;
                    let Some(q) = self.vm.font(ctx.hf).lig_kern.get(k0).copied() else {
                        break;
                    };
                    q_inst = q;
                } else {
                    have_instruction = false;
                }
            } else {
                let ci = self.vm.font(ctx.hf).char_info(cur_l as u8);
                if ci.tag != crate::fonts::LIG_TAG {
                    have_instruction = false;
                } else {
                    let k0 = ci.remainder as usize;
                    let Some(q) = self.vm.font(ctx.hf).lig_kern.get(k0).copied() else {
                        break;
                    };
                    if q.skip_byte > STOP_FLAG {
                        let k1 = 256 * q.op_byte as usize + q.remainder as usize;
                        let Some(q1) = self.vm.font(ctx.hf).lig_kern.get(k1).copied() else {
                            break;
                        };
                        _k = k1;
                        q_inst = q1;
                    } else {
                        _k = k0;
                        q_inst = q;
                    }
                }
            }
            if !have_instruction {
                // Fall through to the translation append below.
            }
            while have_instruction {
                let test_char = if cur_rh < NON_CHAR { cur_rh } else { cur_r };
                if q_inst.next_char as u16 == test_char && q_inst.skip_byte <= STOP_FLAG {
                    if cur_rh < NON_CHAR {
                        ctx.hyphen_passed = j;
                        hchar_local = NON_CHAR;
                        cur_rh = NON_CHAR;
                        continue 'outer;
                    }
                    if hchar_local < NON_CHAR && ctx.hyf.get(j).map(|v| v % 2 == 1).unwrap_or(false)
                    {
                        ctx.hyphen_passed = j;
                        hchar_local = NON_CHAR;
                    }
                    if q_inst.op_byte < KERN_FLAG {
                        // Carry out a ligature replacement.
                        if cur_l == NON_CHAR {
                            lft_hit = true;
                        }
                        if j == n && lig_stack.is_empty() {
                            rt_hit = true;
                        }
                        let mut done = false;
                        match q_inst.op_byte {
                            1 | 5 => {
                                cur_l = q_inst.remainder as u16;
                                ligature_present = true;
                            }
                            2 | 6 => {
                                cur_r = q_inst.remainder as u16;
                                if let Some(top) = lig_stack.last_mut() {
                                    match top {
                                        LigItem::Char { .. } => {}
                                        LigItem::Pseudo { character, .. } => *character = cur_r,
                                    }
                                } else {
                                    let node = if j < n && j + 1 < ctx.hu.len() {
                                        Some(self.nodes_char(ctx.hf, ctx.hu[j + 1] as u8))
                                    } else {
                                        None
                                    };
                                    lig_stack.push(LigItem::Pseudo {
                                        character: cur_r,
                                        char_node: node,
                                    });
                                    if j == n {
                                        bchar_local = NON_CHAR;
                                    }
                                }
                            }
                            3 => {
                                cur_r = q_inst.remainder as u16;
                                lig_stack.push(LigItem::Pseudo {
                                    character: cur_r,
                                    char_node: None,
                                });
                            }
                            7 | 11 => {
                                self.wrap_lig(
                                    ctx,
                                    cur_l,
                                    cur_q,
                                    &mut t,
                                    ligature_present,
                                    lft_hit,
                                    rt_hit,
                                    false,
                                    &lig_stack,
                                );
                                lft_hit = false;
                                rt_hit = false;
                                cur_q = t;
                                cur_l = q_inst.remainder as u16;
                                ligature_present = true;
                            }
                            _ => {
                                cur_l = q_inst.remainder as u16;
                                ligature_present = true;
                                if let Some(item) = lig_stack.pop() {
                                    if let LigItem::Pseudo {
                                        char_node: Some(node),
                                        ..
                                    } = item
                                    {
                                        self.vm.nodes.set_link(t, Some(node));
                                        t = node;
                                        j += 1;
                                    }
                                    if lig_stack.is_empty() {
                                        let (r1, rh1) = hyph_set_cur_r(
                                            j,
                                            n,
                                            bchar_local,
                                            hchar_local,
                                            &ctx.hu,
                                            &ctx.hyf,
                                        );
                                        cur_r = r1;
                                        cur_rh = rh1;
                                    } else {
                                        cur_r = lig_stack.last().unwrap().character();
                                    }
                                } else if j == n {
                                    done = true;
                                } else {
                                    self.append_char_to(&mut t, ctx.hf, cur_r as u8);
                                    j += 1;
                                    let (r1, rh1) = hyph_set_cur_r(
                                        j,
                                        n,
                                        bchar_local,
                                        hchar_local,
                                        &ctx.hu,
                                        &ctx.hyf,
                                    );
                                    cur_r = r1;
                                    cur_rh = rh1;
                                }
                            }
                        }
                        if done {
                            break;
                        }
                        if q_inst.op_byte > 4 && q_inst.op_byte != 7 && q_inst.op_byte != 11 {
                            break;
                        }
                        continue 'outer;
                    }
                    // This is a kern instruction: leave the inner scan.
                    w = self
                        .vm
                        .font(ctx.hf)
                        .kern
                        .get(
                            256 * (q_inst.op_byte as usize - KERN_FLAG as usize)
                                + q_inst.remainder as usize,
                        )
                        .copied()
                        .unwrap_or(0);
                    break;
                }
                if q_inst.skip_byte >= STOP_FLAG {
                    if cur_rh == NON_CHAR {
                        break;
                    } else {
                        cur_rh = NON_CHAR;
                        continue 'outer;
                    }
                }
                _k += q_inst.skip_byte as usize + 1;
                let Some(q) = self.vm.font(ctx.hf).lig_kern.get(_k).copied() else {
                    break;
                };
                q_inst = q;
            }

            // Append translation: ligature, kern, then the pending stack.
            self.wrap_lig(
                ctx,
                cur_l,
                cur_q,
                &mut t,
                ligature_present,
                lft_hit,
                rt_hit,
                rt_hit,
                &lig_stack,
            );
            lft_hit = false;
            rt_hit = false;
            if w != 0 {
                let k = self.vm.nodes.alloc(Node::Kern {
                    width: w,
                    subtype: crate::nodes::NORMAL,
                });
                self.vm.nodes.set_link(t, Some(k));
                t = k;
                w = 0;
            }
            if let Some(item) = lig_stack.pop() {
                cur_q = t;
                cur_l = item.character();
                ligature_present = true;
                if let LigItem::Pseudo {
                    char_node: Some(node),
                    ..
                } = item
                {
                    self.vm.nodes.set_link(t, Some(node));
                    t = node;
                    j += 1;
                }
                if lig_stack.is_empty() {
                    let (r1, rh1) =
                        hyph_set_cur_r(j, n, bchar_local, hchar_local, &ctx.hu, &ctx.hyf);
                    cur_r = r1;
                    cur_rh = rh1;
                } else {
                    cur_r = lig_stack.last().unwrap().character();
                }
                continue 'outer;
            }
            break;
        }
        let _ = cur_q;
        j
    }

    fn nodes_char(&mut self, font: FontId, character: u8) -> NodeId {
        self.vm.nodes.alloc(Node::Char { font, character })
    }

    fn append_char_to(&mut self, t: &mut NodeId, font: FontId, character: u8) {
        let node = self.vm.nodes.alloc(Node::Char { font, character });
        self.vm.nodes.set_link(*t, Some(node));
        *t = node;
    }

    #[allow(clippy::too_many_arguments)]
    fn wrap_lig(
        &mut self,
        ctx: &HyphCtx,
        cur_l: u16,
        cur_q: NodeId,
        t: &mut NodeId,
        ligature_present: bool,
        lft_hit: bool,
        rt_hit: bool,
        mark_rt: bool,
        lig_stack: &[LigItem],
    ) {
        if !ligature_present {
            return;
        }
        let list = self.vm.nodes.link(cur_q);
        let mut subtype = 0u8;
        if lft_hit {
            subtype = 2;
        }
        if mark_rt && lig_stack.is_empty() && rt_hit {
            subtype += 1;
        }
        let p = self.vm.nodes.alloc(Node::Ligature {
            font: ctx.hf,
            character: cur_l as u8,
            list,
            subtype,
        });
        self.vm.nodes.set_link(cur_q, Some(p));
        *t = p;
    }
}

struct HyphCtx {
    hf: FontId,
    hu: [u16; 66],
    hyf: [u8; 66],
    hold_head: NodeId,
    init_list: Option<NodeId>,
    init_lig: bool,
    init_lft: bool,
    hyphen_passed: usize,
}

fn append_hyph_list(
    nodes: &mut crate::nodes::NodeArena,
    head: &mut Option<NodeId>,
    tail: &mut Option<NodeId>,
    list: Option<NodeId>,
) {
    let Some(first) = list else {
        return;
    };
    if let Some(t) = *tail {
        nodes.set_link(t, Some(first));
    } else {
        *head = Some(first);
    }
    let mut last = first;
    while let Some(n) = nodes.link(last) {
        last = n;
    }
    *tail = Some(last);
}

fn hyph_set_cur_r(
    j: usize,
    n: usize,
    bchar: u16,
    hchar: u16,
    hu: &[u16],
    hyf: &[u8],
) -> (u16, u16) {
    let cur_r = if j < n { hu[j + 1] } else { bchar };
    let cur_rh = if hyf.get(j).map(|v| v % 2 == 1).unwrap_or(false) {
        hchar
    } else {
        NON_CHAR
    };
    (cur_r, cur_rh)
}

// -------------------------------------------------------------------
// Registration and command helpers.
// -------------------------------------------------------------------

impl Vm {
    /// §1030: `hmode+char_num`.
    pub fn main_loop_char_num(&mut self) {
        self.scan_char_num();
        self.cur_chr = self.cur_val.int();
        self.main_loop();
    }

    /// `tex.web` §1032: `hmode+spacer`.
    pub fn handle_spacer(&mut self) {
        if self.cur_list.space_factor == 1000 {
            self.append_normal_space();
        } else {
            self.app_space();
        }
    }
}

pub fn register(r: &mut Registry) {
    r.primitive("indent", START_PAR, 1);
    r.primitive("noindent", START_PAR, 0);
    r.primitive("accent", ACCENT, 0);
    r.primitive("discretionary", DISCRETIONARY, 0);
    r.primitive("-", DISCRETIONARY, 1);
    r.primitive("/", ITAL_CORR, 0);
    r.primitive("char", CHAR_NUM, 0);
    r.primitive("noboundary", NO_BOUNDARY, 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::BATCH_MODE;
    use crate::nodes::Whatsit;

    #[test]
    fn margin_kern_variation_observes_ligature_interior_pointer() {
        use crate::fonts::{CharInfo, CharInfoStore, FontInfo, ParsedFont};

        // One TFM-like font with quad 1000sp and a bound lp16/ef16 table.
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let mut info = FontInfo::null();
        info.name = "margin-probe".to_string();
        info.id_text = "margin-probe".to_string();
        info.widths = vec![0, 100];
        info.heights = vec![0, 10];
        info.depths = vec![0, 20];
        info.italics = vec![0];
        info.char_info = CharInfoStore::from(vec![CharInfo::default(); 256]);
        info.char_info.set(16, CharInfo {
            width_index: 1,
            height_index: 1,
            depth_index: 1,
            italic_index: 0,
            tag: 0,
            remainder: 0,
        });
        info.bc = 16;
        info.ec = 16;
        let base = vm.install_parsed_font(ParsedFont {
            info,
            params: vec![0; 7],
        });
        // `font_param(id, 6)` is quad (0-based table slot 5).
        vm.set_font_param(base.0 as usize, 5, 1000);
        vm.font_codes.set_lp(base, 16, 133);
        vm.font_codes.set_ef(base, 16, 1000);
        vm.font_expand.entry(base).auto_expand = true;
        vm.set_expand_params(base, true, 20, 20, 20, 0);

        // `char_pw` records the interior lig_char word for a ligature edge.
        // `left_pw` on that pointer is zero in the source, so the base
        // protrusion becomes shrink capacity (and negative stretch).
        let ligature = EdgeChar::LigatureInterior {
            font: base,
            character: 16,
        };
        assert_eq!(
            ligature.margin_kern_variations(&mut vm),
            ((-133, 133), true)
        );

        // A genuine char node gives left_pw(#) = left_pw(cp), hence no
        // variation at all.
        let character = EdgeChar::Char {
            font: base,
            character: 16,
        };
        assert_eq!(character.margin_kern_variations(&mut vm), ((0, 0), true));
    }

    #[test]
    fn cached_glyph_results_follow_tfm_rebinding() {
        use crate::font_expand::FontSubstitution;
        use crate::fonts::{FontInfo, ParsedFont};
        use crate::nodes::MarginSide::Left;

        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let mut install = |name: &str| {
            let mut info = FontInfo::null();
            info.name = name.into();
            vm.install_parsed_font(ParsedFont {
                info,
                params: vec![0, 0, 0, 0, 0, 1000, 0],
            })
        };
        let base = install("rebind");
        let variant = install("rebind+20");
        vm.font_codes.set_lp(base, b'a', 100);
        vm.font_codes.set_lp(variant, b'a', 200);
        vm.set_expand_params(variant, true, 20, 0, 1, 0);

        let node = vm.nodes.alloc(Node::Char {
            font: variant,
            character: b'a',
        });
        let mut edge = EdgeProtrusion::default();
        let mut substitution = FontSubstitution::new(1000, vm.font_expand.cache_generation());
        assert_eq!(edge.width(&vm, Some(node), Left), 200);
        assert_ne!(substitution.resolve(&mut vm, variant, b'a'), variant);

        assert_eq!(vm.load_expand_font(base, 20), variant);
        assert_eq!(edge.width(&vm, Some(node), Left), 100);
        assert_eq!(substitution.resolve(&mut vm, variant, b'a'), variant);
    }

    #[test]
    fn copied_language_whatsits_do_not_change_cached_clang() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.eqtb.set_int_par(LANGUAGE_CODE, 1);
        vm.new_graf(false);
        assert_eq!(vm.cur_list.clang, 1);

        // `\unhbox`/`\copy` splice a box list into the paragraph without
        // updating pdftex.web's `clang` (`aux.hh.rh`).
        let w = vm.nodes.alloc(Node::Whatsit(Whatsit::Language {
            number: 2,
            left_hyphen_min: 1,
            right_hyphen_min: 1,
        }));
        vm.tail_append(w);
        vm.eqtb.set_int_par(LANGUAGE_CODE, 2);
        vm.fix_language_if_needed();

        let mut language_whatsits = 0;
        let mut p = vm.cur_list.head;
        while let Some(id) = p {
            if let Some(Node::Whatsit(Whatsit::Language { number, .. })) = vm.nodes.get(id) {
                assert_eq!(*number, 2);
                language_whatsits += 1;
            }
            p = vm.nodes.link(id);
        }
        // The copied whatsit is not `clang`: fix_language sees 1 <> 2 and
        // appends its own language-2 whatsit, matching the source.
        assert_eq!(language_whatsits, 2);
        assert_eq!(vm.cur_list.clang, 2);
    }

    #[test]
    fn glue_break_after_normal_kern_is_legal() {
        // pdftex.web:25606-25607: after `precedes_break` fails, a kern_node
        // whose subtype is not explicit still makes the following glue a
        // legal breakpoint.  T1 double-quote ligatures leave such a kerning
        // node before the interword space.
        let char_node = Node::Char {
            font: FontId(0),
            character: b'a',
        };
        let normal_kern = Node::Kern {
            width: 1,
            subtype: crate::nodes::NORMAL,
        };
        let explicit_kern = Node::Kern {
            width: 1,
            subtype: crate::nodes::EXPLICIT,
        };
        let ligature = Node::Ligature {
            font: FontId(0),
            character: b'a',
            list: None,
            subtype: 0,
        };
        let glue = Node::Glue {
            spec: crate::GlueSpec::default(),
            subtype: 0,
            leader: None,
        };
        let penalty = Node::Penalty { penalty: 0 };

        assert!(LineBreaker::glue_break_legal(Some(&char_node)));
        assert!(LineBreaker::glue_break_legal(Some(&normal_kern)));
        assert!(LineBreaker::glue_break_legal(Some(&ligature)));
        assert!(!LineBreaker::glue_break_legal(Some(&explicit_kern)));
        assert!(!LineBreaker::glue_break_legal(Some(&glue)));
        assert!(!LineBreaker::glue_break_legal(Some(&penalty)));
        assert!(!LineBreaker::glue_break_legal(None));
    }

    #[test]
    fn failed_margin_substitution_is_not_cached_at_either_level() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let mut cache = MarginKernVarCache::new(vm.font_expand.cache_generation());
        let mut edge = EdgeProtrusion {
            character: Some(EdgeChar::Char {
                font: FontId::NULL,
                character: b'a',
            }),
            ..Default::default()
        };
        edge.variations(&mut vm, &mut cache);
        assert!(!vm.done);
        assert!(edge.variations.is_none());
        assert!(cache.entries.iter().all(Option::is_none));
    }

    #[test]
    fn margin_kern_var_cache_does_not_suppress_uninitialized_elink_error() {
        use crate::fonts::{FontInfo, ParsedFont};

        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let base = vm.install_parsed_font(ParsedFont {
            info: FontInfo::null(),
            params: vec![0; 7],
        });
        let stretch = vm.install_parsed_font(ParsedFont {
            info: FontInfo::null(),
            params: vec![0; 7],
        });
        // Set stretch limit without linking `elink` to trigger the diagnostic path.
        vm.font_expand.entry(stretch).expand_ratio = 20;
        let entry = vm.font_expand.entry(base);
        entry.step = 10;
        entry.stretch = Some(stretch);
        vm.font_codes.set_lp(base, b'a', 100);

        let edge = EdgeChar::Char {
            font: base,
            character: b'a',
        };
        let mut cache = MarginKernVarCache::new(vm.font_expand.cache_generation());
        let first_errors = {
            let before = vm.error_count;
            let generation = vm.font_expand.cache_generation();
            let _ = cache.resolve(&mut vm, edge, generation);
            vm.error_count - before
        };
        let second_errors = {
            let before = vm.error_count;
            let generation = vm.font_expand.cache_generation();
            let _ = cache.resolve(&mut vm, edge, generation);
            vm.error_count - before
        };
        assert_eq!(first_errors, 1);
        assert_eq!(second_errors, 1);
    }
}
