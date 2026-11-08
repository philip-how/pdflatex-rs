//! Node lists, the semantic nest and box display (`tex.web` §133-219,
//! §649-679).
//!
//! Nodes live in an arena of `u32` handles.  Every node carries TeX's
//! singly linked `link`; children are `Option<NodeId>` so a void list is
//! `None`.  The arena reuses freed slots (a free list) exactly like TeX's
//! `get_avail`/`free_node` storage.

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::Vm;

// §134: rule dimensions marked "running".
pub const NULL_FLAG: i32 = -0x4000_0000;
// §211: `ignore_depth` for a fresh vertical list.
pub const IGNORE_DEPTH: i32 = -65_536_000;
// §640: make_box modifiers.
pub const BOX_CODE: i32 = 0;
pub const COPY_CODE: i32 = 1;
pub const LAST_BOX_CODE: i32 = 2;
pub const VSPLIT_CODE: i32 = 3;
pub const VTOP_CODE: i32 = 4;

// §208/§284: normal and special glue subtypes.
pub const NORMAL: u8 = 0;
pub const MU_GLUE: u8 = 99;
pub const COND_MATH_GLUE: u8 = 98;
pub const A_LEADERS: u8 = 100;
pub const C_LEADERS: u8 = 101;
pub const X_LEADERS: u8 = 102;
// §284: kern subtypes.
pub const EXPLICIT: u8 = 1;
pub const ACC_KERN: u8 = 2;
// §284: glue sign.
pub const STRETCHING: u8 = 1;
pub const SHRINKING: u8 = 2;

/// A box's common fields (`tex.web` §133-134, §140).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BoxNode {
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub shift: i32,
    pub list: Option<NodeId>,
    pub glue_set: f64,
    pub glue_sign: u8,
    pub glue_order: u8,
    pub subtype: u16,
}

impl BoxNode {
    pub fn empty(width: i32) -> BoxNode {
        BoxNode {
            width,
            height: 0,
            depth: 0,
            shift: 0,
            list: None,
            glue_set: 0.0,
            glue_sign: NORMAL,
            glue_order: NORMAL as u8,
            subtype: 0,
        }
    }
}

/// An unset box (`tex.web` §141): alignment entries before shifting.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UnsetNode {
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub list: Option<NodeId>,
    pub glue_stretch: i32,
    pub glue_shrink: i32,
    pub glue_order: u8,
    pub glue_sign: u8,
    pub span_count: u16,
}

/// A whatsit (`tex.web` §135).  The pdfTeX variants leave room for the
/// backend's literals, destinations and friends without changing the node
/// layout assumptions of the core.
#[derive(Clone, Debug, PartialEq)]
pub enum Whatsit {
    Open {
        stream: i32,
        name: String,
    },
    Write {
        stream: i32,
        expansion: bool,
        tokens: TokenList,
    },
    Close {
        stream: i32,
    },
    Special {
        tokens: TokenList,
    },
    Language {
        number: i32,
    },
    Pdf(PdfWhatsit),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PdfWhatsit {
    Literal { immediate: bool, tokens: TokenList },
    Destination { name: String },
    Other { name: String, payload: String },
}

/// Format representation of [`PdfWhatsit`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum FormatPdfWhatsit {
    Literal { immediate: bool, tokens: TokenRef },
    Destination { name: String },
    Other { name: String, payload: String },
}

impl PdfWhatsit {
    fn capture_format(self, capture: &mut TokenCapture) -> FormatPdfWhatsit {
        match self {
            PdfWhatsit::Literal { immediate, tokens } => FormatPdfWhatsit::Literal {
                immediate,
                tokens: capture.intern(&tokens),
            },
            PdfWhatsit::Destination { name } => FormatPdfWhatsit::Destination { name },
            PdfWhatsit::Other { name, payload } => FormatPdfWhatsit::Other { name, payload },
        }
    }

    fn restore_format(value: FormatPdfWhatsit, resolver: &TokenResolver) -> Result<Self, String> {
        Ok(match value {
            FormatPdfWhatsit::Literal { immediate, tokens } => PdfWhatsit::Literal {
                immediate,
                tokens: resolver.resolve(tokens)?,
            },
            FormatPdfWhatsit::Destination { name } => PdfWhatsit::Destination { name },
            FormatPdfWhatsit::Other { name, payload } => PdfWhatsit::Other { name, payload },
        })
    }
}

/// Format representation of [`Whatsit`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum FormatWhatsit {
    Open {
        stream: i32,
        name: String,
    },
    Write {
        stream: i32,
        expansion: bool,
        tokens: TokenRef,
    },
    Close {
        stream: i32,
    },
    Special {
        tokens: TokenRef,
    },
    Language {
        number: i32,
    },
    Pdf(FormatPdfWhatsit),
}

impl Whatsit {
    fn capture_format(self, capture: &mut TokenCapture) -> FormatWhatsit {
        match self {
            Whatsit::Open { stream, name } => FormatWhatsit::Open { stream, name },
            Whatsit::Write {
                stream,
                expansion,
                tokens,
            } => FormatWhatsit::Write {
                stream,
                expansion,
                tokens: capture.intern(&tokens),
            },
            Whatsit::Close { stream } => FormatWhatsit::Close { stream },
            Whatsit::Special { tokens } => FormatWhatsit::Special {
                tokens: capture.intern(&tokens),
            },
            Whatsit::Language { number } => FormatWhatsit::Language { number },
            Whatsit::Pdf(pdf) => FormatWhatsit::Pdf(pdf.capture_format(capture)),
        }
    }

    fn restore_format(value: FormatWhatsit, resolver: &TokenResolver) -> Result<Self, String> {
        Ok(match value {
            FormatWhatsit::Open { stream, name } => Whatsit::Open { stream, name },
            FormatWhatsit::Write {
                stream,
                expansion,
                tokens,
            } => Whatsit::Write {
                stream,
                expansion,
                tokens: resolver.resolve(tokens)?,
            },
            FormatWhatsit::Close { stream } => Whatsit::Close { stream },
            FormatWhatsit::Special { tokens } => Whatsit::Special {
                tokens: resolver.resolve(tokens)?,
            },
            FormatWhatsit::Language { number } => Whatsit::Language { number },
            FormatWhatsit::Pdf(pdf) => Whatsit::Pdf(PdfWhatsit::restore_format(pdf, resolver)?),
        })
    }
}

/// Every node type of `tex.web` §133-160 that the core needs (noads and
/// style nodes belong to the math track).
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Char {
        font: FontId,
        character: u8,
    },
    HList(BoxNode),
    VList(BoxNode),
    Rule {
        width: i32,
        height: i32,
        depth: i32,
    },
    Ins {
        subtype: u16,
        float_cost: i32,
        height: i32,
        depth: i32,
        split_top: GlueSpec,
        list: Option<NodeId>,
    },
    Mark(TokenList),
    Adjust(Option<NodeId>),
    Ligature {
        font: FontId,
        character: u8,
        list: Option<NodeId>,
        subtype: u8,
    },
    Disc {
        replace_count: u8,
        pre_break: Option<NodeId>,
        post_break: Option<NodeId>,
    },
    Whatsit(Whatsit),
    Math {
        subtype: u8,
        width: i32,
    },
    Glue {
        spec: GlueSpec,
        subtype: u8,
        leader: Option<NodeId>,
    },
    Kern {
        width: i32,
        subtype: u8,
    },
    Penalty {
        penalty: i32,
    },
    Unset(UnsetNode),
}

/// Format representation of [`Node`]: token-list-bearing variants use refs.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum FormatNode {
    Char {
        font: FontId,
        character: u8,
    },
    HList(BoxNode),
    VList(BoxNode),
    Rule {
        width: i32,
        height: i32,
        depth: i32,
    },
    Ins {
        subtype: u16,
        float_cost: i32,
        height: i32,
        depth: i32,
        split_top: GlueSpec,
        list: Option<NodeId>,
    },
    Mark(TokenRef),
    Adjust(Option<NodeId>),
    Ligature {
        font: FontId,
        character: u8,
        list: Option<NodeId>,
        subtype: u8,
    },
    Disc {
        replace_count: u8,
        pre_break: Option<NodeId>,
        post_break: Option<NodeId>,
    },
    Whatsit(FormatWhatsit),
    Math {
        subtype: u8,
        width: i32,
    },
    Glue {
        spec: GlueSpec,
        subtype: u8,
        leader: Option<NodeId>,
    },
    Kern {
        width: i32,
        subtype: u8,
    },
    Penalty {
        penalty: i32,
    },
    Unset(UnsetNode),
}

impl Node {
    pub(crate) fn capture_format(self, capture: &mut TokenCapture) -> FormatNode {
        match self {
            Node::Char { font, character } => FormatNode::Char { font, character },
            Node::HList(b) => FormatNode::HList(b),
            Node::VList(b) => FormatNode::VList(b),
            Node::Rule {
                width,
                height,
                depth,
            } => FormatNode::Rule {
                width,
                height,
                depth,
            },
            Node::Ins {
                subtype,
                float_cost,
                height,
                depth,
                split_top,
                list,
            } => FormatNode::Ins {
                subtype,
                float_cost,
                height,
                depth,
                split_top,
                list,
            },
            Node::Mark(tokens) => FormatNode::Mark(capture.intern(&tokens)),
            Node::Adjust(list) => FormatNode::Adjust(list),
            Node::Ligature {
                font,
                character,
                list,
                subtype,
            } => FormatNode::Ligature {
                font,
                character,
                list,
                subtype,
            },
            Node::Disc {
                replace_count,
                pre_break,
                post_break,
            } => FormatNode::Disc {
                replace_count,
                pre_break,
                post_break,
            },
            Node::Whatsit(w) => FormatNode::Whatsit(w.capture_format(capture)),
            Node::Math { subtype, width } => FormatNode::Math { subtype, width },
            Node::Glue {
                spec,
                subtype,
                leader,
            } => FormatNode::Glue {
                spec,
                subtype,
                leader,
            },
            Node::Kern { width, subtype } => FormatNode::Kern { width, subtype },
            Node::Penalty { penalty } => FormatNode::Penalty { penalty },
            Node::Unset(u) => FormatNode::Unset(u),
        }
    }

    pub(crate) fn restore_format(
        value: FormatNode,
        resolver: &TokenResolver,
    ) -> Result<Node, String> {
        Ok(match value {
            FormatNode::Char { font, character } => Node::Char { font, character },
            FormatNode::HList(b) => Node::HList(b),
            FormatNode::VList(b) => Node::VList(b),
            FormatNode::Rule {
                width,
                height,
                depth,
            } => Node::Rule {
                width,
                height,
                depth,
            },
            FormatNode::Ins {
                subtype,
                float_cost,
                height,
                depth,
                split_top,
                list,
            } => Node::Ins {
                subtype,
                float_cost,
                height,
                depth,
                split_top,
                list,
            },
            FormatNode::Mark(tokens) => Node::Mark(resolver.resolve(tokens)?),
            FormatNode::Adjust(list) => Node::Adjust(list),
            FormatNode::Ligature {
                font,
                character,
                list,
                subtype,
            } => Node::Ligature {
                font,
                character,
                list,
                subtype,
            },
            FormatNode::Disc {
                replace_count,
                pre_break,
                post_break,
            } => Node::Disc {
                replace_count,
                pre_break,
                post_break,
            },
            FormatNode::Whatsit(w) => Node::Whatsit(Whatsit::restore_format(w, resolver)?),
            FormatNode::Math { subtype, width } => Node::Math { subtype, width },
            FormatNode::Glue {
                spec,
                subtype,
                leader,
            } => Node::Glue {
                spec,
                subtype,
                leader,
            },
            FormatNode::Kern { width, subtype } => Node::Kern { width, subtype },
            FormatNode::Penalty { penalty } => Node::Penalty { penalty },
            FormatNode::Unset(u) => Node::Unset(u),
        })
    }
}

impl Node {
    /// `is_char_node` (§134).
    pub fn is_char(&self) -> bool {
        matches!(self, Node::Char { .. })
    }
}

#[derive(Clone, Debug)]
pub struct NodeSlot {
    pub link: Option<NodeId>,
    pub node: Node,
}

/// The node arena.  Slot 0 is permanently void so `NodeId(0)` never names a
/// node; links use `Option<NodeId>` instead.
pub struct NodeArena {
    slots: Vec<Option<NodeSlot>>,
    free: Vec<NodeId>,
}

/// Format representation of [`NodeSlot`].
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct FormatNodeSlot {
    pub link: Option<NodeId>,
    pub node: FormatNode,
}

/// Format representation of [`NodeArena`].
#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct FormatNodeArena {
    slots: Vec<Option<FormatNodeSlot>>,
    free: Vec<NodeId>,
}

impl NodeArena {
    pub(crate) fn capture_format(self, capture: &mut TokenCapture) -> FormatNodeArena {
        let NodeArena { slots, free } = self;
        let slots = slots
            .into_iter()
            .map(|slot| {
                slot.map(|slot| FormatNodeSlot {
                    link: slot.link,
                    node: slot.node.capture_format(capture),
                })
            })
            .collect();
        FormatNodeArena { slots, free }
    }

    pub(crate) fn restore_format(
        value: FormatNodeArena,
        resolver: &TokenResolver,
    ) -> Result<NodeArena, String> {
        let slots = value
            .slots
            .into_iter()
            .map(|slot| {
                slot.map(|slot| {
                    Ok(NodeSlot {
                        link: slot.link,
                        node: Node::restore_format(slot.node, resolver)?,
                    })
                })
                .transpose()
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(NodeArena {
            slots,
            free: value.free,
        })
    }
}

impl Default for NodeArena {
    fn default() -> Self {
        NodeArena::new()
    }
}

impl NodeArena {
    pub fn new() -> NodeArena {
        NodeArena {
            slots: vec![None],
            free: Vec::new(),
        }
    }

    /// `get_node` (§125).
    pub fn alloc(&mut self, node: Node) -> NodeId {
        if let Some(id) = self.free.pop() {
            self.slots[id.0 as usize] = Some(NodeSlot { link: None, node });
            id
        } else {
            let id = NodeId(self.slots.len() as u32);
            self.slots.push(Some(NodeSlot { link: None, node }));
            id
        }
    }

    /// `free_node` (§126).
    pub fn free_node(&mut self, id: NodeId) {
        let i = id.0 as usize;
        if i != 0 && i < self.slots.len() && self.slots[i].is_some() {
            self.slots[i] = None;
            self.free.push(id);
        }
    }

    /// Number of live nodes, for leak checks.
    pub fn live_count(&self) -> usize {
        self.slots.len() - 1 - self.free.len()
    }

    pub fn is_valid(&self, id: NodeId) -> bool {
        let i = id.0 as usize;
        i != 0 && i < self.slots.len() && self.slots[i].is_some()
    }

    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.slots
            .get(id.0 as usize)
            .and_then(|s| s.as_ref())
            .map(|s| &s.node)
    }

    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.slots
            .get_mut(id.0 as usize)
            .and_then(|s| s.as_mut())
            .map(|s| &mut s.node)
    }

    pub fn link(&self, id: NodeId) -> Option<NodeId> {
        self.slots
            .get(id.0 as usize)
            .and_then(|s| s.as_ref())
            .and_then(|s| s.link)
    }

    pub fn set_link(&mut self, id: NodeId, link: Option<NodeId>) {
        if let Some(s) = self.slots.get_mut(id.0 as usize).and_then(|s| s.as_mut()) {
            s.link = link;
        }
    }

    /// `copy_node_list` (§204): a deep copy of a list and all its sublists.
    /// Token lists are shared handles, as in TeX's reference counts.
    pub fn copy_node_list(&mut self, id: Option<NodeId>) -> Option<NodeId> {
        let mut head: Option<NodeId> = None;
        let mut tail: Option<NodeId> = None;
        let mut p = id;
        while let Some(cur) = p {
            let Some(slot) = self
                .slots
                .get(cur.0 as usize)
                .and_then(|s| s.as_ref())
                .cloned()
            else {
                break;
            };
            let mut node = slot.node;
            match &mut node {
                Node::HList(b) | Node::VList(b) => {
                    b.list = self.copy_node_list(b.list);
                }
                Node::Unset(u) => {
                    u.list = self.copy_node_list(u.list);
                }
                Node::Ins { list, .. } => {
                    *list = self.copy_node_list(*list);
                }
                Node::Adjust(list) => {
                    *list = self.copy_node_list(*list);
                }
                Node::Ligature { list, .. } => {
                    *list = self.copy_node_list(*list);
                }
                Node::Disc {
                    pre_break,
                    post_break,
                    ..
                } => {
                    *pre_break = self.copy_node_list(*pre_break);
                    *post_break = self.copy_node_list(*post_break);
                }
                Node::Glue { leader, .. } => {
                    *leader = self.copy_node_list(*leader);
                }
                _ => {}
            }
            let new = self.alloc(node);
            match tail {
                Some(t) => self.set_link(t, Some(new)),
                None => head = Some(new),
            }
            tail = Some(new);
            p = slot.link;
        }
        head
    }

    /// `flush_node_list` (§202): free a list and every sublist.
    pub fn flush_node_list(&mut self, id: Option<NodeId>) {
        let mut p = id;
        while let Some(cur) = p {
            let Some(slot) = self
                .slots
                .get(cur.0 as usize)
                .and_then(|s| s.as_ref())
                .cloned()
            else {
                break;
            };
            match &slot.node {
                Node::HList(b) | Node::VList(b) => self.flush_node_list(b.list),
                Node::Unset(u) => self.flush_node_list(u.list),
                Node::Ins { list, .. } => self.flush_node_list(*list),
                Node::Adjust(list) => self.flush_node_list(*list),
                Node::Ligature { list, .. } => self.flush_node_list(*list),
                Node::Disc {
                    pre_break,
                    post_break,
                    ..
                } => {
                    self.flush_node_list(*pre_break);
                    self.flush_node_list(*post_break);
                }
                Node::Glue { leader, .. } => self.flush_node_list(*leader),
                _ => {}
            }
            p = slot.link;
            self.free_node(cur);
        }
    }
}

/// §211-219: one semantic-nest level.  `head`/`tail` replace TeX's sentinel
/// node with an optional list; both are `None` for an empty list.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SemanticNest {
    pub mode: i32,
    pub head: Option<NodeId>,
    pub tail: Option<NodeId>,
    pub prev_depth: i32,
    pub space_factor: i32,
    pub prev_graf: i32,
    pub mode_line: i32,
}

impl SemanticNest {
    pub fn new() -> SemanticNest {
        SemanticNest {
            mode: VMODE,
            head: None,
            tail: None,
            prev_depth: IGNORE_DEPTH,
            space_factor: 1000,
            prev_graf: 0,
            mode_line: 0,
        }
    }
}

impl Default for SemanticNest {
    fn default() -> Self {
        SemanticNest::new()
    }
}

impl Vm {
    // ---------------------------------------------------------------
    // The semantic nest (§211-219).
    // ---------------------------------------------------------------

    /// §217: `push_nest`.
    pub fn push_nest(&mut self) {
        let old = std::mem::replace(&mut self.cur_list, SemanticNest::new());
        self.nest.push(old);
        self.cur_list.mode = if self.mode == MMODE { MMODE } else { VMODE };
        self.cur_list.prev_depth = IGNORE_DEPTH;
        self.cur_list.space_factor = 1000;
        self.cur_list.prev_graf = 0;
        self.cur_list.mode_line = self.current_line();
        self.mode = self.cur_list.mode;
    }

    /// §217: `pop_nest`.
    pub fn pop_nest(&mut self) {
        let previous = self.nest.pop().unwrap_or_else(SemanticNest::new);
        let old = std::mem::replace(&mut self.cur_list, previous);
        self.nodes.flush_node_list(old.head);
        self.mode = self.cur_list.mode;
    }

    /// §218: `tail_append`.
    pub fn tail_append(&mut self, id: NodeId) {
        self.nodes.set_link(id, None);
        match self.cur_list.tail {
            Some(tail) => self.nodes.set_link(tail, Some(id)),
            None => self.cur_list.head = Some(id),
        }
        self.cur_list.tail = Some(id);
    }

    /// The current list, detached (used when packaging a box).
    pub fn take_current_list(&mut self) -> Option<NodeId> {
        let list = self.cur_list.head.take();
        self.cur_list.tail = None;
        list
    }

    // ---------------------------------------------------------------
    // Box specifications and construction (§645-679).
    // ---------------------------------------------------------------

    /// §645: `scan_spec`.
    pub fn scan_spec(&mut self, group: u8, three_codes: bool) {
        let _ = three_codes;
        let mut spec_code = 1u8; // additional
        let mut spec_val = 0i32;
        if self.scan_keyword("to") {
            spec_code = 0;
            self.scan_normal_dimen();
            spec_val = self.cur_val.int();
        } else if self.scan_keyword("spread") {
            self.scan_normal_dimen();
            spec_val = self.cur_val.int();
        }
        self.box_specs.push((spec_code, spec_val));
        self.new_save_level(group);
        self.scan_left_brace();
    }

    /// §649: `begin_box`.
    pub fn begin_box(&mut self, context: BoxContext) {
        let chr = self.cur_chr;
        if chr == BOX_CODE || chr == COPY_CODE || chr == LAST_BOX_CODE {
            let n = if chr == BOX_CODE || chr == COPY_CODE {
                // etex.ch §47.1079: extended register numbers.
                self.scan_register_num();
                self.cur_val.int() as u16
            } else {
                0
            };
            let boxed = match chr {
                BOX_CODE => self.eqtb.void_box_reg(n),
                COPY_CODE => {
                    let b = self.eqtb.box_regs.get(n);
                    self.nodes.copy_node_list(b)
                }
                _ => {
                    self.unimplemented("\\lastbox");
                    None
                }
            };
            self.box_end(boxed, context);
            return;
        }
        // §649: enter an hbox/vbox/vtop.
        self.box_contexts.push(context);
        let mut k = chr - VTOP_CODE;
        if k == HMODE {
            self.scan_spec(HBOX_GROUP, true);
        } else if k == VMODE {
            self.scan_spec(VBOX_GROUP, true);
        } else {
            self.scan_spec(VTOP_GROUP, true);
            k = VMODE;
        }
        self.push_nest();
        self.mode = -k;
        self.cur_list.mode = self.mode;
        if k == VMODE {
            self.cur_list.prev_depth = IGNORE_DEPTH;
        } else {
            self.cur_list.space_factor = 1000;
        }
    }

    /// §644: `scan_box`.
    pub fn scan_box(&mut self, context: BoxContext) {
        loop {
            self.get_x_token();
            if self.cur_cmd != SPACER && self.cur_cmd != RELAX {
                break;
            }
        }
        if self.cur_cmd == MAKE_BOX {
            self.begin_box(context);
        } else if matches!(context, BoxContext::Append)
            && (self.cur_cmd == HRULE || self.cur_cmd == VRULE)
        {
            let rule = self.scan_rule_spec();
            self.box_end(Some(rule), context);
        } else {
            self.print_err("A <box> was supposed to be here");
            self.help(&[
                "I was expecting to see \\hbox or \\vbox or \\copy or \\box or",
                "something like that. So you might find something missing in",
                "your output. But keep trying; you can fix this later.",
            ]);
            self.back_error();
        }
    }

    /// §1058: `package`.  Called at the closing brace of a box group.
    pub fn package(&mut self, vtop: bool) {
        self.unsave();
        let (spec_code, spec_val) = self.box_specs.pop().unwrap_or((1, 0));
        let hbox = self.cur_list.mode == -HMODE;
        let list = self.take_current_list();
        self.pop_nest();
        let node = if hbox {
            self.hpack(list, spec_val, spec_code)
        } else {
            let max_depth = self.eqtb.dimen_par(BOX_MAX_DEPTH_CODE);
            let b = self.vpack(list, spec_val, spec_code, max_depth);
            if vtop {
                self.vtop_adjust(b);
            }
            b
        };
        let ctx = self
            .box_contexts
            .pop()
            .unwrap_or(crate::nodes::BoxContext::Append);
        self.box_end(Some(node), ctx);
    }

    fn vtop_adjust(&mut self, id: NodeId) {
        let first = match self.nodes.get(id) {
            Some(Node::VList(b)) => b.list.and_then(|l| self.nodes.get(l).cloned()),
            _ => None,
        };
        let h = match first {
            Some(Node::HList(b)) | Some(Node::VList(b)) => b.height,
            Some(Node::Rule { height, .. }) => height,
            _ => 0,
        };
        if let Some(Node::VList(b)) = self.nodes.get_mut(id) {
            b.depth = b.depth - h + b.height;
            b.height = h;
        }
    }

    fn box_end(&mut self, node: Option<NodeId>, context: BoxContext) {
        match context {
            BoxContext::Register { index, global } => {
                self.assign_box_reg(index, node, global);
            }
            BoxContext::Append => {
                if let Some(n) = node {
                    self.tail_append(n);
                }
            }
        }
    }

    // ---------------------------------------------------------------
    // hpack / vpack (§649-679).
    // ---------------------------------------------------------------

    /// Fill `total_stretch`/`total_shrink` for one glue spec.
    fn count_glue(spec: &GlueSpec, stretch: &mut [i32; 4], shrink: &mut [i32; 4]) {
        stretch[(spec.stretch_order as usize).min(3)] += spec.stretch;
        shrink[(spec.shrink_order as usize).min(3)] += spec.shrink;
    }

    fn stretch_order(total: &[i32; 4]) -> u8 {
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

    /// §649: `hpack`.
    pub fn hpack(&mut self, list: Option<NodeId>, w: i32, m: u8) -> NodeId {
        let mut total_stretch = [0i32; 4];
        let mut total_shrink = [0i32; 4];
        let (mut h, mut d, mut x) = (0i32, 0i32, 0i32);
        let mut p = list;
        while let Some(id) = p {
            let next = self.nodes.link(id);
            match self.nodes.get(id) {
                Some(Node::Char { font, character }) => {
                    let (font, character) = (*font, *character);
                    let info = self.font(font).char_info(character);
                    let _ = info;
                    x += self.font(font).char_width(character);
                    h = h.max(self.font(font).char_height(character));
                    d = d.max(self.font(font).char_depth(character));
                }
                Some(Node::HList(b)) | Some(Node::VList(b)) => {
                    x += b.width;
                    h = h.max(b.height - b.shift);
                    d = d.max(b.depth + b.shift);
                }
                Some(Node::Unset(u)) => {
                    x += u.width;
                    h = h.max(u.height);
                    d = d.max(u.depth);
                }
                Some(Node::Rule {
                    width,
                    height,
                    depth,
                }) => {
                    x += *width;
                    h = h.max(*height);
                    d = d.max(*depth);
                }
                Some(Node::Glue {
                    spec,
                    subtype,
                    leader,
                }) => {
                    x += spec.width;
                    Self::count_glue(spec, &mut total_stretch, &mut total_shrink);
                    if *subtype >= A_LEADERS {
                        if let Some(l) = leader {
                            if let Some(lb) = self.node_box_dims(*l) {
                                h = h.max(lb.0);
                                d = d.max(lb.1);
                            }
                        }
                    }
                }
                Some(Node::Kern { width, .. }) => x += *width,
                Some(Node::Math { width, .. }) => x += *width,
                Some(Node::Ligature {
                    font, character, ..
                }) => {
                    let (font, character) = (*font, *character);
                    x += self.font(font).char_width(character);
                    h = h.max(self.font(font).char_height(character));
                    d = d.max(self.font(font).char_depth(character));
                }
                _ => {}
            }
            p = next;
        }
        let mut b = BoxNode::empty(0);
        b.width = if m == 1 { x + w } else { w };
        b.height = h;
        b.depth = d;
        let excess = b.width - x;
        if excess > 0 {
            let o = Self::stretch_order(&total_stretch);
            b.glue_order = o;
            if total_stretch[o as usize] != 0 {
                b.glue_sign = STRETCHING;
                b.glue_set = excess as f64 / total_stretch[o as usize] as f64;
            } else {
                b.glue_sign = NORMAL;
                b.glue_set = 0.0;
            };
        } else if excess < 0 {
            let o = Self::stretch_order(&total_shrink);
            b.glue_order = o;
            let shrink = total_shrink[o as usize];
            if shrink != 0 {
                b.glue_sign = SHRINKING;
                b.glue_set = (-excess) as f64 / shrink as f64;
            } else {
                b.glue_sign = NORMAL;
                b.glue_set = 0.0;
            };
            if shrink < -excess && o == 0 {
                b.glue_set = 1.0;
            }
        }
        b.list = list;
        self.nodes.alloc(Node::HList(b))
    }

    fn node_box_dims(&self, id: NodeId) -> Option<(i32, i32)> {
        match self.nodes.get(id)? {
            Node::HList(b) | Node::VList(b) => Some((b.height, b.depth)),
            Node::Rule { height, depth, .. } => Some((*height, *depth)),
            _ => None,
        }
    }

    /// §668: `vpackage`.
    pub fn vpack(&mut self, list: Option<NodeId>, h: i32, m: u8, max_depth: i32) -> NodeId {
        let mut total_stretch = [0i32; 4];
        let mut total_shrink = [0i32; 4];
        let (mut w, mut d, mut x) = (0i32, 0i32, 0i32);
        let mut p = list;
        while let Some(id) = p {
            let next = self.nodes.link(id);
            match self.nodes.get(id) {
                Some(Node::HList(b)) | Some(Node::VList(b)) => {
                    x += d + b.height;
                    d = b.depth;
                    w = w.max(b.width + b.shift);
                }
                Some(Node::Unset(u)) => {
                    x += d + u.height;
                    d = u.depth;
                    w = w.max(u.width);
                }
                Some(Node::Rule {
                    width,
                    height,
                    depth,
                }) => {
                    x += d + *height;
                    d = *depth;
                    w = w.max(*width);
                }
                Some(Node::Glue {
                    spec,
                    subtype,
                    leader,
                }) => {
                    x += d + spec.width;
                    d = 0;
                    Self::count_glue(spec, &mut total_stretch, &mut total_shrink);
                    if *subtype >= A_LEADERS {
                        if let Some(l) = leader {
                            if let Some((_, _, lw)) = self.node_box_dims3(*l) {
                                w = w.max(lw);
                            }
                        }
                    }
                }
                Some(Node::Kern { width, .. }) => {
                    x += d + *width;
                    d = 0;
                }
                _ => {}
            }
            p = next;
        }
        let mut b = BoxNode::empty(0);
        b.width = w;
        let used_d = if d > max_depth {
            x += d - max_depth;
            max_depth
        } else {
            d
        };
        b.depth = used_d;
        b.height = if m == 1 { x + h } else { h };
        let excess = b.height - x;
        if excess > 0 {
            let o = Self::stretch_order(&total_stretch);
            b.glue_order = o;
            if total_stretch[o as usize] != 0 {
                b.glue_sign = STRETCHING;
                b.glue_set = excess as f64 / total_stretch[o as usize] as f64;
            } else {
                b.glue_sign = NORMAL;
                b.glue_set = 0.0;
            };
        } else if excess < 0 {
            let o = Self::stretch_order(&total_shrink);
            b.glue_order = o;
            let shrink = total_shrink[o as usize];
            if shrink != 0 {
                b.glue_sign = SHRINKING;
                b.glue_set = (-excess) as f64 / shrink as f64;
            } else {
                b.glue_sign = NORMAL;
                b.glue_set = 0.0;
            };
            if shrink < -excess && o == 0 {
                b.glue_set = 1.0;
            }
        }
        b.list = list;
        self.nodes.alloc(Node::VList(b))
    }

    fn node_box_dims3(&self, id: NodeId) -> Option<(i32, i32, i32)> {
        match self.nodes.get(id)? {
            Node::HList(b) | Node::VList(b) => Some((b.height, b.depth, b.width)),
            Node::Rule {
                width,
                height,
                depth,
            } => Some((*height, *depth, *width)),
            _ => None,
        }
    }

    /// §1032: `append_normal_space`.  A zero `\spaceskip` uses the current
    /// font's space, stretch and shrink parameters.
    pub fn interword_space(&self) -> GlueSpec {
        let skip = self.eqtb.glue_par(SPACE_SKIP_CODE);
        if skip != GlueSpec::default() {
            return skip;
        }
        let f = self.eqtb.cur_font();
        let p = |n: usize| self.font(f).params.get(n - 1).copied().unwrap_or(0);
        GlueSpec {
            width: p(2),
            stretch: p(3),
            shrink: p(4),
            stretch_order: 0,
            shrink_order: 0,
        }
    }

    /// §645: `scan_rule_spec`.
    pub fn scan_rule_spec(&mut self) -> NodeId {
        let mut width = NULL_FLAG;
        let mut height = NULL_FLAG;
        let mut depth = NULL_FLAG;
        if self.cur_cmd == VRULE {
            width = 26214; // 0.4pt
        } else {
            height = 26214;
            depth = 0;
        }
        loop {
            if self.scan_keyword("width") {
                self.scan_normal_dimen();
                width = self.cur_val.int();
            } else if self.scan_keyword("height") {
                self.scan_normal_dimen();
                height = self.cur_val.int();
            } else if self.scan_keyword("depth") {
                self.scan_normal_dimen();
                depth = self.cur_val.int();
            } else {
                break;
            }
        }
        self.nodes.alloc(Node::Rule {
            width,
            height,
            depth,
        })
    }

    // ---------------------------------------------------------------
    // Displaying boxes (§173-198).
    // ---------------------------------------------------------------

    /// §173: `short_display`.
    pub fn short_display(&mut self, list: Option<NodeId>) {
        let mut p = list;
        while let Some(id) = p {
            let mut next = self.nodes.link(id);
            match self.nodes.get(id).cloned() {
                Some(Node::Char { font, character }) => {
                    if self.font_in_short_display != font {
                        if (font.0 as usize) >= self.fonts.len() {
                            self.print_char(b'*' as i32);
                        } else {
                            self.print_font_id_text(font);
                        }
                        self.print_char(b' ' as i32);
                        self.font_in_short_display = font;
                    }
                    self.print_char(character as i32);
                }
                Some(Node::HList(_))
                | Some(Node::VList(_))
                | Some(Node::Ins { .. })
                | Some(Node::Whatsit(_))
                | Some(Node::Mark(_))
                | Some(Node::Adjust(_))
                | Some(Node::Unset(_)) => self.print_str("[]"),
                Some(Node::Rule { .. }) => self.print_char(b'|' as i32),
                Some(Node::Glue { spec, .. }) => {
                    if spec != GlueSpec::default() {
                        self.print_char(b' ' as i32);
                    }
                }
                Some(Node::Math { .. }) => self.print_char(b'$' as i32),
                Some(Node::Ligature { list, .. }) => self.short_display(list),
                Some(Node::Disc {
                    replace_count,
                    pre_break,
                    post_break,
                }) => {
                    self.short_display(pre_break);
                    self.short_display(post_break);
                    let mut q = id;
                    for _ in 0..replace_count {
                        if let Some(l) = self.nodes.link(q) {
                            q = l;
                        }
                    }
                    next = self.nodes.link(q);
                }
                _ => {}
            }
            p = next;
        }
    }

    /// §198: `show_box`.
    pub fn show_box(&mut self, id: NodeId) {
        self.depth_threshold = self.eqtb.int_par(SHOW_BOX_DEPTH_CODE);
        self.breadth_max = self.eqtb.int_par(SHOW_BOX_BREADTH_CODE);
        if self.breadth_max <= 0 {
            self.breadth_max = 5;
        }
        self.display_prefix.clear();
        self.show_node_list(Some(id));
        self.print_ln();
    }

    /// §174: `show_node_list`.
    pub(crate) fn show_node_list(&mut self, list: Option<NodeId>) {
        if self.display_prefix.len() as i32 > self.depth_threshold {
            if list.is_some() {
                self.print_str(" []");
            }
            return;
        }
        let mut n = 0i32;
        let mut p = list;
        while let Some(id) = p {
            self.print_ln();
            let prefix = self.display_prefix.clone();
            self.print_bytes(&prefix);
            n += 1;
            if n > self.breadth_max {
                self.print_str("etc.");
                return;
            }
            let next = self.nodes.link(id);
            self.show_node(id);
            p = next;
        }
    }

    fn node_list_display(&mut self, list: Option<NodeId>) {
        self.display_prefix.push(b'.');
        self.show_node_list(list);
        self.display_prefix.pop();
    }

    fn print_font_and_char(&mut self, font: FontId, character: u8) {
        if font.0 as usize >= self.fonts.len() {
            self.print_esc("CLOBBERED.");
        } else {
            self.print_font_id_text(font);
            self.print_char(b' ' as i32);
            self.print_char(character as i32);
        }
    }

    fn print_rule_dimen(&mut self, d: i32) {
        if d == NULL_FLAG {
            self.print_char(b'*' as i32);
        } else {
            self.print_scaled(d);
        }
    }

    fn print_mark_text(&mut self, tokens: &TokenList) {
        self.print_char(b'{' as i32);
        let list = tokens.as_slice().to_vec();
        self.show_token_list(&list, 0, None, self.max_print_line - 10);
        self.print_char(b'}' as i32);
    }

    fn show_glue_set(&mut self, b: &BoxNode) {
        let g = b.glue_set;
        if g != 0.0 && b.glue_sign != NORMAL {
            self.print_str(", glue set ");
            if b.glue_sign == SHRINKING {
                self.print_str("- ");
            }
            if g.abs() > 20000.0 {
                if g > 0.0 {
                    self.print_char(b'>' as i32);
                } else {
                    self.print_str("< -");
                }
                self.print_glue(20000 * 65536, b.glue_order, "");
            } else {
                self.print_glue((65536.0 * g).round() as i32, b.glue_order, "");
            }
        }
    }

    fn show_node(&mut self, id: NodeId) {
        let Some(node) = self.nodes.get(id).cloned() else {
            self.print_str("Bad link, display aborted.");
            return;
        };
        match node {
            Node::Char { font, character } => self.print_font_and_char(font, character),
            Node::HList(b) => {
                self.print_esc("h");
                self.print_str("box(");
                self.print_scaled(b.height);
                self.print_char(b'+' as i32);
                self.print_scaled(b.depth);
                self.print_str(")x");
                self.print_scaled(b.width);
                self.show_glue_set(&b);
                if b.shift != 0 {
                    self.print_str(", shifted ");
                    self.print_scaled(b.shift);
                }
                self.node_list_display(b.list);
            }
            Node::VList(b) => {
                self.print_esc("v");
                self.print_str("box(");
                self.print_scaled(b.height);
                self.print_char(b'+' as i32);
                self.print_scaled(b.depth);
                self.print_str(")x");
                self.print_scaled(b.width);
                self.show_glue_set(&b);
                if b.shift != 0 {
                    self.print_str(", shifted ");
                    self.print_scaled(b.shift);
                }
                self.node_list_display(b.list);
            }
            Node::Unset(u) => {
                self.print_esc("unset");
                self.print_str("box(");
                self.print_scaled(u.height);
                self.print_char(b'+' as i32);
                self.print_scaled(u.depth);
                self.print_str(")x");
                self.print_scaled(u.width);
                if u.span_count != 0 {
                    self.print_str(" (");
                    self.print_int(u.span_count as i32 + 1);
                    self.print_str(" columns)");
                }
                if u.glue_stretch != 0 {
                    self.print_str(", stretch ");
                    self.print_glue(u.glue_stretch, u.glue_order, "");
                }
                if u.glue_shrink != 0 {
                    self.print_str(", shrink ");
                    self.print_glue(u.glue_shrink, u.glue_sign, "");
                }
                self.node_list_display(u.list);
            }
            Node::Rule {
                width,
                height,
                depth,
            } => {
                self.print_esc("rule(");
                self.print_rule_dimen(height);
                self.print_char(b'+' as i32);
                self.print_rule_dimen(depth);
                self.print_str(")x");
                self.print_rule_dimen(width);
            }
            Node::Ins {
                subtype,
                float_cost,
                height,
                depth,
                split_top,
                list,
            } => {
                self.print_esc("insert");
                self.print_int(subtype as i32);
                self.print_str(", natural size ");
                self.print_scaled(height);
                self.print_str("; split(");
                self.print_spec(&split_top, "");
                self.print_char(b',' as i32);
                self.print_scaled(depth);
                self.print_str("); float cost ");
                self.print_int(float_cost);
                self.node_list_display(list);
            }
            Node::Mark(tokens) => {
                self.print_esc("mark");
                self.print_mark_text(&tokens);
            }
            Node::Adjust(list) => {
                self.print_esc("vadjust");
                self.node_list_display(list);
            }
            Node::Ligature {
                font,
                character,
                list,
                subtype,
            } => {
                self.print_font_and_char(font, character);
                self.print_str(" (ligature ");
                if subtype > 1 {
                    self.print_char(b'|' as i32);
                }
                self.font_in_short_display = font;
                self.short_display(list);
                if subtype % 2 == 1 {
                    self.print_char(b'|' as i32);
                }
                self.print_char(b')' as i32);
            }
            Node::Disc {
                replace_count,
                pre_break,
                post_break,
            } => {
                self.print_esc("discretionary");
                if replace_count > 0 {
                    self.print_str(" replacing ");
                    self.print_int(replace_count as i32);
                }
                self.node_list_display(pre_break);
                self.display_prefix.push(b'|');
                self.show_node_list(post_break);
                self.display_prefix.pop();
            }
            Node::Whatsit(w) => self.show_whatsit(&w),
            Node::Math { subtype, width } => {
                self.print_esc("math");
                self.print_str(if subtype == 0 { "on" } else { "off" });
                if width != 0 {
                    self.print_str(", surrounded ");
                    self.print_scaled(width);
                }
            }
            Node::Glue {
                spec,
                subtype,
                leader,
            } => {
                if subtype >= A_LEADERS {
                    self.print_esc("");
                    if subtype == C_LEADERS {
                        self.print_char(b'c' as i32);
                    } else if subtype == X_LEADERS {
                        self.print_char(b'x' as i32);
                    }
                    self.print_str("leaders ");
                    self.print_spec(&spec, "");
                    self.node_list_display(leader);
                } else {
                    self.print_esc("glue");
                    if subtype != NORMAL {
                        self.print_char(b'(' as i32);
                        if subtype < COND_MATH_GLUE {
                            self.print_skip_param(subtype as usize - 1);
                        } else if subtype == COND_MATH_GLUE {
                            self.print_esc("nonscript");
                        } else {
                            self.print_esc("mskip");
                        }
                        self.print_char(b')' as i32);
                    }
                    if subtype != COND_MATH_GLUE {
                        self.print_char(b' ' as i32);
                        if subtype < COND_MATH_GLUE {
                            self.print_spec(&spec, "");
                        } else {
                            self.print_spec(&spec, "mu");
                        }
                    }
                }
            }
            Node::Kern { width, subtype } => {
                if subtype != MU_GLUE {
                    self.print_esc("kern");
                    if subtype != NORMAL {
                        self.print_char(b' ' as i32);
                    }
                    self.print_scaled(width);
                    if subtype == ACC_KERN {
                        self.print_str(" (for accent)");
                    }
                } else {
                    self.print_esc("mkern");
                    self.print_scaled(width);
                    self.print_str("mu");
                }
            }
            Node::Penalty { penalty } => {
                self.print_esc("penalty ");
                self.print_int(penalty);
            }
        }
    }

    fn print_write_stream(&mut self, stream: i32) {
        // §1356 `print_write_whatsit`: * for >15 and - for negative.
        if stream < 16 {
            self.print_int(stream);
        } else if stream == 16 {
            self.print_char(b'*' as i32);
        } else {
            self.print_char(b'-' as i32);
        }
    }

    fn show_whatsit(&mut self, w: &Whatsit) {
        match w {
            Whatsit::Open { stream, name } => {
                self.print_esc("openout");
                self.print_write_stream(*stream);
                self.print_char(b'=' as i32);
                self.print_str(name);
            }
            Whatsit::Write {
                stream,
                expansion,
                tokens,
            } => {
                self.print_esc("write");
                self.print_write_stream(*stream);
                if *expansion {
                    self.print_str("(expanded)");
                }
                let list = tokens.as_slice().to_vec();
                self.print_char(b'{' as i32);
                self.show_token_list(&list, 0, None, self.error_line);
                self.print_char(b'}' as i32);
            }
            Whatsit::Close { stream } => {
                self.print_esc("closeout");
                self.print_write_stream(*stream);
            }
            Whatsit::Special { tokens } => {
                self.print_esc("special");
                let list = tokens.as_slice().to_vec();
                self.print_char(b'{' as i32);
                self.show_token_list(&list, 0, None, self.error_line);
                self.print_char(b'}' as i32);
            }
            Whatsit::Language { number } => {
                self.print_esc("setlanguage");
                self.print_int(*number);
            }
            Whatsit::Pdf(p) => match p {
                PdfWhatsit::Literal { immediate, tokens } => {
                    self.print_esc(if *immediate {
                        "pdfliteral"
                    } else {
                        "pdfliteral"
                    });
                    let list = tokens.as_slice().to_vec();
                    self.print_char(b'{' as i32);
                    self.show_token_list(&list, 0, None, self.error_line);
                    self.print_char(b'}' as i32);
                }
                PdfWhatsit::Destination { name } => {
                    self.print_esc("pdfdest");
                    self.print_str(name);
                }
                PdfWhatsit::Other { name, payload } => {
                    self.print_esc("pdf");
                    self.print_str(name);
                    self.print_str("(");
                    self.print_str(payload);
                    self.print_str(")");
                }
            },
        }
    }
}

/// Register the box primitives whose handlers live here.
pub fn register(r: &mut crate::registry::Registry) {
    r.primitive("hbox", MAKE_BOX, (VTOP_CODE + HMODE) as i32);
    r.primitive("vbox", MAKE_BOX, (VTOP_CODE + VMODE) as i32);
    r.primitive("vtop", MAKE_BOX, VTOP_CODE);
    r.primitive("box", MAKE_BOX, BOX_CODE);
    r.primitive("copy", MAKE_BOX, COPY_CODE);
    r.primitive("kern", KERN, 0);
    r.primitive("hskip", HSKIP, 0);
    r.primitive("vskip", VSKIP, 0);
    r.primitive("penalty", BREAK_PENALTY, 0);
    r.primitive("vrule", VRULE, 0);
    r.primitive("hrule", HRULE, 0);
}

/// The context of a box construction (`tex.web` §640).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoxContext {
    /// `\setbox<n>=...` (the global flag is decided by the prefix).
    Register { index: u16, global: bool },
    /// `\hbox{...}` / `\vbox{...}` used as an ordinary item.
    Append,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::BATCH_MODE;

    #[test]
    fn arena_reuses_freed_slots() {
        let mut arena = NodeArena::new();
        let a = arena.alloc(Node::Penalty { penalty: 1 });
        let b = arena.alloc(Node::Penalty { penalty: 2 });
        assert_ne!(a, b);
        arena.free_node(a);
        let c = arena.alloc(Node::Penalty { penalty: 3 });
        assert_eq!(a, c);
        assert!(arena.is_valid(b));
    }

    #[test]
    fn copy_node_list_is_deep_and_flush_frees_all() {
        let mut arena = NodeArena::new();
        let child = arena.alloc(Node::Kern {
            width: 65536,
            subtype: EXPLICIT,
        });
        let boxed = arena.alloc(Node::HList(BoxNode {
            list: Some(child),
            ..BoxNode::empty(65536)
        }));
        let tail = arena.alloc(Node::Penalty { penalty: 7 });
        arena.set_link(boxed, Some(tail));
        let copy = arena.copy_node_list(Some(boxed)).unwrap();
        assert_ne!(copy, boxed);
        let Node::HList(cb) = arena.get(copy).unwrap() else {
            panic!("copy is not a box");
        };
        assert_ne!(cb.list, Some(child));
        let copied_tail = arena.link(copy).unwrap();
        assert_ne!(copied_tail, tail);
        assert_eq!(arena.get(copied_tail), Some(&Node::Penalty { penalty: 7 }));
        arena.flush_node_list(Some(boxed));
        arena.flush_node_list(Some(copy));
        assert!(!arena.is_valid(boxed));
        assert!(!arena.is_valid(copy));
    }

    #[test]
    fn replacing_a_box_register_flushes_the_old_box() {
        let mut vm = Vm::new(BATCH_MODE, true);
        for _ in 0..1000 {
            let boxed = vm.hpack(None, 0, 0);
            vm.assign_box_reg(0, Some(boxed), false);
        }
        assert!(
            vm.nodes.live_count() <= 1,
            "box register replacement leaked: {} live nodes",
            vm.nodes.live_count()
        );
        vm.assign_box_reg(0, None, false);
        assert_eq!(vm.nodes.live_count(), 0);
    }

    #[test]
    fn group_restore_flushes_the_discarded_box() {
        let mut vm = Vm::new(BATCH_MODE, true);
        for _ in 0..1000 {
            vm.new_save_level(0);
            let boxed = vm.hpack(None, 0, 0);
            vm.assign_box_reg(0, Some(boxed), false);
            vm.unsave();
        }
        assert_eq!(
            vm.nodes.live_count(),
            0,
            "restoring a box register leaked its old value"
        );
    }

    #[test]
    fn nest_push_pop_and_tail_append() {
        let mut vm = Vm::new(BATCH_MODE, true);
        let a = vm.nodes.alloc(Node::Penalty { penalty: 1 });
        vm.tail_append(a);
        assert_eq!(vm.cur_list.head, Some(a));
        assert_eq!(vm.cur_list.tail, Some(a));
        let outer = vm.cur_list.head;
        vm.push_nest();
        assert_eq!(vm.mode, VMODE);
        let b = vm.nodes.alloc(Node::Penalty { penalty: 2 });
        vm.tail_append(b);
        assert_ne!(vm.cur_list.head, outer);
        let list = vm.take_current_list();
        assert_eq!(list, Some(b));
        vm.pop_nest();
        assert_eq!(vm.cur_list.head, outer);
    }
}
