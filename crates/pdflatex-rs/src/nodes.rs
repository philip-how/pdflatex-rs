//! Node lists, the semantic nest and box display (`tex.web` §133-219,
//! §649-679).
//!
//! Nodes live in an arena of `u32` handles.  Every node carries TeX's
//! singly linked `link`; children are `Option<NodeId>` so a void list is
//! `None`.  The arena reuses freed slots (a free list) exactly like TeX's
//! `get_avail`/`free_node` storage.

use crate::Vm;
use crate::cmd::*;
use crate::eqtb::*;
use crate::font_expand::FontSubstitution;
use crate::ids::*;
use crate::token::*;

// §134: rule dimensions marked "running".
pub const NULL_FLAG: i32 = -0x4000_0000;
// §211: `ignore_depth` for a fresh vertical list.
pub const IGNORE_DEPTH: i32 = -65_536_000;
// §108: `max_dimen` = 2^30 - 1.
pub const MAX_DIMEN: i32 = 0x3fff_ffff;
// §1120: `default_code` for a fraction's default rule thickness.
pub const DEFAULT_CODE: i32 = 0x4000_0000;
// pdftex.web §??: `dlist`, the subtype of an hbox from display math.
pub const DLIST: u16 = 2;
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
/// `tex.web` §1054: `\shipout` is the first `leader_ship` chr code; this
/// slice leaves it undefined because the M3 backend owns shipout.  An M3
/// handler can register `LEADER_SHIP` with this chr code without touching
/// the leaders construction/packing code.
pub const SHIP_OUT_CHR: i32 = A_LEADERS as i32 - 1;
// §284: kern subtypes.
pub const EXPLICIT: u8 = 1;
pub const ACC_KERN: u8 = 2;
pub const AUTO_KERN: u8 = 3;
// §284: glue sign.
pub const STRETCHING: u8 = 1;
pub const SHRINKING: u8 = 2;
// §976: value of `page_contents` (`empty` is zero).
pub const PAGE_EMPTY: u8 = 0;
pub const PAGE_INSERTS_ONLY: u8 = 1;
pub const PAGE_BOX_THERE: u8 = 2;

/// §645: the `to`/`spread` modifier of a box specification.  `Exactly`
/// and `Additional` are TeX's `exactly` and `additional`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackMode {
    Exactly,
    Additional,
    /// pdfTeX `cal_expand_ratio` (`pdftex.web:20652`): first pass that
    /// computes the line's font-expansion ratio.
    CalExpandRatio,
    /// pdfTeX `subst_ex_font` (`pdftex.web:20654`): re-pack with the
    /// expanded fonts selected by the just-computed ratio.
    SubstExFont,
}

impl PackMode {
    /// Convert the `spec_code` stored by `scan_spec` (snapshot-compatible
    /// `u8`: 0 = `to`, 1 = `spread`).
    pub fn from_spec_code(code: u8) -> PackMode {
        if code == 0 {
            PackMode::Exactly
        } else {
            PackMode::Additional
        }
    }
}

/// pdfTeX's `left_side`/`right_side` subtype of a margin-kern node
/// (`pdftex.web:3777-3778`).  The node itself owns the character identity
/// (font and code), not a pointer to the visible character.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MarginSide {
    Left,
    Right,
}

/// A box's common fields (`tex.web` §133-134, §140).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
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
///
/// The last four fields are TeX's reuse of an alignrecord's box fields
/// (`tex.web` §768): `align_extra` is `info(q+list_offset)` (the command
/// that ended the cell), `u_part`/`v_part` are the \<u_j>/\<v_j> templates,
/// and `span_head` is `info(q)` (the span-node list; `None` is `end_span`).
#[derive(Clone, Debug, PartialEq)]
pub struct UnsetNode {
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub shift: i32,
    pub list: Option<NodeId>,
    pub glue_stretch: i32,
    pub glue_shrink: i32,
    pub glue_order: u8,
    pub glue_sign: u8,
    pub span_count: u16,
    pub align_extra: i32,
    pub u_part: Option<TokenList>,
    pub v_part: Option<TokenList>,
    pub span_head: Option<NodeId>,
}

/// Format representation of [`UnsetNode`]: token-list positions become
/// snapshot references.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct FormatUnsetNode {
    pub width: i32,
    pub height: i32,
    pub depth: i32,
    pub shift: i32,
    pub list: Option<NodeId>,
    pub glue_stretch: i32,
    pub glue_shrink: i32,
    pub glue_order: u8,
    pub glue_sign: u8,
    pub span_count: u16,
    pub align_extra: i32,
    pub u_part: Option<TokenRef>,
    pub v_part: Option<TokenRef>,
    pub span_head: Option<NodeId>,
}

impl UnsetNode {
    fn capture_format(self, capture: &mut TokenCapture) -> FormatUnsetNode {
        FormatUnsetNode {
            width: self.width,
            height: self.height,
            depth: self.depth,
            shift: self.shift,
            list: self.list,
            glue_stretch: self.glue_stretch,
            glue_shrink: self.glue_shrink,
            glue_order: self.glue_order,
            glue_sign: self.glue_sign,
            span_count: self.span_count,
            align_extra: self.align_extra,
            u_part: self.u_part.as_ref().map(|list| capture.intern(list)),
            v_part: self.v_part.as_ref().map(|list| capture.intern(list)),
            span_head: self.span_head,
        }
    }

    fn restore_format(value: FormatUnsetNode, resolver: &TokenResolver) -> Result<Self, String> {
        Ok(UnsetNode {
            width: value.width,
            height: value.height,
            depth: value.depth,
            shift: value.shift,
            list: value.list,
            glue_stretch: value.glue_stretch,
            glue_shrink: value.glue_shrink,
            glue_order: value.glue_order,
            glue_sign: value.glue_sign,
            span_count: value.span_count,
            align_extra: value.align_extra,
            u_part: value.u_part.map(|id| resolver.resolve(id)).transpose()?,
            v_part: value.v_part.map(|id| resolver.resolve(id)).transpose()?,
            span_head: value.span_head,
        })
    }
}

// §1120/§1130: noad classes (`ord_noad` .. `inner_noad`) and the other
// noad kinds, with TeX's numeric order (types 20..35 in tex.web).
pub const ORD_NOAD: u8 = 0;
pub const OP_NOAD: u8 = 1;
pub const BIN_NOAD: u8 = 2;
pub const REL_NOAD: u8 = 3;
pub const OPEN_NOAD: u8 = 4;
pub const CLOSE_NOAD: u8 = 5;
pub const PUNCT_NOAD: u8 = 6;
pub const INNER_NOAD: u8 = 7;
pub const RADICAL_NOAD: u8 = 8;
pub const FRACTION_NOAD: u8 = 9;
pub const UNDER_NOAD: u8 = 10;
pub const OVER_NOAD: u8 = 11;
pub const ACCENT_NOAD: u8 = 12;
pub const VCENTER_NOAD: u8 = 13;
pub const LEFT_NOAD: u8 = 14;
pub const RIGHT_NOAD: u8 = 15;

// pdftex.web §1120 (`etex.ch`): `right_noad` subtype for e-TeX's `\middle`.
// It is 1, not `NOAD_NORMAL`/`NOAD_LIMITS`; a `right_noad` with this subtype
// is a middle delimiter inside a `math_left_group`.
pub const MIDDLE_NOAD: u8 = 1;

// §1120: `subtype` of an op noad.
pub const NOAD_NORMAL: u8 = 0;
pub const NOAD_LIMITS: u8 = 1;
pub const NOAD_NO_LIMITS: u8 = 2;

// §1130: even style codes; add one for the cramped variant.
pub const DISPLAY_STYLE: u8 = 0;
pub const TEXT_STYLE: u8 = 2;
pub const SCRIPT_STYLE: u8 = 4;
pub const SCRIPT_SCRIPT_STYLE: u8 = 6;

/// One of a noad's principal fields (`tex.web` §1120).  The variants mirror
/// TeX's `math_type`; `SubMlist(None)` is an empty formula and is not the
/// same as `Empty`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum MathField {
    Empty,
    MathChar { fam: u8, character: u8 },
    MathTextChar { fam: u8, character: u8 },
    SubBox(NodeId),
    SubMlist(Option<NodeId>),
}

impl MathField {
    pub fn is_empty(&self) -> bool {
        matches!(self, MathField::Empty)
    }

    pub fn math_char(&self) -> Option<(u8, u8)> {
        match *self {
            MathField::MathChar { fam, character } | MathField::MathTextChar { fam, character } => {
                Some((fam, character))
            }
            _ => None,
        }
    }
}

/// §1128: the four subfields of a delimiter field.  TeX's null delimiter is
/// all zeroes, hence `Default`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Delimiter {
    pub small_fam: u8,
    pub small_char: u8,
    pub large_fam: u8,
    pub large_char: u8,
}

/// §1120-1140: a math noad.  The width of the record covers every noad kind;
/// fields unused by a given kind stay empty/zero.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NoadNode {
    /// `ord_noad` .. `right_noad`.
    pub kind: u8,
    pub subtype: u8,
    pub nucleus: MathField,
    pub supscr: MathField,
    pub subscr: MathField,
    /// `accent_chr` for an accent noad.
    pub accent: MathField,
    /// `thickness` of a fraction noad (`default_code` for the default rule).
    pub thickness: i32,
    pub left_delimiter: Delimiter,
    pub right_delimiter: Delimiter,
    /// §680 `new_hlist`: first-pass translation; `None` before conversion.
    pub new_hlist: Option<NodeId>,
}

impl NoadNode {
    pub fn new(kind: u8) -> NoadNode {
        NoadNode {
            kind,
            subtype: NOAD_NORMAL,
            nucleus: MathField::Empty,
            supscr: MathField::Empty,
            subscr: MathField::Empty,
            accent: MathField::Empty,
            thickness: 0,
            left_delimiter: Delimiter::default(),
            right_delimiter: Delimiter::default(),
            new_hlist: None,
        }
    }

    pub fn field(&self, field: NoadField) -> &MathField {
        match field {
            NoadField::Nucleus => &self.nucleus,
            NoadField::Sup => &self.supscr,
            NoadField::Sub => &self.subscr,
            NoadField::Accent => &self.accent,
        }
    }

    pub fn field_mut(&mut self, field: NoadField) -> &mut MathField {
        match field {
            NoadField::Nucleus => &mut self.nucleus,
            NoadField::Sup => &mut self.supscr,
            NoadField::Sub => &mut self.subscr,
            NoadField::Accent => &mut self.accent,
        }
    }
}

/// A destination for `scan_math`'s field (§1150 `scan_math(p)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NoadField {
    Nucleus,
    Sup,
    Sub,
    Accent,
}

/// Where a nested `{...}` math list must be stored when its group closes
/// (TeX's `saved(0)` field pointer, kept typed).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MathTarget {
    Field {
        noad: NodeId,
        field: NoadField,
    },
    /// `\mathchoice`: choose one of the four mlists of `noad`.
    Choice {
        noad: NodeId,
        stage: u8,
    },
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
        /// `\special shipout`: expand the stored tokens only at shipout
        /// (`pdftex.web:34106-34110`, `latespecial_node`).
        late: bool,
        tokens: TokenList,
    },
    Language {
        number: i32,
        left_hyphen_min: u8,
        right_hyphen_min: u8,
    },
    Pdf(PdfWhatsit),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PdfWhatsit {
    Literal {
        /// `\pdfliteral shipout`: expand the stored tokens at shipout time.
        late: bool,
        mode: LiteralMode,
        tokens: TokenList,
    },
    ColorStack {
        stack: i32,
        command: ColorStackCommand,
        /// Set/push data; absent for pop/current (`pdftex.web` §16564).
        tokens: Option<TokenList>,
    },
    /// `\pdfsetmatrix` (`pdftex.web:16579`): the expanded token list is
    /// rendered and parsed as exactly four numbers at shipout.
    SetMatrix {
        tokens: TokenList,
    },
    /// `\pdfsave` (`pdftex.web:16583`): no data.
    Save,
    /// `\pdfrestore` (`pdftex.web:16586`): no data.
    Restore,
    /// `\pdfsavepos` (`pdftex.web:33786`): at shipout the traversal writes the
    /// current source coordinates to the runtime last-position pair.
    SavePos,
    /// `\pdfrefobj` (`pdftex.web:16590`): a typed object-number reference.
    /// At shipout the object number is appended to the page-local raw-object
    /// list; the definition itself lives in the persistent object table.
    RefObj {
        object: crate::pdf::PdfObjId,
    },
    /// `\pdfrefxform` (`pdftex.web:16603-16607`, `:34441-34451`): a Form
    /// XObject reference.  The source stores the object number plus the
    /// object's width/height/depth words in the whatsit at scan time.
    RefXform {
        object: crate::pdf::PdfObjId,
        width: i32,
        height: i32,
        depth: i32,
    },
    /// `\pdfrefximage` (`pdftex.web:16622-16627`, `:34701-34709`): a native
    /// Image XObject reference.  Like forms, the source stores the object
    /// number plus the scanned PDF width/height/depth words in the whatsit.
    RefXimage {
        object: crate::pdf::PdfObjId,
        width: i32,
        height: i32,
        depth: i32,
    },
    /// `\pdfannot` (`pdftex.web:34903-34922`): a general annotation.  The raw
    /// expanded dictionary tokens are rendered at the page mark write point.
    Annot {
        object: crate::pdf::PdfObjId,
        width: i32,
        height: i32,
        depth: i32,
        data: TokenList,
        /// Live source `mem[p+1..p+4]` words.  Node memory is not part of a
        /// format dump, so this starts from the scan dimensions and is only
        /// mutated by `do_annot` during shipout.
        geometry: crate::pdf::link::PdfMarkGeometry,
    },
    /// `\pdfstartlink` (`pdftex.web:34924-34936`).
    StartLink {
        object: crate::pdf::PdfObjId,
        width: i32,
        height: i32,
        depth: i32,
        attr: Option<TokenList>,
        action: crate::pdf::link::PdfAction,
        /// Live source `mem[p+1..p+4]` words, mutated by `do_link` and read
        /// again by leader replicas and page mark writes.
        geometry: crate::pdf::link::PdfMarkGeometry,
    },
    /// `\pdfendlink` (`pdftex.web:34938-34945`).
    EndLink,
    /// `\pdfdest` (`pdftex.web:35061-35135`).  The destination object itself
    /// is created at shipout by `do_dest`, not while scanning.
    Dest {
        id: crate::pdf::link::PdfDestId,
        dest_type: crate::pdf::link::PdfDestType,
        zoom: Option<i32>,
        width: i32,
        height: i32,
        depth: i32,
    },
    Other {
        name: String,
        payload: String,
    },
}

/// `pdftex.web` §16554: modes of resetting the text matrix while writing
/// literal data to the page stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LiteralMode {
    /// `set_origin`: end text if needed and set the CTM to the current point.
    SetOrigin,
    /// `direct_page`: end text if needed, but don't change the CTM.
    DirectPage,
    /// `direct_always`: don't end text and don't change the CTM.
    DirectAlways,
}

/// `pdftex.web` §16573: color stack actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ColorStackCommand {
    Set,
    Push,
    Pop,
    Current,
}

/// Format representation of [`PdfWhatsit`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum FormatPdfWhatsit {
    Literal {
        late: bool,
        mode: LiteralMode,
        tokens: TokenRef,
    },
    ColorStack {
        stack: i32,
        command: ColorStackCommand,
        tokens: Option<TokenRef>,
    },
    SetMatrix {
        tokens: TokenRef,
    },
    Save,
    Restore,
    SavePos,
    RefObj {
        object: crate::pdf::PdfObjId,
    },
    RefXform {
        object: crate::pdf::PdfObjId,
        width: i32,
        height: i32,
        depth: i32,
    },
    RefXimage {
        object: crate::pdf::PdfObjId,
        width: i32,
        height: i32,
        depth: i32,
    },
    Annot {
        object: crate::pdf::PdfObjId,
        width: i32,
        height: i32,
        depth: i32,
        data: TokenRef,
    },
    StartLink {
        object: crate::pdf::PdfObjId,
        width: i32,
        height: i32,
        depth: i32,
        attr: Option<TokenRef>,
        action: FormatPdfAction,
    },
    EndLink,
    Dest {
        id: FormatPdfDestId,
        dest_type: crate::pdf::link::PdfDestType,
        zoom: Option<i32>,
        width: i32,
        height: i32,
        depth: i32,
    },
    Other {
        name: String,
        payload: String,
    },
}

/// Format representation of [`crate::pdf::link::PdfDestId`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum FormatPdfDestId {
    Num(i32),
    Name(TokenRef),
}

/// Format representation of [`crate::pdf::link::PdfActionKind`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) enum FormatPdfActionKind {
    User {
        tokens: TokenRef,
    },
    Goto {
        named: Option<TokenRef>,
        num: Option<i32>,
    },
    Page {
        page: i32,
        tokens: TokenRef,
    },
    Thread {
        named: Option<TokenRef>,
        num: Option<i32>,
    },
}

/// Format representation of [`crate::pdf::link::PdfAction`].
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct FormatPdfAction {
    pub file: Option<TokenRef>,
    pub new_window: u8,
    pub kind: FormatPdfActionKind,
}

impl FormatPdfDestId {
    fn capture(id: crate::pdf::link::PdfDestId, capture: &mut TokenCapture) -> Self {
        match id {
            crate::pdf::link::PdfDestId::Num(n) => FormatPdfDestId::Num(n),
            crate::pdf::link::PdfDestId::Name(tokens) => {
                FormatPdfDestId::Name(capture.intern(&tokens))
            }
        }
    }

    fn restore(self, resolver: &TokenResolver) -> Result<crate::pdf::link::PdfDestId, String> {
        Ok(match self {
            FormatPdfDestId::Num(n) => crate::pdf::link::PdfDestId::Num(n),
            FormatPdfDestId::Name(tokens) => {
                crate::pdf::link::PdfDestId::Name(resolver.resolve(tokens)?)
            }
        })
    }
}

impl FormatPdfAction {
    fn capture(
        action: &crate::pdf::link::PdfAction,
        capture: &mut TokenCapture,
    ) -> FormatPdfAction {
        use crate::pdf::link::PdfActionKind;
        FormatPdfAction {
            file: action.file.as_ref().map(|tokens| capture.intern(tokens)),
            new_window: action.new_window,
            kind: match &action.kind {
                PdfActionKind::User { tokens } => FormatPdfActionKind::User {
                    tokens: capture.intern(tokens),
                },
                PdfActionKind::Goto { named, num } => FormatPdfActionKind::Goto {
                    named: named.as_ref().map(|tokens| capture.intern(tokens)),
                    num: *num,
                },
                PdfActionKind::Page { page, tokens } => FormatPdfActionKind::Page {
                    page: *page,
                    tokens: capture.intern(tokens),
                },
                PdfActionKind::Thread { named, num } => FormatPdfActionKind::Thread {
                    named: named.as_ref().map(|tokens| capture.intern(tokens)),
                    num: *num,
                },
            },
        }
    }

    fn restore(self, resolver: &TokenResolver) -> Result<crate::pdf::link::PdfAction, String> {
        use crate::pdf::link::PdfActionKind;
        Ok(crate::pdf::link::PdfAction {
            file: match self.file {
                Some(tokens) => Some(resolver.resolve(tokens)?),
                None => None,
            },
            new_window: self.new_window,
            kind: match self.kind {
                FormatPdfActionKind::User { tokens } => PdfActionKind::User {
                    tokens: resolver.resolve(tokens)?,
                },
                FormatPdfActionKind::Goto { named, num } => PdfActionKind::Goto {
                    named: match named {
                        Some(tokens) => Some(resolver.resolve(tokens)?),
                        None => None,
                    },
                    num,
                },
                FormatPdfActionKind::Page { page, tokens } => PdfActionKind::Page {
                    page,
                    tokens: resolver.resolve(tokens)?,
                },
                FormatPdfActionKind::Thread { named, num } => PdfActionKind::Thread {
                    named: match named {
                        Some(tokens) => Some(resolver.resolve(tokens)?),
                        None => None,
                    },
                    num,
                },
            },
        })
    }
}

impl PdfWhatsit {
    fn capture_format(self, capture: &mut TokenCapture) -> FormatPdfWhatsit {
        match self {
            PdfWhatsit::Literal { late, mode, tokens } => FormatPdfWhatsit::Literal {
                late,
                mode,
                tokens: capture.intern(&tokens),
            },
            PdfWhatsit::ColorStack {
                stack,
                command,
                tokens,
            } => FormatPdfWhatsit::ColorStack {
                stack,
                command,
                tokens: tokens.map(|tokens| capture.intern(&tokens)),
            },
            PdfWhatsit::SetMatrix { tokens } => FormatPdfWhatsit::SetMatrix {
                tokens: capture.intern(&tokens),
            },
            PdfWhatsit::Save => FormatPdfWhatsit::Save,
            PdfWhatsit::Restore => FormatPdfWhatsit::Restore,
            PdfWhatsit::SavePos => FormatPdfWhatsit::SavePos,
            PdfWhatsit::RefObj { object } => FormatPdfWhatsit::RefObj { object },
            PdfWhatsit::RefXform {
                object,
                width,
                height,
                depth,
            } => FormatPdfWhatsit::RefXform {
                object,
                width,
                height,
                depth,
            },
            PdfWhatsit::RefXimage {
                object,
                width,
                height,
                depth,
            } => FormatPdfWhatsit::RefXimage {
                object,
                width,
                height,
                depth,
            },
            PdfWhatsit::Annot {
                object,
                width,
                height,
                depth,
                data,
                // Source dumps node memory, but ordinary supported dumps cannot
                // retain a shipped mutable tree: shipout consumes and flushes it.
                // Surviving registered boxes still have their scanned dimensions.
                geometry: _,
            } => FormatPdfWhatsit::Annot {
                object,
                width,
                height,
                depth,
                data: capture.intern(&data),
            },
            PdfWhatsit::StartLink {
                object,
                width,
                height,
                depth,
                attr,
                action,
                geometry: _,
            } => FormatPdfWhatsit::StartLink {
                object,
                width,
                height,
                depth,
                attr: attr.as_ref().map(|tokens| capture.intern(tokens)),
                action: FormatPdfAction::capture(&action, capture),
            },
            PdfWhatsit::EndLink => FormatPdfWhatsit::EndLink,
            PdfWhatsit::Dest {
                id,
                dest_type,
                zoom,
                width,
                height,
                depth,
            } => FormatPdfWhatsit::Dest {
                id: FormatPdfDestId::capture(id, capture),
                dest_type,
                zoom,
                width,
                height,
                depth,
            },
            PdfWhatsit::Other { name, payload } => FormatPdfWhatsit::Other { name, payload },
        }
    }

    fn restore_format(value: FormatPdfWhatsit, resolver: &TokenResolver) -> Result<Self, String> {
        Ok(match value {
            FormatPdfWhatsit::Literal { late, mode, tokens } => PdfWhatsit::Literal {
                late,
                mode,
                tokens: resolver.resolve(tokens)?,
            },
            FormatPdfWhatsit::ColorStack {
                stack,
                command,
                tokens,
            } => PdfWhatsit::ColorStack {
                stack,
                command,
                tokens: match tokens {
                    Some(tokens) => Some(resolver.resolve(tokens)?),
                    None => None,
                },
            },
            FormatPdfWhatsit::SetMatrix { tokens } => PdfWhatsit::SetMatrix {
                tokens: resolver.resolve(tokens)?,
            },
            FormatPdfWhatsit::Save => PdfWhatsit::Save,
            FormatPdfWhatsit::Restore => PdfWhatsit::Restore,
            FormatPdfWhatsit::SavePos => PdfWhatsit::SavePos,
            FormatPdfWhatsit::RefObj { object } => PdfWhatsit::RefObj { object },
            FormatPdfWhatsit::RefXform {
                object,
                width,
                height,
                depth,
            } => PdfWhatsit::RefXform {
                object,
                width,
                height,
                depth,
            },
            FormatPdfWhatsit::RefXimage {
                object,
                width,
                height,
                depth,
            } => PdfWhatsit::RefXimage {
                object,
                width,
                height,
                depth,
            },
            FormatPdfWhatsit::Annot {
                object,
                width,
                height,
                depth,
                data,
            } => PdfWhatsit::Annot {
                object,
                width,
                height,
                depth,
                data: resolver.resolve(data)?,
                geometry: crate::pdf::link::PdfMarkGeometry::dimensions(width, height, depth),
            },
            FormatPdfWhatsit::StartLink {
                object,
                width,
                height,
                depth,
                attr,
                action,
            } => PdfWhatsit::StartLink {
                object,
                width,
                height,
                depth,
                attr: match attr {
                    Some(tokens) => Some(resolver.resolve(tokens)?),
                    None => None,
                },
                action: action.restore(resolver)?,
                geometry: crate::pdf::link::PdfMarkGeometry::dimensions(width, height, depth),
            },
            FormatPdfWhatsit::EndLink => PdfWhatsit::EndLink,
            FormatPdfWhatsit::Dest {
                id,
                dest_type,
                zoom,
                width,
                height,
                depth,
            } => PdfWhatsit::Dest {
                id: id.restore(resolver)?,
                dest_type,
                zoom,
                width,
                height,
                depth,
            },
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
        /// Schema 28 adds this field.  `#[serde(default)]` keeps the serde
        /// DTO readable, but it is not a bincode layout migration: a typed
        /// special whatsit may exist through the Rust API even when the old
        /// CLI format lacked the primitive, so format load rejects 0..=27.
        #[serde(default)]
        late: bool,
        tokens: TokenRef,
    },
    Language {
        number: i32,
        left_hyphen_min: u8,
        right_hyphen_min: u8,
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
            Whatsit::Special { late, tokens } => FormatWhatsit::Special {
                late,
                tokens: capture.intern(&tokens),
            },
            Whatsit::Language {
                number,
                left_hyphen_min,
                right_hyphen_min,
            } => FormatWhatsit::Language {
                number,
                left_hyphen_min,
                right_hyphen_min,
            },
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
            FormatWhatsit::Special { late, tokens } => Whatsit::Special {
                late,
                tokens: resolver.resolve(tokens)?,
            },
            FormatWhatsit::Language {
                number,
                left_hyphen_min,
                right_hyphen_min,
            } => Whatsit::Language {
                number,
                left_hyphen_min,
                right_hyphen_min,
            },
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
    Mark {
        class: u16,
        tokens: TokenList,
    },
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
    Noad(NoadNode),
    Style {
        subtype: u8,
    },
    Choice {
        display: Option<NodeId>,
        text: Option<NodeId>,
        script: Option<NodeId>,
        script_script: Option<NodeId>,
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
    /// pdfTeX `margin_kern_node` (`pdftex.web:3772`): a negative kern whose
    /// width is owned by the line's edge character.  It advances the PDF
    /// cursor but never paints a glyph.
    MarginKern {
        width: i32,
        font: FontId,
        character: u8,
        side: MarginSide,
    },
    Penalty {
        penalty: i32,
    },
    Unset(UnsetNode),
    /// §768: one entry of an alignrecord's span-width list.  `link` is the
    /// next span, `span` is the number of extra columns spanned.
    Span {
        width: i32,
        span: u16,
    },
}

/// e-TeX `\lastnodetype` value for a node: tex.web's
/// `last_node_type := type(p)+1`.  TeX's internal type order already equals
/// e-TeX's reported numbering (hlist=1 ... unset=14); extension node types
/// above `unset_node` (for example pdfTeX's margin kern) are clamped to
/// `unset_node+2` (=15) exactly as etex.ch does.  Character nodes report 0.
pub(crate) fn last_node_type_value(node: &Node) -> i32 {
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
        Node::Glue { .. } => 11,
        Node::Kern { .. } => 12,
        Node::Penalty { .. } => 13,
        Node::Unset(_) => 14,
        Node::Noad(_) | Node::Style { .. } | Node::Choice { .. } | Node::Span { .. } => 15,
        Node::MarginKern { .. } => 15,
    }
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
    Mark {
        class: u16,
        tokens: TokenRef,
    },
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
    Noad(NoadNode),
    Style {
        subtype: u8,
    },
    Choice {
        display: Option<NodeId>,
        text: Option<NodeId>,
        script: Option<NodeId>,
        script_script: Option<NodeId>,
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
    MarginKern {
        width: i32,
        font: FontId,
        character: u8,
        side: MarginSide,
    },
    Penalty {
        penalty: i32,
    },
    Unset(FormatUnsetNode),
    Span {
        width: i32,
        span: u16,
    },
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
            Node::Mark { class, tokens } => FormatNode::Mark {
                class,
                tokens: capture.intern(&tokens),
            },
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
            Node::Noad(n) => FormatNode::Noad(n),
            Node::Style { subtype } => FormatNode::Style { subtype },
            Node::Choice {
                display,
                text,
                script,
                script_script,
            } => FormatNode::Choice {
                display,
                text,
                script,
                script_script,
            },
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
            Node::MarginKern {
                width,
                font,
                character,
                side,
            } => FormatNode::MarginKern {
                width,
                font,
                character,
                side,
            },
            Node::Penalty { penalty } => FormatNode::Penalty { penalty },
            Node::Unset(u) => FormatNode::Unset(u.capture_format(capture)),
            Node::Span { width, span } => FormatNode::Span { width, span },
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
            FormatNode::Mark { class, tokens } => Node::Mark {
                class,
                tokens: resolver.resolve(tokens)?,
            },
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
            FormatNode::Noad(n) => Node::Noad(n),
            FormatNode::Style { subtype } => Node::Style { subtype },
            FormatNode::Choice {
                display,
                text,
                script,
                script_script,
            } => Node::Choice {
                display,
                text,
                script,
                script_script,
            },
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
            FormatNode::MarginKern {
                width,
                font,
                character,
                side,
            } => Node::MarginKern {
                width,
                font,
                character,
                side,
            },
            FormatNode::Penalty { penalty } => Node::Penalty { penalty },
            FormatNode::Unset(u) => Node::Unset(UnsetNode::restore_format(u, resolver)?),
            FormatNode::Span { width, span } => Node::Span { width, span },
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

/// Compact per-slot state tag stored parallel to `NodeArena::slots`.
///
/// Invariant: `slots[i]` owns an initialized `Node` iff `tags[i] != TAG_FREE`.
/// Only `TAG_SLOW` slots may own heap resources (`Mark`, `Whatsit`, `Unset`) or
/// have multiple child lists (`Disc`, `Noad`, `Choice`); `get_mut` conservatively
/// downgrades any accessed slot to `TAG_SLOW` so safe public mutation can never
/// break drop or recursive-flush invariants.
const TAG_FREE: u8 = 0;
const TAG_POD: u8 = 1;
const TAG_BOX: u8 = 2;
const TAG_SINGLE_CHILD: u8 = 3;
const TAG_SLOW: u8 = 4;

#[inline(always)]
fn node_tag(node: &Node) -> u8 {
    match node {
        Node::Char { .. }
        | Node::Kern { .. }
        | Node::Glue { leader: None, .. }
        | Node::Penalty { .. }
        | Node::Math { .. }
        | Node::Rule { .. }
        | Node::MarginKern { .. }
        | Node::Style { .. }
        | Node::Span { .. } => TAG_POD,
        Node::HList(_) | Node::VList(_) => TAG_BOX,
        Node::Ins { .. }
        | Node::Adjust(_)
        | Node::Ligature { .. }
        | Node::Glue {
            leader: Some(_), ..
        } => TAG_SINGLE_CHILD,
        Node::Mark { .. }
        | Node::Whatsit(_)
        | Node::Unset(_)
        | Node::Disc { .. }
        | Node::Noad(_)
        | Node::Choice { .. } => TAG_SLOW,
    }
}

/// The node arena.  Slot 0 is permanently void so `NodeId(0)` never names a
/// node; links use `0` for `None` and `id` for `Some(NodeId(id))` in a
/// dense 4-byte parallel array alongside a 1-byte liveness/kind tag array for
/// cache-friendly traversals and zero-drop-glue POD allocation/flushing.
pub struct NodeArena {
    links: Vec<u32>,
    tags: Vec<u8>,
    slots: Vec<std::mem::MaybeUninit<Node>>,
    /// Lazily allocated extra-owner reference counts on the head node of a
    /// shared `HList`/`VList` sublist (`0` = uniquely owned; `k > 0` = `k`
    /// additional boxes share the sublist rooted at this head).  Empty until
    /// the first shared retain; whenever non-empty, `rc.len() == slots.len()`.
    rc: Vec<u32>,
    /// Total number of live extra sublist shares (`sum(rc)`).  Zero in the
    /// common unshared state, making format-capture materialization O(1).
    shared_refs: usize,
    /// Opt-in copy-on-write sharing for TeX's `\copy`/`\unhcopy`/`\unvcopy`.
    /// False by default so publicly accessible `Vm`s, `-ini` format creation,
    /// and checkpoint drivers always deep-copy with distinct `NodeId`s; enabled
    /// only in privately owned non-INITEX CLI compilation and `Session`.
    cow_box_sharing: bool,
    free: Vec<NodeId>,
}

impl Drop for NodeArena {
    fn drop(&mut self) {
        for (tag, slot) in self.tags.iter_mut().zip(self.slots.iter_mut()) {
            if *tag == TAG_SLOW {
                *tag = TAG_FREE;
                // SAFETY: `tag != TAG_FREE` guarantees `slot` is initialized,
                // and setting `*tag = TAG_FREE` prevents double-drop.
                unsafe { slot.assume_init_drop() };
            }
        }
    }
}

impl Clone for NodeArena {
    fn clone(&self) -> Self {
        let mut arena = NodeArena {
            links: self.links.clone(),
            tags: Vec::with_capacity(self.tags.len()),
            slots: Vec::with_capacity(self.slots.len()),
            rc: self.rc.clone(),
            shared_refs: self.shared_refs,
            cow_box_sharing: self.cow_box_sharing,
            free: self.free.clone(),
        };
        for (&tag, slot) in self.tags.iter().zip(self.slots.iter()) {
            let slot = if tag != TAG_FREE {
                // SAFETY: `tag != TAG_FREE` guarantees `slot` is initialized.
                std::mem::MaybeUninit::new(unsafe { slot.assume_init_ref() }.clone())
            } else {
                std::mem::MaybeUninit::uninit()
            };
            // The two vectors have room for all slots. Publish each completed
            // clone to the arena so Drop owns it if a later clone unwinds.
            arena.slots.push(slot);
            arena.tags.push(tag);
        }
        arena
    }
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
    pub(crate) fn capture_format(mut self, capture: &mut TokenCapture) -> FormatNodeArena {
        assert_eq!(
            self.shared_refs, 0,
            "cannot serialize a copy-on-write shared node arena"
        );
        let slots = (0..self.slots.len())
            .map(|i| {
                if self.tags[i] != TAG_FREE {
                    let link = self.links[i];
                    self.tags[i] = TAG_FREE;
                    // SAFETY: this slot was live. Clearing its tag transfers
                    // ownership while the arena still owns the remaining slots.
                    let node = unsafe { self.slots[i].assume_init_read() };
                    Some(FormatNodeSlot {
                        link: (link != 0).then_some(NodeId(link)),
                        node: node.capture_format(capture),
                    })
                } else {
                    None
                }
            })
            .collect();
        FormatNodeArena {
            slots,
            free: std::mem::take(&mut self.free),
        }
    }

    pub(crate) fn restore_format(
        value: FormatNodeArena,
        resolver: &TokenResolver,
    ) -> Result<NodeArena, String> {
        let len = value.slots.len();
        if !matches!(value.slots.first(), Some(None)) {
            return Err("invalid node arena slot zero".to_owned());
        }
        let mut arena = NodeArena {
            links: vec![0; len],
            tags: Vec::with_capacity(len),
            slots: Vec::with_capacity(len),
            rc: Vec::new(),
            shared_refs: 0,
            cow_box_sharing: false,
            free: value.free,
        };
        // Use the as-yet-unpopulated link array to reject duplicate free
        // entries, reserved slot zero, and free entries that name live slots.
        for &id in &arena.free {
            let i = id.0 as usize;
            if i == 0 || !matches!(value.slots.get(i), Some(None)) || arena.links[i] != 0 {
                return Err(format!("invalid free node arena slot {i}"));
            }
            arena.links[i] = 1;
        }
        for (i, slot) in value.slots.into_iter().enumerate() {
            match slot {
                Some(slot) => {
                    let node = Node::restore_format(slot.node, resolver)?;
                    arena.links[i] = slot.link.map_or(0, |id| id.0);
                    arena.tags.push(node_tag(&node));
                    arena.slots.push(std::mem::MaybeUninit::new(node));
                }
                None => {
                    arena.links[i] = 0;
                    arena.tags.push(TAG_FREE);
                    arena.slots.push(std::mem::MaybeUninit::uninit());
                }
            }
        }
        Ok(arena)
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
            links: vec![0],
            tags: vec![TAG_FREE],
            slots: vec![std::mem::MaybeUninit::uninit()],
            rc: Vec::new(),
            shared_refs: 0,
            cow_box_sharing: false,
            free: Vec::new(),
        }
    }

    #[inline(always)]
    fn alloc_with_tag(&mut self, tag: u8, node: Node) -> usize {
        if let Some(id) = self.free.pop() {
            let i = id.0 as usize;
            debug_assert_eq!(self.tags[i], TAG_FREE);
            debug_assert!(self.rc.is_empty() || self.rc[i] == 0);
            self.links[i] = 0;
            self.slots[i].write(node);
            self.tags[i] = tag;
            i
        } else {
            let i = self.slots.len();
            let has_rc = !self.rc.is_empty();
            if i == self.links.capacity()
                || i == self.tags.capacity()
                || i == self.slots.capacity()
                || (has_rc && i == self.rc.capacity())
            {
                self.reserve_slot();
            }
            self.links.push(0);
            self.slots.push(std::mem::MaybeUninit::new(node));
            self.tags.push(tag);
            if has_rc {
                self.rc.push(0);
            }
            i
        }
    }

    #[cold]
    #[inline(never)]
    fn reserve_slot(&mut self) {
        // Reserve before moving the node or extending any parallel array.
        // A failed allocation leaves all existing slots owned by the arena.
        self.links.reserve(1);
        self.tags.reserve(1);
        self.slots.reserve(1);
        if !self.rc.is_empty() {
            self.rc.reserve(1);
        }
    }

    /// `get_node` (§125).
    #[inline]
    pub fn alloc(&mut self, node: Node) -> NodeId {
        let tag = node_tag(&node);
        let i = self.alloc_with_tag(tag, node);
        NodeId(i as u32)
    }

    /// `free_node` (§126).
    #[inline]
    pub fn free_node(&mut self, id: NodeId) {
        let i = id.0 as usize;
        if i != 0 && i < self.tags.len() {
            let tag = self.tags[i];
            if tag != TAG_FREE {
                debug_assert!(self.rc.is_empty() || self.rc[i] == 0);
                self.free.push(id);
                self.tags[i] = TAG_FREE;
                self.links[i] = 0;
                if tag == TAG_SLOW {
                    // SAFETY: `tag != TAG_FREE` guaranteed `slots[i]` was
                    // initialized, and `tags[i]` is now `TAG_FREE`.
                    unsafe { self.slots[i].assume_init_drop() };
                }
            }
        }
    }

    /// Number of live nodes, for leak checks.
    pub fn live_count(&self) -> usize {
        self.slots.len() - 1 - self.free.len()
    }

    #[inline]
    pub fn is_valid(&self, id: NodeId) -> bool {
        let i = id.0 as usize;
        i != 0 && self.tags.get(i).copied().unwrap_or(TAG_FREE) != TAG_FREE
    }

    #[inline]
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        let i = id.0 as usize;
        if *self.tags.get(i)? != TAG_FREE {
            // SAFETY: `tags[i] != TAG_FREE` guarantees `slots[i]` is initialized.
            Some(unsafe { self.slots[i].assume_init_ref() })
        } else {
            None
        }
    }

    /// Every live slot, including nodes not currently reachable from a box
    /// register.  Used by load-time validation of persisted PDF references.
    pub(crate) fn live_nodes(&self) -> impl Iterator<Item = (NodeId, &Node)> {
        self.tags
            .iter()
            .zip(self.slots.iter())
            .enumerate()
            .filter_map(|(index, (&tag, slot))| {
                if tag != TAG_FREE {
                    // SAFETY: `tag != TAG_FREE` guarantees `slot` is initialized.
                    Some((NodeId(index as u32), unsafe { slot.assume_init_ref() }))
                } else {
                    None
                }
            })
    }

    #[inline]
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        let i = id.0 as usize;
        let tag = self.tags.get_mut(i)?;
        if *tag != TAG_FREE {
            // Conservatively mark mutated slots slow so arbitrary variant
            // replacement through `&mut Node` cannot skip Drop or child flush.
            *tag = TAG_SLOW;
            // SAFETY: `*tag != TAG_FREE` guaranteed `slots[i]` is initialized.
            Some(unsafe { self.slots[i].assume_init_mut() })
        } else {
            None
        }
    }

    /// Replace a node while keeping its list link.  Used where tex.web
    /// changes a node's type in place (for example a final glue becoming
    /// the infinite `\parfillskip` penalty).
    pub(crate) fn replace_node(&mut self, id: NodeId, node: Node) {
        let i = id.0 as usize;
        if let Some(&old_tag) = self.tags.get(i) {
            if old_tag != TAG_FREE {
                let new_tag = node_tag(&node);
                if old_tag == TAG_SLOW {
                    // SAFETY: `old_tag != TAG_FREE` guarantees `slots[i]` is initialized.
                    *unsafe { self.slots[i].assume_init_mut() } = node;
                } else {
                    self.slots[i].write(node);
                }
                self.tags[i] = new_tag;
            }
        }
    }

    #[inline]
    pub fn link(&self, id: NodeId) -> Option<NodeId> {
        let next = *self.links.get(id.0 as usize)?;
        (next != 0).then_some(NodeId(next))
    }

    #[inline]
    pub fn set_link(&mut self, id: NodeId, link: Option<NodeId>) {
        let i = id.0 as usize;
        if self.tags.get(i).copied().unwrap_or(TAG_FREE) != TAG_FREE {
            self.links[i] = link.map_or(0, |n| n.0);
        }
    }

    /// `prev_rightmost(s,e)` (`pdftex.web:34368`): the node whose link is
    /// `e`, searching from `s`.  A null start or a list that does not reach
    /// `e` yields null.  With `e = null` this is the tail of the list, and a
    /// list that becomes exhausted before reaching `e` returns null.
    pub(crate) fn prev_rightmost(
        &self,
        start: Option<NodeId>,
        end: Option<NodeId>,
    ) -> Option<NodeId> {
        let end_raw = end.map_or(0, |n| n.0);
        let mut p = start?;
        loop {
            let next = *self.links.get(p.0 as usize)?;
            if next == end_raw {
                return Some(p);
            }
            if next == 0 {
                return None;
            }
            p = NodeId(next);
        }
    }

    /// `cp_skipable` (`pdftex.web:24548-24563`): nodes ignored at a margin
    /// during character protrusion.  Shared by line breaking and the
    /// `\leftmarginkern`/`\rightmarginkern` queries.
    pub(crate) fn cp_skipable(&self, id: Option<NodeId>) -> bool {
        let Some(node) = id.and_then(|id| self.get(id)) else {
            return false;
        };
        match node {
            Node::Ins { .. } | Node::Mark { .. } | Node::Adjust(_) | Node::Penalty { .. } => true,
            Node::Whatsit(w) => !matches!(
                w,
                Whatsit::Pdf(PdfWhatsit::RefXimage { .. } | PdfWhatsit::RefXform { .. })
            ),
            Node::Disc {
                pre_break,
                post_break,
                replace_count,
            } => pre_break.is_none() && post_break.is_none() && *replace_count == 0,
            Node::Math { width, .. } => *width == 0,
            Node::Kern { width, subtype } => {
                *width == 0 || *subtype == NORMAL || *subtype == AUTO_KERN
            }
            Node::Glue { spec, .. } => spec.shared_zero,
            Node::HList(b) => b.width == 0 && b.height == 0 && b.depth == 0 && b.list.is_none(),
            _ => false,
        }
    }

    /// Copy an alignrecord's span-node list (§768).  This is never part of a
    /// user-visible box list, but a copied unset node must not share storage
    /// with the original.
    fn copy_span_list(&mut self, id: Option<NodeId>) -> Option<NodeId> {
        let mut head = None;
        let mut tail: Option<NodeId> = None;
        let mut p = id;
        while let Some(cur) = p {
            let i = cur.0 as usize;
            let Some(Node::Span { width, span }) = self.get(cur) else {
                break;
            };
            let (width, span) = (*width, *span);
            let next_raw = self.links[i];
            let new = self.alloc(Node::Span { width, span });
            match tail {
                Some(t) => self.links[t.0 as usize] = new.0,
                None => head = Some(new),
            }
            tail = Some(new);
            p = (next_raw != 0).then_some(NodeId(next_raw));
        }
        head
    }

    fn flush_span_list(&mut self, id: Option<NodeId>) {
        let mut p = id;
        while let Some(cur) = p {
            let next = self.link(cur);
            self.free_node(cur);
            p = next;
        }
    }

    /// `copy_node_list` (§204): a deep copy of a list and all its sublists.
    /// Token lists are shared handles, as in TeX's reference counts.
    pub fn copy_node_list(&mut self, id: Option<NodeId>) -> Option<NodeId> {
        self.copy_node_list_impl::<false>(id)
    }

    /// Copy-on-write list copy for TeX's `\copy`, `\unhcopy`, and `\unvcopy`.
    /// Each `HList`/`VList` allocates a fresh outer wrapper box node and
    /// shares its non-empty `b.list` in O(1) via `rc`; all mutation/unboxing
    /// paths call [`detach_box_list`] before modifying a box's interior list.
    pub(crate) fn copy_node_list_shared(&mut self, id: Option<NodeId>) -> Option<NodeId> {
        self.copy_node_list_impl::<true>(id)
    }

    fn copy_node_list_impl<const SHARED: bool>(&mut self, id: Option<NodeId>) -> Option<NodeId> {
        let mut head: Option<NodeId> = None;
        let mut tail: Option<NodeId> = None;
        let mut p = id;
        while let Some(cur) = p {
            let i = cur.0 as usize;
            if self.tags.get(i).copied().unwrap_or(TAG_FREE) == TAG_FREE {
                break;
            }
            let next_raw = self.links[i];
            // SAFETY: `tags[i] != TAG_FREE` guarantees `slots[i]` is initialized.
            let slot = unsafe { self.slots[i].assume_init_ref() };
            // Write each POD/single-child variant directly into its destination
            // `MaybeUninit<Node>` slot so LLVM emits only the active variant's
            // bytes instead of copying a full 120-byte `Option<Node>` and
            // running drop glue on the destination.
            let dst = match slot {
                Node::Char { font, character } => {
                    let (font, character) = (*font, *character);
                    self.alloc_with_tag(TAG_POD, Node::Char { font, character })
                }
                Node::Kern { width, subtype } => {
                    let (width, subtype) = (*width, *subtype);
                    self.alloc_with_tag(TAG_POD, Node::Kern { width, subtype })
                }
                Node::Glue {
                    spec,
                    subtype,
                    leader: None,
                } => {
                    let (spec, subtype) = (*spec, *subtype);
                    self.alloc_with_tag(
                        TAG_POD,
                        Node::Glue {
                            spec,
                            subtype,
                            leader: None,
                        },
                    )
                }
                Node::HList(b) => {
                    let mut b = *b;
                    if b.list.is_some() && !(SHARED && self.retain_box_list(b.list)) {
                        b.list = self.copy_node_list_impl::<SHARED>(b.list);
                    }
                    self.alloc_with_tag(TAG_BOX, Node::HList(b))
                }
                Node::VList(b) => {
                    let mut b = *b;
                    if b.list.is_some() && !(SHARED && self.retain_box_list(b.list)) {
                        b.list = self.copy_node_list_impl::<SHARED>(b.list);
                    }
                    self.alloc_with_tag(TAG_BOX, Node::VList(b))
                }
                Node::Penalty { penalty } => {
                    let penalty = *penalty;
                    self.alloc_with_tag(TAG_POD, Node::Penalty { penalty })
                }
                Node::Math { subtype, width } => {
                    let (subtype, width) = (*subtype, *width);
                    self.alloc_with_tag(TAG_POD, Node::Math { subtype, width })
                }
                Node::Rule {
                    width,
                    height,
                    depth,
                } => {
                    let (width, height, depth) = (*width, *height, *depth);
                    self.alloc_with_tag(
                        TAG_POD,
                        Node::Rule {
                            width,
                            height,
                            depth,
                        },
                    )
                }
                Node::Ligature {
                    font,
                    character,
                    list,
                    subtype,
                } => {
                    let (font, character, list, subtype) = (*font, *character, *list, *subtype);
                    let list = if list.is_some() {
                        self.copy_node_list_impl::<SHARED>(list)
                    } else {
                        None
                    };
                    self.alloc_with_tag(
                        TAG_SINGLE_CHILD,
                        Node::Ligature {
                            font,
                            character,
                            list,
                            subtype,
                        },
                    )
                }
                Node::MarginKern {
                    width,
                    font,
                    character,
                    side,
                } => {
                    let (width, font, character, side) = (*width, *font, *character, *side);
                    self.alloc_with_tag(
                        TAG_POD,
                        Node::MarginKern {
                            width,
                            font,
                            character,
                            side,
                        },
                    )
                }
                Node::Style { subtype } => {
                    let subtype = *subtype;
                    self.alloc_with_tag(TAG_POD, Node::Style { subtype })
                }
                Node::Span { width, span } => {
                    let (width, span) = (*width, *span);
                    self.alloc_with_tag(TAG_POD, Node::Span { width, span })
                }
                _ => {
                    let node = self.copy_node_slow_impl::<SHARED>(i);
                    let tag = node_tag(&node);
                    self.alloc_with_tag(tag, node)
                }
            };
            let new = NodeId(dst as u32);
            match tail {
                Some(t) => self.links[t.0 as usize] = new.0,
                None => head = Some(new),
            }
            tail = Some(new);
            p = (next_raw != 0).then_some(NodeId(next_raw));
        }
        head
    }

    #[inline(never)]
    fn copy_node_slow_impl<const SHARED: bool>(&mut self, i: usize) -> Node {
        // SAFETY: caller verified `self.tags[i] != TAG_FREE`.
        let mut node = unsafe { self.slots[i].assume_init_ref() }.clone();
        match &mut node {
            Node::Unset(u) => {
                u.list = self.copy_node_list_impl::<SHARED>(u.list);
                u.span_head = self.copy_span_list(u.span_head);
            }
            Node::Ins { list, .. } => {
                *list = self.copy_node_list_impl::<SHARED>(*list);
            }
            Node::Adjust(list) => {
                *list = self.copy_node_list_impl::<SHARED>(*list);
            }
            Node::Disc {
                pre_break,
                post_break,
                ..
            } => {
                *pre_break = self.copy_node_list_impl::<SHARED>(*pre_break);
                *post_break = self.copy_node_list_impl::<SHARED>(*post_break);
            }
            Node::Glue { leader, .. } => {
                *leader = self.copy_node_list_impl::<SHARED>(*leader);
            }
            Node::Noad(n) => {
                for field in [&mut n.nucleus, &mut n.supscr, &mut n.subscr, &mut n.accent] {
                    match field {
                        MathField::SubBox(id) => {
                            *id = self.copy_node_list_impl::<SHARED>(Some(*id)).unwrap()
                        }
                        MathField::SubMlist(list) => {
                            *list = self.copy_node_list_impl::<SHARED>(*list)
                        }
                        _ => {}
                    }
                }
                n.new_hlist = self.copy_node_list_impl::<SHARED>(n.new_hlist);
            }
            Node::Choice {
                display,
                text,
                script,
                script_script,
            } => {
                *display = self.copy_node_list_impl::<SHARED>(*display);
                *text = self.copy_node_list_impl::<SHARED>(*text);
                *script = self.copy_node_list_impl::<SHARED>(*script);
                *script_script = self.copy_node_list_impl::<SHARED>(*script_script);
            }
            _ => {}
        }
        node
    }

    /// Whether copy-on-write box sublist sharing is enabled for TeX primitives.
    #[cfg(test)]
    #[inline]
    pub(crate) fn cow_box_sharing(&self) -> bool {
        self.cow_box_sharing
    }

    /// Enable or disable copy-on-write box sublist sharing for internally-owned
    /// TeX execution.  Disabling when no shares remain releases the `rc` table.
    #[inline]
    pub(crate) fn set_cow_box_sharing(&mut self, enabled: bool) {
        self.cow_box_sharing = enabled;
        if !enabled && self.shared_refs == 0 {
            self.rc.clear();
        }
    }

    /// Copy a list for TeX's `\copy`, `\unhcopy`, and `\unvcopy`, using
    /// copy-on-write box sublist sharing only when `cow_box_sharing` is active.
    #[inline]
    pub(crate) fn copy_node_list_for_tex(&mut self, id: Option<NodeId>) -> Option<NodeId> {
        if self.cow_box_sharing {
            self.copy_node_list_shared(id)
        } else {
            self.copy_node_list(id)
        }
    }

    /// Whether `id` is the head of a copy-on-write shared box sublist.
    #[inline]
    pub(crate) fn is_shared_head(&self, id: NodeId) -> bool {
        self.shared_refs != 0 && self.rc.get(id.0 as usize).copied().unwrap_or(0) > 0
    }

    #[inline]
    fn retain_box_list(&mut self, child: Option<NodeId>) -> bool {
        let Some(head) = child else {
            return true;
        };
        if self.rc.is_empty() {
            self.rc.resize(self.slots.len(), 0);
        }
        let i = head.0 as usize;
        if let Some(rc) = self.rc.get_mut(i) {
            if let Some(next_rc) = rc.checked_add(1) {
                *rc = next_rc;
                self.shared_refs += 1;
                return true;
            }
        }
        false
    }

    #[inline]
    fn release_box_list(&mut self, child: Option<NodeId>) -> Option<NodeId> {
        let head = child?;
        if self.shared_refs == 0 {
            return Some(head);
        }
        let i = head.0 as usize;
        if let Some(rc) = self.rc.get_mut(i) {
            if *rc > 0 {
                *rc -= 1;
                self.shared_refs -= 1;
                return None;
            }
        }
        Some(head)
    }

    /// Ensure the sublist of `HList`/`VList` node `box_id` is uniquely owned
    /// at its top level before a caller unboxes, splits, or mutates it.
    /// Nested child boxes keep O(1) structural sharing via `copy_node_list_shared`.
    pub(crate) fn detach_box_list(&mut self, box_id: NodeId) -> Option<NodeId> {
        let list = match self.get(box_id) {
            Some(Node::HList(b)) | Some(Node::VList(b)) => b.list,
            _ => return None,
        };
        let head = list?;
        if self.shared_refs == 0 {
            return Some(head);
        }
        let hi = head.0 as usize;
        if self.rc.get(hi).copied().unwrap_or(0) == 0 {
            return Some(head);
        }
        self.rc[hi] -= 1;
        self.shared_refs -= 1;
        let owned = self.copy_node_list_shared(Some(head));
        let bi = box_id.0 as usize;
        debug_assert_ne!(self.tags[bi], TAG_FREE);
        // SAFETY: `self.get(box_id)` verified `slots[bi]` is initialized as
        // `HList`/`VList`.  Mutating `b.list` in place preserves the variant
        // and its fast `TAG_BOX` tag.
        match unsafe { self.slots[bi].assume_init_mut() } {
            Node::HList(b) | Node::VList(b) => b.list = owned,
            _ => unreachable!(),
        }
        owned
    }

    /// `flush_node_list` (§202): free a list and every sublist.
    pub fn flush_node_list(&mut self, id: Option<NodeId>) {
        let mut p = id;
        while let Some(cur) = p {
            let i = cur.0 as usize;
            let tag = self.tags.get(i).copied().unwrap_or(TAG_FREE);
            if tag == TAG_FREE {
                break;
            }
            let next_raw = self.links[i];
            if tag == TAG_POD {
                debug_assert!(self.rc.is_empty() || self.rc[i] == 0);
                // Leaf POD node: never read the 120-byte `slots[i]` or invoke
                // drop glue—just release the slot using the 1-byte tag array.
                self.free.push(cur);
                self.links[i] = 0;
                self.tags[i] = TAG_FREE;
            } else if tag == TAG_BOX {
                debug_assert!(self.rc.is_empty() || self.rc[i] == 0);
                // SAFETY: `tag == TAG_BOX` guarantees `slots[i]` is initialized
                // as `Node::HList` or `Node::VList` (no Drop).
                let child = match unsafe { self.slots[i].assume_init_ref() } {
                    Node::HList(b) | Node::VList(b) => b.list,
                    _ => unreachable!(),
                };
                if let Some(child) = self.release_box_list(child) {
                    self.flush_node_list(Some(child));
                }
                self.free.push(cur);
                self.links[i] = 0;
                self.tags[i] = TAG_FREE;
            } else if tag == TAG_SINGLE_CHILD {
                debug_assert!(self.rc.is_empty() || self.rc[i] == 0);
                // SAFETY: `tag == TAG_SINGLE_CHILD` guarantees `slots[i]` is
                // initialized as a POD single-child variant (no Drop).
                let child = match unsafe { self.slots[i].assume_init_ref() } {
                    Node::Ins { list, .. }
                    | Node::Adjust(list)
                    | Node::Ligature { list, .. }
                    | Node::Glue { leader: list, .. } => *list,
                    _ => unreachable!(),
                };
                if child.is_some() {
                    self.flush_node_list(child);
                }
                self.free.push(cur);
                self.links[i] = 0;
                self.tags[i] = TAG_FREE;
            } else {
                self.flush_node_slow(cur, i);
            }
            p = (next_raw != 0).then_some(NodeId(next_raw));
        }
    }

    #[inline(never)]
    fn flush_node_slow(&mut self, cur: NodeId, i: usize) {
        debug_assert!(self.rc.is_empty() || self.rc[i] == 0);
        // SAFETY: caller verified `self.tags[i] == TAG_SLOW != TAG_FREE`.
        let child = match unsafe { self.slots[i].assume_init_ref() } {
            Node::HList(b) | Node::VList(b) => {
                let child = b.list;
                self.release_box_list(child)
            }
            Node::Ins { list, .. }
            | Node::Adjust(list)
            | Node::Ligature { list, .. }
            | Node::Glue { leader: list, .. } => *list,
            Node::Unset(u) => {
                let (list, span_head) = (u.list, u.span_head);
                self.flush_node_list(list);
                self.flush_span_list(span_head);
                None
            }
            Node::Disc {
                pre_break,
                post_break,
                ..
            } => {
                let (pre, post) = (*pre_break, *post_break);
                self.flush_node_list(pre);
                post
            }
            Node::Noad(n) => {
                let lists =
                    [&n.nucleus, &n.supscr, &n.subscr, &n.accent].map(|field| match field {
                        MathField::SubBox(id) => Some(*id),
                        MathField::SubMlist(list) => *list,
                        _ => None,
                    });
                let new_hlist = n.new_hlist;
                for id in lists.into_iter().flatten() {
                    self.flush_node_list(Some(id));
                }
                new_hlist
            }
            Node::Choice {
                display,
                text,
                script,
                script_script,
            } => {
                let lists = [*display, *text, *script];
                let script_script = *script_script;
                for list in lists {
                    self.flush_node_list(list);
                }
                script_script
            }
            _ => None,
        };
        if child.is_some() {
            self.flush_node_list(child);
        }
        self.free.push(cur);
        self.links[i] = 0;
        self.tags[i] = TAG_FREE;
        // SAFETY: `slots[i]` was initialized and `tags[i]` is now `TAG_FREE`.
        unsafe { self.slots[i].assume_init_drop() };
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
    /// `clang` (`pdftex.web` §1054, `aux.hh.rh`): the hyphenation language
    /// currently active in this horizontal list.  Runtime-only word-list
    /// state; the format loader discards `cur_list`/`nest`, so keeping it
    /// out of the serialized representation preserves the schema-27 format
    /// bytes and the retained format.
    #[serde(skip)]
    pub clang: i32,
    pub mode_line: i32,
    /// `aux` in math mode: the fraction noad waiting for its denominator.
    pub incompleat_noad: Option<NodeId>,
    /// Field that the current `{...}` math group must fill (`saved(0)`).
    pub math_target: Option<MathTarget>,
    /// pdftex.web §1120 `delim_ptr` (`eTeX_aux` in a `math_left_group`):
    /// the most recent `left_noad` or `\middle` noad.  It decides where
    /// `fin_mlist` inserts a fraction when an incompleat noad crosses a
    /// `\middle`.  Purely runtime math-scanning state: `push_nest` clears it
    /// and `pop_nest` restores the saved level, exactly like `eTeX_aux`.
    /// It is skipped in the format encoding because a math group cannot span
    /// a format boundary and the loader discards the semantic nest.
    #[serde(skip)]
    pub delim_ptr: Option<NodeId>,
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
            clang: 0,
            mode_line: 0,
            incompleat_noad: None,
            math_target: None,
            delim_ptr: None,
        }
    }
}

impl Default for SemanticNest {
    fn default() -> Self {
        SemanticNest::new()
    }
}

impl SemanticNest {
    /// Reconstruct the runtime-only `clang` cache after the serialized format
    /// representation has crossed a snapshot boundary.
    ///
    /// `clang` is `#[serde(skip)]` so schema-27 format bytes and the retained
    /// format stay valid; ordinary format loads discard `nest`/`cur_list`
    /// immediately afterwards.  A structural capture/restore keeps them, so
    /// recover the same value the pre-cache implementation inferred on its
    /// next call: `prev_graf`'s low language bits overridden by the last
    /// language whatsit in this level's list.  A copied or unboxed language
    /// whatsit is therefore followed only after a snapshot, exactly as before
    /// this cache existed; live execution keeps the source-exact `clang`.
    pub(crate) fn recover_clang(&mut self, nodes: &NodeArena) {
        let mut clang = self.prev_graf % 65_536;
        let mut p = self.head;
        while let Some(id) = p {
            if let Some(Node::Whatsit(Whatsit::Language { number, .. })) = nodes.get(id) {
                clang = *number;
            }
            p = nodes.link(id);
        }
        self.clang = clang;
    }
}

impl Vm {
    // ---------------------------------------------------------------
    // The semantic nest (§211-219).
    // ---------------------------------------------------------------

    /// §217: `push_nest`.
    pub fn push_nest(&mut self) {
        // tex.web §217 changes head/tail but leaves `aux` alone, so the new
        // semantic level inherits the enclosing `clang`; `pop_nest` restores
        // the saved level's value with the rest of the record.
        let clang = self.cur_list.clang;
        let old = std::mem::replace(&mut self.cur_list, SemanticNest::new());
        self.nest.push(old);
        self.cur_list.mode = if self.mode == MMODE { MMODE } else { VMODE };
        self.cur_list.prev_depth = IGNORE_DEPTH;
        self.cur_list.space_factor = 1000;
        self.cur_list.prev_graf = 0;
        self.cur_list.clang = clang;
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
        if chr == BOX_CODE || chr == COPY_CODE || chr == LAST_BOX_CODE || chr == VSPLIT_CODE {
            let boxed = if chr == VSPLIT_CODE {
                self.scan_register_num();
                let n = self.cur_val.int() as u16;
                if !self.scan_keyword("to") {
                    self.print_err("Missing `to' inserted");
                    self.help(&[
                        "I'm working on `\\vsplit<box number> to <dimen>';",
                        "will look for the <dimen> next.",
                    ]);
                    self.error();
                }
                self.scan_normal_dimen();
                let h = self.cur_val.int();
                self.vsplit(n, h)
            } else {
                let n = if chr == BOX_CODE || chr == COPY_CODE {
                    // etex.ch §47.1079: extended register numbers.
                    self.scan_register_num();
                    self.cur_val.int() as u16
                } else {
                    0
                };
                match chr {
                    BOX_CODE => self.eqtb.void_box_reg(n),
                    COPY_CODE => {
                        let b = self.eqtb.box_regs.get(n);
                        self.nodes.copy_node_list_for_tex(b)
                    }
                    _ => self.last_box(),
                }
            };
            self.box_end(boxed, context);
            return;
        }
        // §649: enter an hbox/vbox/vtop.
        self.box_contexts.push(context);
        let mut k = chr - VTOP_CODE;
        if k == HMODE {
            // §1057: an hbox appended in vertical mode is an *adjusted*
            // hbox: its closing brace enables adjustment collection.  A
            // register, leader or shipout context is at or above
            // `box_flag`, so it uses a plain `hbox_group`.
            let adjusted = self.mode.abs() == VMODE && context.appends_to_list();
            self.scan_spec(
                if adjusted {
                    ADJUSTED_HBOX_GROUP
                } else {
                    HBOX_GROUP
                },
                true,
            );
        } else if k == VMODE {
            self.scan_spec(VBOX_GROUP, true);
        } else {
            self.scan_spec(VTOP_GROUP, true);
            k = VMODE;
        }
        if k == VMODE {
            // §1057: internal vertical mode clears the paragraph parameters
            // that are local to a paragraph.
            self.normal_paragraph();
        }
        self.push_nest();
        self.mode = -k;
        self.cur_list.mode = self.mode;
        if k == VMODE {
            self.cur_list.prev_depth = IGNORE_DEPTH;
            // §1057: `\everyvbox` is contributed after the new level exists.
            let every = self.eqtb.toks_par(EVERY_VBOX_LOC);
            if !every.is_empty() {
                self.begin_token_list(every, EVERY_VBOX_TEXT);
            }
        } else {
            self.cur_list.space_factor = 1000;
            let every = self.eqtb.toks_par(EVERY_HBOX_LOC);
            if !every.is_empty() {
                self.begin_token_list(every, EVERY_HBOX_TEXT);
            }
        }
    }

    /// §1075: `\lastbox`.  Removes the last box from the current list unless
    /// it is part of a discretionary replacement.  Returns the detached box
    /// (whose shift is reset to zero) or `None` for a void result.
    pub fn last_box(&mut self) -> Option<NodeId> {
        if self.mode.abs() == MMODE {
            self.you_cant();
            self.help(&["Sorry; this \\lastbox will be void."]);
            self.error();
            return None;
        }
        if self.mode == VMODE && self.cur_list.head.is_none() {
            self.you_cant();
            self.help(&[
                "Sorry...I usually can't take things from the current page.",
                "This \\lastbox will therefore be void.",
            ]);
            self.error();
            return None;
        }
        let head = self.cur_list.head?;
        let tail = self.cur_list.tail?;
        let is_box = matches!(
            self.nodes.get(tail),
            Some(Node::HList(_)) | Some(Node::VList(_))
        );
        if !is_box {
            return None;
        }
        if head == tail {
            self.cur_list.head = None;
            self.cur_list.tail = None;
            self.set_box_shift(tail, 0);
            return Some(tail);
        }
        // §1075: walk to the node before `tail`, honouring `replace_count`
        // of discretionary nodes; if the walk lands on `tail` the last box
        // is part of a replacement list and stays put.  `prev` must be the
        // node *after* a discretionary's replacement list (TeX's `p`),
        // not the discretionary itself.
        let mut q = head;
        let prev = loop {
            let mut p = q;
            if let Some(Node::Disc { replace_count, .. }) = self.nodes.get(q) {
                for _ in 0..*replace_count {
                    if let Some(next) = self.nodes.link(p) {
                        p = next;
                    }
                }
                if p == tail {
                    return None;
                }
            }
            match self.nodes.link(p) {
                Some(n) => q = n,
                None => return None,
            }
            if q == tail {
                break p;
            }
        };
        let boxed = tail;
        self.nodes.set_link(prev, None);
        self.cur_list.tail = Some(prev);
        self.set_box_shift(boxed, 0);
        Some(boxed)
    }

    /// §1257: `delete_last` for `\unskip`, `\unkern`, `\unpenalty`.
    /// `cur_chr` is the tex.web node type (glue 10, kern 11, penalty 12).
    pub fn delete_last(&mut self) {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum NodeKind {
            Glue,
            Kern,
            Penalty,
        }
        let wanted = match self.cur_chr {
            10 => NodeKind::Glue,
            11 => NodeKind::Kern,
            12 => NodeKind::Penalty,
            _ => return,
        };
        if self.mode == VMODE && self.cur_list.head.is_none() {
            // §1257: at top level the current list has already gone to the
            // page builder.  Apologize unless `\unskip` follows non-glue
            // (last_glue = max_halfword in tex.web).
            let is_glue = wanted == NodeKind::Glue;
            if !is_glue || self.last_glue.is_some() {
                self.you_cant();
                let second = match wanted {
                    NodeKind::Kern => "Try `I\\kern-\\lastkern' instead.",
                    NodeKind::Penalty => "Perhaps you can make the output routine do it.",
                    NodeKind::Glue => "Try `I\\vskip-\\lastskip' instead.",
                };
                self.help(&[
                    "Sorry...I usually can't take things from the current page.",
                    second,
                ]);
                self.error();
            }
            return;
        }
        let Some(tail) = self.cur_list.tail else {
            return;
        };
        // Only the tail itself is removable; a char node is never one of
        // these item types, and any other node type is a silent no-op.
        let tail_matches = match self.nodes.get(tail) {
            Some(Node::Glue { .. }) => NodeKind::Glue,
            Some(Node::Kern { .. }) => NodeKind::Kern,
            Some(Node::Penalty { .. }) => NodeKind::Penalty,
            _ => return,
        };
        if tail_matches != wanted {
            return;
        }
        let Some(head) = self.cur_list.head else {
            return;
        };
        if head == tail {
            // Single-node list: the predecessor is TeX's head sentinel.
            self.cur_list.head = None;
            self.cur_list.tail = None;
            self.nodes.flush_node_list(Some(tail));
            return;
        }
        // Brute-force predecessor scan, skipping a discretionary's
        // replacement list so `p` is the predecessor in the visible list.
        // If the tail sits inside a replacement list, do nothing.
        let mut q = head;
        let prev = loop {
            let mut p = q;
            if let Some(Node::Disc { replace_count, .. }) = self.nodes.get(q) {
                for _ in 0..*replace_count {
                    match self.nodes.link(p) {
                        Some(next) => p = next,
                        None => return,
                    }
                }
                if p == tail {
                    return;
                }
            }
            match self.nodes.link(p) {
                Some(next) => q = next,
                None => return,
            }
            if q == tail {
                break p;
            }
        };
        // Detach then free the removed node and its owned subtree exactly
        // once.  A glue leader, discretionary replacement list or math
        // sublist is freed by flush_node_list along with the item.
        self.nodes.set_link(prev, None);
        self.cur_list.tail = Some(prev);
        self.nodes.flush_node_list(Some(tail));
    }

    /// §1075: `\raise`, `\lower`, `\moveleft`, `\moveright`.  `chr_code` 1
    /// negates the scanned displacement (`\raise`/`\moveleft`).
    pub fn move_box(&mut self, vertical: bool) {
        let chr = self.cur_chr;
        let abs_mode = self.mode.abs();
        let forbidden = (vertical && abs_mode == VMODE)
            || (!vertical && (abs_mode == HMODE || abs_mode == MMODE));
        if forbidden {
            self.you_cant();
            self.help(&[
                "Sorry, but I'm not programmed to handle this case;",
                "I'll just pretend that you didn't ask for it.",
                "If you're in the wrong mode, you might be able to",
                "return to the right one by typing `I}' or `I$' or `I\\par'.",
            ]);
            self.error();
            return;
        }
        self.scan_normal_dimen();
        let d = self.cur_val.int();
        let amount = if chr == 0 { d } else { -d };
        self.scan_box(BoxContext::Shifted { amount });
    }

    /// §1074: append `\hrule`/`\vrule` in the modes where tex.web builds
    /// them directly.  `\hrule` in an hbox is forbidden; `\vrule` in
    /// vertical mode starts a paragraph, which needs the M2b paragraph
    /// builder, so it is reported rather than silently appended.
    pub fn append_rule(&mut self) {
        let abs_mode = self.mode.abs();
        if self.cur_cmd == HRULE && abs_mode == HMODE {
            self.print_err("You can't use `");
            self.print_esc("hrule");
            self.print_str("' here except with leaders");
            self.help(&[
                "To put a horizontal rule in an hbox or an alignment,",
                "you should use \\leaders or \\hrulefill (see The TeXbook).",
            ]);
            self.error();
            return;
        }
        if self.cur_cmd == VRULE && abs_mode == VMODE {
            self.print_err("pdflatex-rs: \\vrule in vertical mode starts a paragraph (M2b)");
            self.help(&["The paragraph builder is not implemented in this milestone."]);
            self.error();
            return;
        }
        if self.cur_cmd == HRULE && abs_mode == MMODE {
            self.print_err("pdflatex-rs: \\hrule in math mode is not implemented (M2c)");
            self.help(&["Math mode belongs to a later milestone."]);
            self.error();
            return;
        }
        let n = self.scan_rule_spec();
        self.tail_append(n);
        if abs_mode == VMODE {
            self.cur_list.prev_depth = IGNORE_DEPTH;
        } else if abs_mode == HMODE {
            self.cur_list.space_factor = 1000;
        }
    }

    /// §1049: `append_glue` for `\hskip`, `\hfil`, `\vskip`, `\vss`, etc.
    /// `cur_chr` selects one of the static glue specs (`fil_code`..) or
    /// `skip_code` (scan an explicit specification).  Returns the new node
    /// so `box_end` can attach a leader to exactly this glue.
    pub fn append_glue(&mut self) -> NodeId {
        let s = self.cur_chr;
        let spec = match s {
            0 => GlueSpec {
                stretch: 65536,
                stretch_order: 1,
                ..GlueSpec::default()
            },
            1 => GlueSpec {
                stretch: 65536,
                stretch_order: 2,
                ..GlueSpec::default()
            },
            2 => GlueSpec {
                stretch: 65536,
                stretch_order: 1,
                shrink: 65536,
                shrink_order: 1,
                ..GlueSpec::default()
            },
            3 => GlueSpec {
                stretch: -65536,
                stretch_order: 1,
                ..GlueSpec::default()
            },
            _ => self.scan_glue(crate::scan::ValueLevel::Glue),
        };
        let n = self.nodes.alloc(Node::Glue {
            spec,
            subtype: NORMAL,
            leader: None,
        });
        self.tail_append(n);
        n
    }

    /// §82: `you_cant` without a following help/error decision.
    pub(crate) fn you_cant(&mut self) {
        self.print_err("You can't use `");
        self.print_cmd_chr(self.cur_cmd, self.cur_chr);
        self.print_str("' in ");
        self.print_mode(self.mode);
    }

    /// §1076: `\unhbox`, `\unhcopy`, `\unvbox`, `\unvcopy`.  A copy keeps
    /// the register; the non-copy form empties it and frees the box node.
    pub fn unpackage(&mut self) {
        let copy = self.cur_chr == COPY_CODE as i32;
        self.scan_register_num();
        let n = self.cur_val.int() as u16;
        let Some(p) = self.eqtb.box_regs.get(n) else {
            return;
        };
        let (is_hlist, is_vlist) = match self.nodes.get(p) {
            Some(Node::HList(_)) => (true, false),
            Some(Node::VList(_)) => (false, true),
            _ => (false, false),
        };
        let compatible = match self.mode.abs() {
            HMODE => is_hlist,
            VMODE => is_vlist,
            _ => false,
        };
        if !compatible {
            self.print_err("Incompatible list can't be unboxed");
            self.help(&[
                "Sorry, Pandora. (You sneaky devil.)",
                "I refuse to unbox an \\hbox in vertical mode or vice versa.",
                "And I can't open any boxes in math mode.",
            ]);
            self.error();
            return;
        }
        // pdftex.web:30178-30186: margin kerns belong to the line that was
        // broken; they are removed from the top level of unboxed material
        // in both the copy and the emptying form.
        if copy {
            let list = match self.nodes.get(p) {
                Some(Node::HList(b)) | Some(Node::VList(b)) => b.list,
                _ => None,
            };
            let copied = self.nodes.copy_node_list_for_tex(list);
            let copied = self.strip_margin_kerns(copied);
            self.append_list(copied);
        } else {
            let list = self.nodes.detach_box_list(p);
            self.eqtb.void_box_reg(n);
            self.nodes.free_node(p);
            let list = self.strip_margin_kerns(list);
            self.append_list(list);
        }
    }

    /// Remove top-level `margin_kern_node`s from an unboxed list
    /// (`pdftex.web:30181`).  Nested boxes keep their own ownership.
    fn strip_margin_kerns(&mut self, list: Option<NodeId>) -> Option<NodeId> {
        let mut head = list;
        let mut prev: Option<NodeId> = None;
        let mut p = list;
        while let Some(id) = p {
            let next = self.nodes.link(id);
            if matches!(self.nodes.get(id), Some(Node::MarginKern { .. })) {
                match prev {
                    Some(q) => self.nodes.set_link(q, next),
                    None => head = next,
                }
                self.nodes.free_node(id);
            } else {
                prev = Some(id);
            }
            p = next;
        }
        head
    }

    /// Append a whole linked list to the current list (used by `\unbox`).
    pub(crate) fn append_list(&mut self, list: Option<NodeId>) {
        let Some(mut last) = list else { return };
        while let Some(next) = self.nodes.link(last) {
            last = next;
        }
        match self.cur_list.tail {
            Some(tail) => self.nodes.set_link(tail, list),
            None => self.cur_list.head = list,
        }
        self.cur_list.tail = Some(last);
    }

    /// §644: `scan_box`.
    pub fn scan_box(&mut self, context: BoxContext) {
        loop {
            self.get_x_token();
            if self.done {
                return;
            }
            if self.cur_cmd != SPACER && self.cur_cmd != RELAX {
                break;
            }
        }
        if self.cur_cmd == MAKE_BOX {
            self.begin_box(context);
        } else if matches!(context, BoxContext::Leader { .. })
            && (self.cur_cmd == HRULE || self.cur_cmd == VRULE)
        {
            // §1054: `\leaders` may be followed directly by `\hrule` or
            // `\vrule`; a rule keeps its running dimensions (`null_flag`)
            // until output resolves them against the enclosing box.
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
        let (spec_code, spec_val) = self.box_specs.pop().unwrap_or((1, 0));
        let hbox = self.cur_list.mode == -HMODE;
        // tex.web §1058 reads `box_max_depth` *before* `unsave`, so a
        // local assignment inside the vbox applies to its own packaging.
        let max_depth = self.eqtb.dimen_par(BOX_MAX_DEPTH_CODE);
        self.unsave();
        let list = self.take_current_list();
        self.pop_nest();
        let mode = PackMode::from_spec_code(spec_code);
        let node = if hbox {
            self.hpack(list, spec_val, mode)
        } else {
            let b = self.vpack(list, spec_val, mode, max_depth);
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
                    self.append_box(n);
                }
            }
            BoxContext::Shifted { amount } => {
                if let Some(n) = node {
                    self.set_box_shift(n, amount);
                    self.append_box(n);
                }
            }
            BoxContext::Leader { kind } => {
                if let Some(n) = node {
                    self.finish_leader(n, kind);
                }
            }
            BoxContext::ShipOut => {
                // `tex.web` §box_end: a void box is a no-op, not a page and
                // not a dead-cycle reset.
                if let Some(n) = node {
                    self.ship_out_box(n, crate::pdf::ShipoutSource::Explicit);
                }
            }
        }
    }

    /// §1054 `<Append a new leader node that uses |cur_box|>`: the box or
    /// rule just built must be followed by the glue command matching the
    /// current mode.  The leader box is stored on exactly that glue node;
    /// a wrong command drops the box with TeX's diagnostic and reinserts
    /// the offending token (`back_error`).
    fn finish_leader(&mut self, leader_box: NodeId, kind: LeaderKind) {
        loop {
            self.get_x_token();
            if self.done {
                // `get_x_token` already issued TeX's emergency stop; there
                // is no token left to validate the glue command.
                self.nodes.flush_node_list(Some(leader_box));
                return;
            }
            if self.cur_cmd != SPACER && self.cur_cmd != RELAX {
                break;
            }
        }
        let abs_mode = self.mode.abs();
        let proper = (self.cur_cmd == HSKIP && abs_mode != VMODE)
            || (self.cur_cmd == VSKIP && abs_mode == VMODE);
        if proper {
            let glue = self.append_glue();
            if let Some(Node::Glue {
                subtype, leader, ..
            }) = self.nodes.get_mut(glue)
            {
                *subtype = kind.subtype();
                *leader = Some(leader_box);
            }
        } else {
            self.print_err("Leaders not followed by proper glue");
            self.help(&[
                "You should say `\\leaders <box or rule><hskip or vskip>'.",
                "I found the <box or rule>, but there's no suitable",
                "<hskip or vskip>, so I'm ignoring these leaders.",
            ]);
            self.back_error();
            self.nodes.flush_node_list(Some(leader_box));
        }
    }

    /// §1054: `\leaders`, `\cleaders` and `\xleaders` share the
    /// `leader_ship` command.  Chr code `a_leaders-1` is `\shipout`, which
    /// remains unregistered until the M3 backend exists; an M3 handler can
    /// take that branch without changing leaders construction or packing.
    pub fn leader_ship(&mut self) {
        let kind = match self.cur_chr {
            x if x == A_LEADERS as i32 => LeaderKind::Aligned,
            x if x == C_LEADERS as i32 => LeaderKind::Centered,
            x if x == X_LEADERS as i32 => LeaderKind::Expanded,
            x if x == crate::pdf::SHIP_OUT_CODE => {
                // `\shipout` is `leader_ship` with `a_leaders-1`
                // (`tex.web:20827`): scan the box into the shipout context.
                self.scan_box(BoxContext::ShipOut);
                return;
            }
            _ => {
                self.unimplemented_command();
                return;
            }
        };
        self.scan_box(BoxContext::Leader { kind });
    }

    /// §1075: append a finished box to the current list, inserting interline
    /// glue in vertical mode.
    fn append_box(&mut self, node: NodeId) {
        if self.mode.abs() == VMODE {
            self.append_to_vlist(node);
            // §1075: adjustment material collected by hpack is contributed
            // immediately after the box.  The box's `append_to_vlist` set
            // `tail` to the box, so `append_list` transfers ownership.
            if let Some(head) = self.adjust_head.take() {
                self.append_list(Some(head));
            }
            self.adjust_tail = None;
            self.adjust_active = false;
            // §1075 box_end: `if mode>0 then build_page`.
            if self.mode > 0 {
                self.build_page();
            }
        } else if self.mode.abs() == HMODE {
            self.cur_list.space_factor = 1000;
            self.tail_append(node);
        } else {
            // §1120: a box completed in math mode becomes an ord noad whose
            // nucleus is a sub_box.
            let n = self
                .nodes
                .alloc(crate::nodes::Node::Noad(crate::nodes::NoadNode {
                    nucleus: crate::nodes::MathField::SubBox(node),
                    ..crate::nodes::NoadNode::new(crate::nodes::ORD_NOAD)
                }));
            self.tail_append(n);
        }
    }

    /// §1074: `append_to_vlist` (§679): baseline-skip glue before `b`, then
    /// `b`, and record its depth as the new `prev_depth`.
    pub fn append_to_vlist(&mut self, b: NodeId) {
        let prev_depth = self.cur_list.prev_depth;
        if prev_depth > IGNORE_DEPTH {
            let height = match self.nodes.get(b) {
                Some(Node::HList(n)) | Some(Node::VList(n)) => n.height,
                Some(Node::Rule { height, .. }) => *height,
                _ => 0,
            };
            let d = self.eqtb.glue_par(BASELINE_SKIP_CODE).width - prev_depth - height;
            let glue = if d < self.eqtb.dimen_par(LINE_SKIP_LIMIT_CODE) {
                self.new_param_glue(LINE_SKIP_CODE)
            } else {
                let mut spec = self.eqtb.glue_par(BASELINE_SKIP_CODE);
                spec.width = d;
                // `new_skip_param` copies the parameter into a fresh spec,
                // so even an all-zero result is not `zero_glue`.
                spec.shared_zero = false;
                self.nodes.alloc(Node::Glue {
                    spec,
                    subtype: BASELINE_SKIP_CODE as u8 + 1,
                    leader: None,
                })
            };
            self.tail_append(glue);
        }
        self.tail_append(b);
        self.cur_list.prev_depth = match self.nodes.get(b) {
            Some(Node::HList(n)) | Some(Node::VList(n)) => n.depth,
            Some(Node::Rule { depth, .. }) => *depth,
            _ => 0,
        };
    }

    /// §1074: `new_param_glue`.
    pub(crate) fn new_param_glue(&mut self, code: usize) -> NodeId {
        let spec = self.eqtb.glue_par(code);
        self.nodes.alloc(Node::Glue {
            spec,
            subtype: code as u8 + 1,
            leader: None,
        })
    }

    /// §1075: store `box_context` as the box's shift amount.  Boxes and
    /// unset nodes carry a shift; rules never do.
    fn set_box_shift(&mut self, id: NodeId, amount: i32) {
        match self.nodes.get_mut(id) {
            Some(Node::HList(b)) | Some(Node::VList(b)) => b.shift = amount,
            Some(Node::Unset(u)) => u.shift = amount,
            _ => {}
        }
    }

    // ---------------------------------------------------------------
    // hpack / vpack (§649-679).
    // ---------------------------------------------------------------

    /// `last_stretch_order` of §668: the largest order with a nonzero total.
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

    /// Append one node to the adjustment list enabled by `adjust_tail`.
    fn append_to_adjust(&mut self, id: NodeId) {
        self.nodes.set_link(id, None);
        match self.adjust_tail {
            Some(tail) => {
                self.nodes.set_link(tail, Some(id));
                self.adjust_tail = Some(id);
            }
            None => {
                self.adjust_head = Some(id);
                self.adjust_tail = Some(id);
            }
        }
    }

    /// Append a whole (already linked) list to the adjustment list, as
    /// `\vadjust` material is transferred by §649.
    fn append_adjust_list(&mut self, list: Option<NodeId>) {
        let Some(mut last) = list else { return };
        while let Some(next) = self.nodes.link(last) {
            last = next;
        }
        match self.adjust_tail {
            Some(tail) => {
                self.nodes.set_link(tail, list);
                self.adjust_tail = Some(last);
            }
            None => {
                self.adjust_head = list;
                self.adjust_tail = Some(last);
            }
        }
    }

    /// §649: `hpack`.  Consumes `list` (its nodes are either linked into the
    /// result or moved to the adjustment list) and returns the new hlist.
    /// `w` is in scaled points; `last_badness` is left as TeX leaves it.
    pub fn hpack(&mut self, list: Option<NodeId>, w: i32, m: PackMode) -> NodeId {
        self.hpack_with_ratio(list, w, m, 0)
    }

    fn hpack_with_ratio(
        &mut self,
        list: Option<NodeId>,
        w: i32,
        m: PackMode,
        font_expand_ratio_in: i32,
    ) -> NodeId {
        self.last_badness = 0;
        let mut total_stretch = [0i32; 4];
        let mut total_shrink = [0i32; 4];
        let (mut h, mut d, mut x) = (0i32, 0i32, 0i32);
        let mut head = list;
        let mut prev: Option<NodeId> = None;
        let mut p = list;
        // pdfTeX `font_stretch`/`font_shrink`/`font_expand_ratio`/
        // `prev_char_p` (`pdftex.web:20924-20931`).
        let mut font_stretch = 0i32;
        let mut font_shrink = 0i32;
        let font_expand_ratio = font_expand_ratio_in;
        let mut substitution = (m == PackMode::SubstExFont)
            .then(|| FontSubstitution::new(font_expand_ratio, self.font_expand.cache_generation()));
        let mut prev_char_p: Option<NodeId> = None;
        while let Some(id) = p {
            let next = self.nodes.link(id);
            let Some(node) = self.nodes.get(id) else {
                prev = Some(id);
                p = next;
                continue;
            };
            // §649: ins/mark/adjust move to the adjustment list while one is
            // active; otherwise they are simply ignored for dimensions.
            if self.adjust_active {
                match node {
                    Node::Adjust(inner) => {
                        let inner = *inner;
                        match prev {
                            Some(q) => self.nodes.set_link(q, next),
                            None => head = next,
                        }
                        self.append_adjust_list(inner);
                        self.nodes.free_node(id);
                        p = next;
                        continue;
                    }
                    Node::Ins { .. } | Node::Mark { .. } => {
                        match prev {
                            Some(q) => self.nodes.set_link(q, next),
                            None => head = next,
                        }
                        self.append_to_adjust(id);
                        p = next;
                        continue;
                    }
                    _ => {}
                }
            }
            match *node {
                Node::Char {
                    mut font,
                    character,
                } => {
                    if let Some(substitution) = &mut substitution {
                        prev_char_p = Some(id);
                        let variant = substitution.resolve(self, font, character);
                        if variant != font {
                            if let Some(Node::Char {
                                font: node_font, ..
                            }) = self.nodes.get_mut(id)
                            {
                                *node_font = variant;
                            }
                            font = variant;
                        }
                    }
                    let metrics = self.font(font);
                    let width = metrics.char_width(character);
                    if m == PackMode::CalExpandRatio {
                        prev_char_p = Some(id);
                        let (stretch, shrink) = self.char_expansion(font, character, width);
                        font_stretch += stretch;
                        font_shrink += shrink;
                    }
                    x += width;
                    h = h.max(metrics.char_height(character));
                    d = d.max(metrics.char_depth(character));
                }
                Node::HList(b) | Node::VList(b) => {
                    x += b.width;
                    h = h.max(b.height - b.shift);
                    d = d.max(b.depth + b.shift);
                }
                Node::Unset(ref u) => {
                    x += u.width;
                    h = h.max(u.height);
                    d = d.max(u.depth);
                }
                Node::Rule {
                    width,
                    height,
                    depth,
                } => {
                    x += width;
                    h = h.max(height);
                    d = d.max(depth);
                }
                Node::Glue {
                    spec,
                    subtype,
                    leader,
                } => {
                    x += spec.width;
                    total_stretch[(spec.stretch_order as usize).min(3)] += spec.stretch;
                    total_shrink[(spec.shrink_order as usize).min(3)] += spec.shrink;
                    if subtype >= A_LEADERS {
                        if let Some(l) = leader {
                            if let Some((lh, ld)) = self.node_box_dims(l) {
                                h = h.max(lh);
                                d = d.max(ld);
                            }
                        }
                    }
                }
                Node::Kern { width, subtype } => {
                    if matches!(m, PackMode::CalExpandRatio | PackMode::SubstExFont)
                        && subtype == NORMAL
                    {
                        if m == PackMode::CalExpandRatio {
                            font_stretch += self.kern_stretch(prev_char_p, id);
                            font_shrink += self.kern_shrink(prev_char_p, id);
                        } else if font_expand_ratio != 0 {
                            let k = if font_expand_ratio > 0 {
                                self.kern_stretch(prev_char_p, id)
                            } else {
                                self.kern_shrink(prev_char_p, id)
                            };
                            if k != 0 {
                                if let Some(next) = next {
                                    let left = match prev_char_p.and_then(|p| self.nodes.get(p)) {
                                        Some(Node::Char { font, character }) => {
                                            Some((*font, *character))
                                        }
                                        Some(Node::Ligature {
                                            font, character, ..
                                        }) => Some((*font, *character)),
                                        _ => None,
                                    };
                                    let right = match self.nodes.get(next) {
                                        Some(Node::Char { character, .. }) => Some(*character),
                                        Some(Node::Ligature { character, .. }) => Some(*character),
                                        _ => None,
                                    };
                                    if let (Some((font, lc)), Some(rc)) = (left, right) {
                                        let new_width = self.font(font).get_kern(lc, rc);
                                        if let Some(Node::Kern { width, .. }) =
                                            self.nodes.get_mut(id)
                                        {
                                            *width = new_width;
                                        }
                                    }
                                }
                            }
                        }
                        let width = match self.nodes.get(id) {
                            Some(Node::Kern { width, .. }) => *width,
                            _ => width,
                        };
                        x += width;
                    } else {
                        x += width;
                    }
                }
                Node::MarginKern {
                    width,
                    font,
                    character,
                    side,
                } => match m {
                    PackMode::CalExpandRatio => {
                        let stretch_font = self.subst_font_for(font, character, 1000);
                        if stretch_font != font {
                            font_stretch +=
                                -width - self.font_char_pw(stretch_font, character, side);
                        }
                        let shrink_font = self.subst_font_for(font, character, -1000);
                        if shrink_font != font {
                            font_shrink += -width - self.font_char_pw(shrink_font, character, side);
                        }
                        x += width;
                    }
                    PackMode::SubstExFont => {
                        let new_font = substitution
                            .as_mut()
                            .unwrap()
                            .resolve(self, font, character);
                        let new_width = -self.font_char_pw(new_font, character, side);
                        if let Some(Node::MarginKern { width, font, .. }) = self.nodes.get_mut(id) {
                            *font = new_font;
                            *width = new_width;
                        }
                        x += new_width;
                    }
                    _ => x += width,
                },
                Node::Math { width, .. } => x += width,
                Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXform {
                    width,
                    height,
                    depth,
                    ..
                }))
                | Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXimage {
                    width,
                    height,
                    depth,
                    ..
                })) => {
                    // source words 1..3 (`mem[p+1..p+3]`) are the box
                    // dimensions TeX's hpack sees for a pdfrefxform whatsit.
                    x += width;
                    h = h.max(height);
                    d = d.max(depth);
                }
                Node::Ligature {
                    font, character, ..
                } => {
                    if let Some(substitution) = &mut substitution {
                        prev_char_p = Some(id);
                        self.do_subst_font(id, substitution);
                    }
                    let (font, character) = match self.nodes.get(id) {
                        Some(Node::Ligature {
                            font, character, ..
                        }) => (*font, *character),
                        _ => (font, character),
                    };
                    let metrics = self.font(font);
                    let width = metrics.char_width(character);
                    if m == PackMode::CalExpandRatio {
                        prev_char_p = Some(id);
                        let (stretch, shrink) = self.char_expansion(font, character, width);
                        font_stretch += stretch;
                        font_shrink += shrink;
                    }
                    x += width;
                    h = h.max(metrics.char_height(character));
                    d = d.max(metrics.char_depth(character));
                }
                Node::Disc { .. } => {
                    if let Some(substitution) = &mut substitution {
                        self.do_subst_font(id, substitution);
                    }
                }
                _ => {}
            }
            prev = Some(id);
            p = next;
        }
        if m == PackMode::CalExpandRatio {
            // `pdftex.web:21151-21170` and `21218-21237`: when the line's
            // excess is handled by normal-order glue, the whole excess is
            // assigned to font expansion.  Both branches `return` before
            // assigning `glue_order`/`glue_sign`/`glue_set`, so that first
            // box keeps its zero initialisation (normal order/sign, zero
            // ratio).  If the integer ratio is non-zero the first box is
            // freed and re-packed with the substituted fonts; otherwise it
            // is used as-is, with natural glue.  Do not compute a glue set
            // for this first box: pdfTeX returns before its diagnostics too.
            let excess = w - x;
            let capacity = if excess > 0 {
                if Self::stretch_order(&total_stretch) == NORMAL {
                    font_stretch
                } else {
                    0
                }
            } else if excess < 0 {
                if Self::stretch_order(&total_shrink) == NORMAL {
                    font_shrink
                } else {
                    0
                }
            } else {
                0
            };
            if capacity > 0 {
                let ratio = crate::pdf::content::divide_scaled(excess, capacity, 3).0;
                if ratio != 0 {
                    let ratio = ratio.clamp(-1000, 1000);
                    // The first pass may have transferred leading adjustment
                    // nodes; source re-packs `list_ptr(r)`, i.e. the updated
                    // head.
                    return self.hpack_with_ratio(head, w, PackMode::SubstExFont, ratio);
                }
                let mut b = BoxNode::empty(w);
                b.height = h;
                b.depth = d;
                b.list = head;
                return self.nodes.alloc(Node::HList(b));
            }
        }
        let mut b = BoxNode::empty(0);
        b.height = h;
        b.depth = d;
        b.width = if m == PackMode::Additional { x + w } else { w };
        let excess = b.width - x;
        let glue = if excess > 0 {
            let order = Self::stretch_order(&total_stretch);
            let total = total_stretch[order as usize];
            if total != 0 {
                (STRETCHING, order, excess as f64 / total as f64)
            } else {
                (NORMAL, order, 0.0)
            }
        } else if excess < 0 {
            let order = Self::stretch_order(&total_shrink);
            let total = total_shrink[order as usize];
            if total != 0 {
                (SHRINKING, order, (-excess) as f64 / total as f64)
            } else {
                (NORMAL, order, 0.0)
            }
        } else {
            (NORMAL, 0, 0.0)
        };
        b.glue_sign = glue.0;
        b.glue_order = glue.1;
        b.glue_set = glue.2;
        let underfull = excess > 0 && glue.1 == 0 && head.is_some();
        let needed = -excess;
        let overage = if excess < 0 {
            needed - total_shrink[0]
        } else {
            0
        };
        let overfull = excess < 0 && overage > 0 && glue.1 == 0 && head.is_some();
        let hfuzz = self.eqtb.dimen_par(HFUZZ_CODE);
        let hbadness = self.eqtb.int_par(HBADNESS_CODE);
        if underfull {
            self.last_badness = crate::arith::badness(excess, total_stretch[0]);
        } else if overfull {
            self.last_badness = 1_000_000;
            b.glue_set = 1.0;
            if overage > hfuzz || hbadness < 100 {
                let rule = self.eqtb.dimen_par(OVERFULL_RULE_CODE);
                if rule > 0 && overage > hfuzz {
                    let new_rule = self.nodes.alloc(Node::Rule {
                        width: rule,
                        height: NULL_FLAG,
                        depth: NULL_FLAG,
                    });
                    let mut tail = head.expect("overfull rules need a list");
                    while let Some(next) = self.nodes.link(tail) {
                        tail = next;
                    }
                    self.nodes.set_link(tail, Some(new_rule));
                }
            }
        } else if excess < 0 && glue.1 == 0 && head.is_some() {
            self.last_badness = crate::arith::badness(needed, total_shrink[0]);
        }
        b.list = head;
        let id = self.nodes.alloc(Node::HList(b));
        if underfull {
            if self.last_badness > hbadness {
                self.print_ln();
                self.print_nl(if self.last_badness > 100 {
                    "Underfull"
                } else {
                    "Loose"
                });
                self.print_str(" \\hbox (badness ");
                self.print_int(self.last_badness);
                self.finish_pack_message(id, true);
            }
        } else if overfull {
            if overage > hfuzz || hbadness < 100 {
                self.print_ln();
                self.print_nl("Overfull \\hbox (");
                self.print_scaled(overage);
                self.print_str("pt too wide");
                self.finish_pack_message(id, true);
            }
        } else if excess < 0 && glue.1 == 0 && head.is_some() {
            if self.last_badness > hbadness {
                self.print_ln();
                self.print_nl("Tight \\hbox (badness ");
                self.print_int(self.last_badness);
                self.finish_pack_message(id, true);
            }
        }
        id
    }

    /// §668: `vpackage`.  `l` is the maximum depth (`\boxmaxdepth` for
    /// `\vbox`, `\splitmaxdepth` for `\vsplit`).
    pub fn vpack(&mut self, list: Option<NodeId>, h: i32, m: PackMode, max_depth: i32) -> NodeId {
        self.last_badness = 0;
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
                    x += d;
                    d = 0;
                    x += spec.width;
                    total_stretch[(spec.stretch_order as usize).min(3)] += spec.stretch;
                    total_shrink[(spec.shrink_order as usize).min(3)] += spec.shrink;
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
                Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXform {
                    width,
                    height,
                    depth,
                    ..
                })))
                | Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXimage {
                    width,
                    height,
                    depth,
                    ..
                }))) => {
                    x += d + *height;
                    d = *depth;
                    w = w.max(*width);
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
        b.height = if m == PackMode::Additional { x + h } else { h };
        let excess = b.height - x;
        let glue = if excess > 0 {
            let order = Self::stretch_order(&total_stretch);
            let total = total_stretch[order as usize];
            if total != 0 {
                (STRETCHING, order, excess as f64 / total as f64)
            } else {
                (NORMAL, order, 0.0)
            }
        } else if excess < 0 {
            let order = Self::stretch_order(&total_shrink);
            let total = total_shrink[order as usize];
            if total != 0 {
                (SHRINKING, order, (-excess) as f64 / total as f64)
            } else {
                (NORMAL, order, 0.0)
            }
        } else {
            (NORMAL, 0, 0.0)
        };
        b.glue_sign = glue.0;
        b.glue_order = glue.1;
        b.glue_set = glue.2;
        let underfull = excess > 0 && glue.1 == 0 && list.is_some();
        let needed = -excess;
        let overage = if excess < 0 {
            needed - total_shrink[0]
        } else {
            0
        };
        let overfull = excess < 0 && overage > 0 && glue.1 == 0 && list.is_some();
        let vfuzz = self.eqtb.dimen_par(VFUZZ_CODE);
        let vbadness = self.eqtb.int_par(VBADNESS_CODE);
        if underfull {
            self.last_badness = crate::arith::badness(excess, total_stretch[0]);
        } else if overfull {
            self.last_badness = 1_000_000;
            b.glue_set = 1.0;
        } else if excess < 0 && glue.1 == 0 && list.is_some() {
            self.last_badness = crate::arith::badness(needed, total_shrink[0]);
        }
        b.list = list;
        let id = self.nodes.alloc(Node::VList(b));
        if underfull {
            if self.last_badness > vbadness {
                self.print_ln();
                self.print_nl(if self.last_badness > 100 {
                    "Underfull"
                } else {
                    "Loose"
                });
                self.print_str(" \\vbox (badness ");
                self.print_int(self.last_badness);
                self.finish_pack_message(id, false);
            }
        } else if overfull {
            if overage > vfuzz || vbadness < 100 {
                self.print_ln();
                self.print_nl("Overfull \\vbox (");
                self.print_scaled(overage);
                self.print_str("pt too high");
                self.finish_pack_message(id, false);
            }
        } else if excess < 0 && glue.1 == 0 && list.is_some() {
            if self.last_badness > vbadness {
                self.print_ln();
                self.print_nl("Tight \\vbox (badness ");
                self.print_int(self.last_badness);
                self.finish_pack_message(id, false);
            }
        }
        id
    }

    /// `common_ending` of §649/§668: finish the `) ...` part of an
    /// over/underfull message, then show the offending box in a diagnostic.
    /// An hbox additionally shows its `short_display`; vbox diagnostics do
    /// not (tex.web §668; vboxes are always alignment-packed when
    /// `pack_begin_line` is nonzero).
    fn finish_pack_message(&mut self, id: NodeId, horizontal: bool) {
        if self.output_active {
            self.print_str(") has occurred while \\output is active");
        } else if self.pack_begin_line != 0 {
            if horizontal && self.pack_begin_line > 0 {
                self.print_str(") in paragraph at lines ");
            } else {
                self.print_str(") in alignment at lines ");
            }
            self.print_int(self.pack_begin_line.abs());
            self.print_str("--");
            self.print_int(self.current_line());
        } else {
            self.print_str(") detected at line ");
            self.print_int(self.current_line());
        }
        self.print_ln();
        if horizontal {
            let list = match self.nodes.get(id) {
                Some(Node::HList(b)) | Some(Node::VList(b)) => b.list,
                _ => None,
            };
            self.font_in_short_display = FontId::NULL;
            self.short_display(list);
            self.print_ln();
        }
        self.begin_diagnostic();
        self.show_box(id);
        self.end_diagnostic(true);
    }

    // ---------------------------------------------------------------
    // Breaking vertical lists (§976-§982).
    // ---------------------------------------------------------------

    /// §974: `prune_page_top`.  Delete glue/kern/penalty before the first
    /// box or rule, inserting fresh `\splittopskip` glue (reduced by the
    /// first box's height) before that box.  `split_top` is saved/restored
    /// from `\splittopskip` by `\vsplit`, or taken from the insertion node
    /// by `fire_up` (tex.web §1028).
    pub(crate) fn prune_page_top(
        &mut self,
        p: Option<NodeId>,
        split_top: GlueSpec,
    ) -> Option<NodeId> {
        let mut head = p;
        let mut prev: Option<NodeId> = None;
        let mut cur = p;
        while let Some(id) = cur {
            let next = self.nodes.link(id);
            match self.nodes.get(id) {
                Some(Node::HList(b)) | Some(Node::VList(b)) => {
                    let height = b.height;
                    let mut spec = split_top;
                    spec.width = if spec.width > height {
                        spec.width - height
                    } else {
                        0
                    };
                    // §974 `new_skip_param` produces a fresh specification.
                    spec.shared_zero = false;
                    let glue = self.nodes.alloc(Node::Glue {
                        spec,
                        subtype: SPLIT_TOP_SKIP_CODE as u8 + 1,
                        leader: None,
                    });
                    self.nodes.set_link(glue, Some(id));
                    match prev {
                        Some(q) => self.nodes.set_link(q, Some(glue)),
                        None => head = Some(glue),
                    }
                    return head;
                }
                Some(Node::Rule { height, .. }) => {
                    let height = *height;
                    let mut spec = split_top;
                    spec.width = if spec.width > height {
                        spec.width - height
                    } else {
                        0
                    };
                    // §974 `new_skip_param` produces a fresh specification.
                    spec.shared_zero = false;
                    let glue = self.nodes.alloc(Node::Glue {
                        spec,
                        subtype: SPLIT_TOP_SKIP_CODE as u8 + 1,
                        leader: None,
                    });
                    self.nodes.set_link(glue, Some(id));
                    match prev {
                        Some(q) => self.nodes.set_link(q, Some(glue)),
                        None => head = Some(glue),
                    }
                    return head;
                }
                Some(Node::Whatsit(_)) | Some(Node::Mark { .. }) | Some(Node::Ins { .. }) => {
                    prev = Some(id);
                    cur = next;
                }
                Some(Node::Glue { .. }) | Some(Node::Kern { .. }) | Some(Node::Penalty { .. }) => {
                    match prev {
                        Some(q) => self.nodes.set_link(q, next),
                        None => head = next,
                    }
                    self.nodes.set_link(id, None);
                    self.nodes.flush_node_list(Some(id));
                    cur = next;
                }
                _ => {
                    prev = Some(id);
                    cur = next;
                }
            }
        }
        head
    }

    /// §975 `precedes_break`: a glue node is a legal breakpoint only when
    /// the preceding node's type is below `math_node` in tex.web's node-type
    /// order (box, rule, insertion, mark, adjustment, ligature,
    /// discretionary, whatsit).  Character nodes have a type above that
    /// range and never precede a break.
    pub(crate) fn precedes_break(&self, node: Option<NodeId>) -> bool {
        let Some(node) = node.and_then(|id| self.nodes.get(id)) else {
            return false;
        };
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

    /// §975: `vert_break`.  Finds the best initial segment of `p` whose
    /// height is `h` (with maximum depth `d`), returning that break point and
    /// `best_height_plus_depth` for `fire_up`'s insertion splitting.
    pub(crate) fn vert_break(
        &mut self,
        p: Option<NodeId>,
        h: i32,
        d: i32,
    ) -> (Option<NodeId>, i32) {
        const INF_PENALTY: i32 = 10_000;
        const EJECT_PENALTY: i32 = -10_000;
        const AWFUL_BAD: i32 = 0x3fff_ffff;
        const DEPLORABLE: i32 = 100_000;
        let mut prev_p = p;
        let mut least_cost = AWFUL_BAD;
        let mut active = [0i32; 7];
        let (mut cur_height, mut prev_dp) = (0i32, 0i32);
        let mut best_place = None;
        let mut best_height_plus_depth = 0;
        let mut cur = p;
        loop {
            let mut pi = INF_PENALTY;
            let mut pending_glue: Option<GlueSpec> = None;
            let mut pending_kern: Option<i32> = None;
            if cur.is_none() {
                pi = EJECT_PENALTY;
            }
            if let Some(id) = cur {
                match self.nodes.get(id) {
                    Some(Node::HList(b)) | Some(Node::VList(b)) => {
                        let (bh, bd) = (b.height, b.depth);
                        cur_height += prev_dp + bh;
                        prev_dp = bd;
                        if prev_dp > d {
                            cur_height += prev_dp - d;
                            prev_dp = d;
                        }
                        prev_p = cur;
                        cur = self.nodes.link(id);
                        continue;
                    }
                    Some(Node::Rule { height, depth, .. }) => {
                        let (height, depth) = (*height, *depth);
                        cur_height += prev_dp + height;
                        prev_dp = depth;
                        if prev_dp > d {
                            cur_height += prev_dp - d;
                            prev_dp = d;
                        }
                        prev_p = cur;
                        cur = self.nodes.link(id);
                        continue;
                    }
                    Some(Node::Whatsit(_)) | Some(Node::Mark { .. }) | Some(Node::Ins { .. }) => {
                        if prev_dp > d {
                            cur_height += prev_dp - d;
                            prev_dp = d;
                        }
                        prev_p = cur;
                        cur = self.nodes.link(id);
                        continue;
                    }
                    Some(Node::Glue { spec, .. }) => {
                        let spec = *spec;
                        if self.precedes_break(prev_p) {
                            pi = 0;
                        }
                        pending_glue = Some(spec);
                    }
                    Some(Node::Kern { width, .. }) => {
                        let width = *width;
                        let break_follows = matches!(
                            self.nodes.link(id).and_then(|q| self.nodes.get(q)),
                            Some(Node::Glue { .. })
                        );
                        if !break_follows {
                            cur_height += prev_dp + width;
                            prev_dp = 0;
                            if prev_dp > d {
                                cur_height += prev_dp - d;
                                prev_dp = d;
                            }
                            prev_p = cur;
                            cur = self.nodes.link(id);
                            continue;
                        }
                        pi = 0;
                        pending_kern = Some(width);
                    }
                    Some(Node::Penalty { penalty }) => pi = *penalty,
                    _ => {
                        if prev_dp > d {
                            cur_height += prev_dp - d;
                            prev_dp = d;
                        }
                        prev_p = cur;
                        cur = self.nodes.link(id);
                        continue;
                    }
                }
            }
            if pi < INF_PENALTY {
                let badness = if cur_height < h {
                    if active[3] != 0 || active[4] != 0 || active[5] != 0 {
                        0
                    } else {
                        crate::arith::badness(h - cur_height, active[2])
                    }
                } else if cur_height - h > active[6] {
                    AWFUL_BAD
                } else {
                    crate::arith::badness(cur_height - h, active[6])
                };
                let mut b = badness;
                if b < AWFUL_BAD {
                    if pi <= EJECT_PENALTY {
                        b = pi;
                    } else if b < INF_PENALTY {
                        b += pi;
                    } else {
                        b = DEPLORABLE;
                    }
                }
                if b <= least_cost {
                    best_place = cur;
                    best_height_plus_depth = cur_height;
                    least_cost = b;
                }
                if b == AWFUL_BAD || pi <= EJECT_PENALTY {
                    return (best_place, best_height_plus_depth);
                }
            }
            if let Some(mut spec) = pending_glue {
                // §975: a breakpoint may return without inspecting this glue.
                // Repair shrinkage only when continuing past the breakpoint.
                if spec.shrink != 0 && spec.shrink_order != 0 {
                    self.print_err("Infinite glue shrinkage found in box being split");
                    self.help(&[
                        "The box you are \\vsplitting contains some infinitely",
                        "shrinkable glue, e.g., `\\vss' or `\\vskip 0pt minus 1fil'.",
                        "Such glue doesn't belong there; but you can safely proceed,",
                        "since the offensive shrinkability has been made finite.",
                    ]);
                    self.error();
                    spec.shrink_order = 0;
                    if let Some(Node::Glue { spec: stored, .. }) =
                        cur.and_then(|id| self.nodes.get_mut(id))
                    {
                        *stored = spec;
                    }
                }
                active[2 + spec.stretch_order as usize] += spec.stretch;
                active[6] += spec.shrink;
                cur_height += prev_dp + spec.width;
                prev_dp = 0;
            } else if let Some(width) = pending_kern {
                cur_height += prev_dp + width;
                prev_dp = 0;
            }
            if prev_dp > d {
                cur_height += prev_dp - d;
                prev_dp = d;
            }
            prev_p = cur;
            cur = cur.and_then(|id| self.nodes.link(id));
        }
    }

    /// §976: `vsplit`.  Splits the best initial segment of height `h` off
    /// box register `n`, replaces the register by the pruned remainder and
    /// returns the split-off box (or `None` for a void/incompatible box).
    pub fn vsplit(&mut self, n: u16, h: i32) -> Option<NodeId> {
        self.split_first_mark = None;
        self.split_bot_mark = None;
        self.vsplit_init_marks();
        let v = self.eqtb.box_regs.get(n)?;
        if !matches!(self.nodes.get(v), Some(Node::VList(_))) {
            self.print_err("");
            self.print_esc("vsplit");
            self.print_str(" needs a ");
            self.print_esc("vbox");
            self.help(&[
                "The box you are trying to split is an \\hbox.",
                "I can't split such a box, so I'll leave it alone.",
            ]);
            self.error();
            return None;
        }
        let list = self.nodes.detach_box_list(v);
        let max_depth = self.eqtb.dimen_par(SPLIT_MAX_DEPTH_CODE);
        let split_top = self.eqtb.glue_par(SPLIT_TOP_SKIP_CODE);
        let q = self.vert_break(list, h, max_depth).0;
        let mut first_segment = list;
        if list == q {
            first_segment = None;
        } else if let Some(mut p) = list {
            loop {
                if let Some(Node::Mark { class, tokens }) = self.nodes.get(p) {
                    let class = *class;
                    let tokens = tokens.clone();
                    if class == 0 {
                        if self.split_first_mark.is_none() {
                            self.split_first_mark = Some(tokens.clone());
                            self.split_bot_mark = Some(tokens);
                        } else {
                            self.split_bot_mark = Some(tokens);
                        }
                    } else {
                        self.update_vsplit_mark_class(class, tokens);
                    }
                }
                let next = self.nodes.link(p);
                if next == q {
                    self.nodes.set_link(p, None);
                    break;
                }
                match next {
                    Some(node) => p = node,
                    None => break,
                }
            }
        }
        let remainder = self.prune_page_top(q, split_top);
        self.nodes.free_node(v);
        if let Some(remainder) = remainder {
            let new_box = self.vpack(Some(remainder), 0, PackMode::Additional, MAX_DIMEN);
            self.eqtb.replace_box_reg(n, Some(new_box));
        } else {
            self.eqtb.replace_box_reg(n, None);
        }
        Some(self.vpack(first_segment, h, PackMode::Exactly, max_depth))
    }

    fn node_box_dims(&self, id: NodeId) -> Option<(i32, i32)> {
        match self.nodes.get(id)? {
            Node::HList(b) | Node::VList(b) => Some((b.height, b.depth)),
            Node::Rule { height, depth, .. } => Some((*height, *depth)),
            _ => None,
        }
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

    /// §1032: `append_normal_space`.  A nonzero `\spaceskip` bypasses the
    /// font entirely.  Otherwise use the current font's cached space,
    /// stretch and shrink specification: pdfTeX fills `font_glue[cur_font]`
    /// lazily from `param_base` and reuses it until a 2..=4 write through
    /// that exact font clears the entry (`pdftex.web:29102-29109`).
    pub fn interword_space(&mut self) -> GlueSpec {
        let skip = self.eqtb.glue_par(SPACE_SKIP_CODE);
        if skip != GlueSpec::default() {
            return skip;
        }
        let f = self.eqtb.cur_font();
        self.interword_font_glue(f)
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
                            self.print_font_identifier(font);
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
                | Some(Node::Mark { .. })
                | Some(Node::Adjust(_))
                | Some(Node::Unset(_)) => self.print_str("[]"),
                Some(Node::Rule { .. }) => self.print_char(b'|' as i32),
                Some(Node::Glue { spec, .. }) => {
                    // §173: `if glue_ptr(p)<>zero_glue`.  The value model
                    // records TeX's pointer identity so an explicit
                    // `\hskip 0pt` (fresh spec) still prints, while a glue
                    // register holding `zero_glue` does not.
                    if !spec.shared_zero {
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
            self.print_font_identifier(font);
            self.print_char(b' ' as i32);
            self.print_byte_public(character as i32);
        }
    }

    fn print_rule_dimen(&mut self, d: i32) {
        if d == NULL_FLAG {
            self.print_char(b'*' as i32);
        } else {
            self.print_scaled(d);
        }
    }

    /// §173/§198: `print_style`.
    fn print_style(&mut self, style: u8) {
        self.print_esc(match style / 2 {
            0 => "displaystyle",
            1 => "textstyle",
            2 => "scriptstyle",
            _ => "scriptscriptstyle",
        });
    }

    /// §198: `print_fam_and_char`.
    fn print_fam_and_char(&mut self, fam: u8, character: u8) {
        self.print_esc("fam");
        self.print_int(fam as i32);
        self.print_char(b' ' as i32);
        self.print_char(character as i32);
    }

    /// §198: `print_delimiter` (24-bit hex, as TeX prints it).
    fn print_delimiter(&mut self, d: &Delimiter) {
        let a = ((d.small_fam as i32) * 256 + d.small_char as i32) * 0x1000
            + (d.large_fam as i32) * 256
            + d.large_char as i32;
        if a < 0 {
            self.print_int(a);
        } else {
            self.print_hex(a);
        }
    }

    fn print_subsidiary_data(&mut self, field: &MathField, c: u8) {
        if self.display_prefix.len() as i32 >= self.depth_threshold {
            if !field.is_empty() {
                self.print_str(" []");
            }
            return;
        }
        self.display_prefix.push(c);
        match field {
            MathField::Empty => {}
            MathField::MathChar { fam, character } | MathField::MathTextChar { fam, character } => {
                self.print_ln();
                let prefix = self.display_prefix.clone();
                self.print_bytes(&prefix);
                self.print_fam_and_char(*fam, *character);
            }
            MathField::SubBox(id) => self.show_node_list(Some(*id)),
            MathField::SubMlist(None) => {
                self.print_ln();
                let prefix = self.display_prefix.clone();
                self.print_bytes(&prefix);
                self.print_str("{}");
            }
            MathField::SubMlist(list) => self.show_node_list(*list),
        }
        self.display_prefix.pop();
    }

    /// §198: display a noad exactly as `show_node_list` does.
    fn show_noad(&mut self, n: &NoadNode) {
        match n.kind {
            ORD_NOAD => self.print_esc("mathord"),
            OP_NOAD => self.print_esc("mathop"),
            BIN_NOAD => self.print_esc("mathbin"),
            REL_NOAD => self.print_esc("mathrel"),
            OPEN_NOAD => self.print_esc("mathopen"),
            CLOSE_NOAD => self.print_esc("mathclose"),
            PUNCT_NOAD => self.print_esc("mathpunct"),
            INNER_NOAD => self.print_esc("mathinner"),
            OVER_NOAD => self.print_esc("overline"),
            UNDER_NOAD => self.print_esc("underline"),
            VCENTER_NOAD => self.print_esc("vcenter"),
            RADICAL_NOAD => {
                self.print_esc("radical");
                self.print_delimiter(&n.left_delimiter);
            }
            ACCENT_NOAD => {
                self.print_esc("accent");
                if let MathField::MathChar { fam, character } = n.accent {
                    self.print_fam_and_char(fam, character);
                }
            }
            LEFT_NOAD => {
                self.print_esc("left");
                self.print_delimiter(&n.left_delimiter);
            }
            RIGHT_NOAD => {
                if n.subtype == MIDDLE_NOAD {
                    self.print_esc("middle");
                } else {
                    self.print_esc("right");
                }
                self.print_delimiter(&n.left_delimiter);
            }
            _ => {
                self.print_esc("fraction, thickness ");
                if n.thickness == DEFAULT_CODE {
                    self.print_str("= default");
                } else {
                    self.print_scaled(n.thickness);
                }
                if n.left_delimiter != Delimiter::default() {
                    self.print_str(", left-delimiter ");
                    self.print_delimiter(&n.left_delimiter);
                }
                if n.right_delimiter != Delimiter::default() {
                    self.print_str(", right-delimiter ");
                    self.print_delimiter(&n.right_delimiter);
                }
                self.print_subsidiary_data(&n.nucleus, b'\\');
                self.print_subsidiary_data(&n.subscr, b'/');
                return;
            }
        }
        if n.kind < LEFT_NOAD && n.subtype != NOAD_NORMAL {
            self.print_esc(if n.subtype == NOAD_LIMITS {
                "limits"
            } else {
                "nolimits"
            });
        }
        if n.kind < LEFT_NOAD {
            self.print_subsidiary_data(&n.nucleus, b'.');
        }
        self.print_subsidiary_data(&n.supscr, b'^');
        self.print_subsidiary_data(&n.subscr, b'_');
    }

    pub(crate) fn print_mark_text(&mut self, tokens: &TokenList) {
        self.print_char(b'{' as i32);
        let list = tokens.as_slice().to_vec();
        self.show_token_list(&list, 0, None, self.max_print_line - 10);
        self.print_char(b'}' as i32);
    }

    /// `@<Display <rule spec> for whatsit node created by \pdfTeX@>`
    /// (`pdftex.web:35541`).
    fn print_pdf_rule_spec(&mut self, width: i32, height: i32, depth: i32) {
        self.print_char(b'(' as i32);
        self.print_rule_dimen(height);
        self.print_char(b'+' as i32);
        self.print_rule_dimen(depth);
        self.print_char(b')' as i32);
        self.print_char(b'x' as i32);
        self.print_rule_dimen(width);
    }

    fn print_dest_type(&mut self, dest_type: crate::pdf::link::PdfDestType) {
        use crate::pdf::link::PdfDestType;
        self.print_str(match dest_type {
            PdfDestType::Xyz => "xyz",
            PdfDestType::Fit => "fit",
            PdfDestType::FitH => "fith",
            PdfDestType::FitV => "fitv",
            PdfDestType::FitB => "fitb",
            PdfDestType::FitBH => "fitbh",
            PdfDestType::FitBV => "fitbv",
            PdfDestType::FitR => "fitr",
        });
    }

    /// `print_cmd_chr` for a start-link action (`pdftex.web:35660-35704`).
    fn print_action(&mut self, action: &crate::pdf::link::PdfAction) {
        use crate::pdf::link::{PdfAction, PdfActionKind};
        let PdfAction { file, kind, .. } = action;
        self.print_str(" action");
        match kind {
            PdfActionKind::User { tokens } => {
                self.print_str(" user");
                self.print_mark_text(tokens);
            }
            _ => {
                if let Some(file) = file {
                    self.print_str(" file");
                    self.print_mark_text(file);
                }
                match kind {
                    PdfActionKind::Goto { named, num } => match named {
                        Some(named) => {
                            self.print_str(" goto name");
                            self.print_mark_text(named);
                        }
                        None => {
                            self.print_str(" goto num");
                            self.print_int(num.unwrap_or(0));
                        }
                    },
                    PdfActionKind::Page { page, tokens } => {
                        self.print_str(" page");
                        self.print_int(*page);
                        self.print_mark_text(tokens);
                    }
                    PdfActionKind::Thread { named, num } => match named {
                        Some(named) => {
                            self.print_str(" thread name");
                            self.print_mark_text(named);
                        }
                        None => {
                            self.print_str(" thread num");
                            self.print_int(num.unwrap_or(0));
                        }
                    },
                    PdfActionKind::User { .. } => unreachable!("handled above"),
                }
            }
        }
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
                if b.subtype == DLIST {
                    self.print_str(", display");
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
            Node::Span { .. } => {
                // Span nodes exist only in the alignrecord preamble and are
                // never part of a user-visible box list.
                self.print_str("[]");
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
            Node::Mark { class, tokens } => {
                self.print_esc("mark");
                if class != 0 {
                    self.print_char(b's' as i32);
                    self.print_int(class as i32);
                }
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
            Node::Noad(n) => self.show_noad(&n),
            Node::Style { subtype } => self.print_style(subtype),
            Node::Choice {
                display,
                text,
                script,
                script_script,
            } => {
                self.print_esc("mathchoice");
                for (c, list) in [
                    (b'D', display),
                    (b'T', text),
                    (b'S', script),
                    (b's', script_script),
                ] {
                    self.display_prefix.push(c);
                    self.show_node_list(list);
                    self.display_prefix.pop();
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
            Node::MarginKern { width, side, .. } => {
                // pdftex.web:4302-4310: `\kern<width> (left|right margin)`.
                self.print_esc("kern");
                self.print_scaled(width);
                self.print_str(match side {
                    MarginSide::Left => " (left margin)",
                    MarginSide::Right => " (right margin)",
                });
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
            Whatsit::Special { late, tokens } => {
                self.print_esc("special");
                if *late {
                    self.print_str(" shipout");
                }
                let list = tokens.as_slice().to_vec();
                self.print_char(b'{' as i32);
                self.show_token_list(&list, 0, None, self.error_line);
                self.print_char(b'}' as i32);
            }
            Whatsit::Language {
                number,
                left_hyphen_min,
                right_hyphen_min,
            } => {
                self.print_esc("setlanguage");
                self.print_int(*number);
                self.print_str(" (hyphenmin ");
                self.print_int(*left_hyphen_min as i32);
                self.print_char(b',' as i32);
                self.print_int(*right_hyphen_min as i32);
                self.print_char(b')' as i32);
            }
            Whatsit::Pdf(p) => match p {
                PdfWhatsit::Literal { late, mode, tokens } => {
                    self.print_esc("pdfliteral");
                    if *late {
                        self.print_str(" shipout");
                    }
                    match mode {
                        LiteralMode::SetOrigin => {}
                        LiteralMode::DirectPage => self.print_str(" page"),
                        LiteralMode::DirectAlways => self.print_str(" direct"),
                    }
                    self.print_mark_text(tokens);
                }
                PdfWhatsit::ColorStack {
                    stack,
                    command,
                    tokens,
                } => {
                    self.print_esc("pdfcolorstack ");
                    self.print_int(*stack);
                    match command {
                        ColorStackCommand::Set => self.print_str(" set "),
                        ColorStackCommand::Push => self.print_str(" push "),
                        ColorStackCommand::Pop => self.print_str(" pop"),
                        ColorStackCommand::Current => self.print_str(" current"),
                    }
                    if let Some(tokens) = tokens {
                        self.print_mark_text(tokens);
                    }
                }
                PdfWhatsit::SetMatrix { tokens } => {
                    self.print_esc("pdfsetmatrix");
                    self.print_mark_text(tokens);
                }
                PdfWhatsit::Save => self.print_esc("pdfsave"),
                PdfWhatsit::Restore => self.print_esc("pdfrestore"),
                PdfWhatsit::SavePos => self.print_esc("pdfsavepos"),
                PdfWhatsit::RefXform {
                    object,
                    width,
                    height,
                    depth,
                } => {
                    // `print_cmd_chr` for `pdf_refxform_node`
                    // (`pdftex.web:35637`): object dimensions.
                    let (w, h, d) = self
                        .state
                        .pdf_objects
                        .form_def(object.number() as i32)
                        .map(|def| (def.width, def.height, def.depth))
                        .unwrap_or((*width, *height, *depth));
                    self.print_esc("pdfrefxform");
                    self.print_str("(");
                    self.print_scaled(h);
                    self.print_char(b'+' as i32);
                    self.print_scaled(d);
                    self.print_str(")x");
                    self.print_scaled(w);
                }
                PdfWhatsit::RefXimage {
                    object,
                    width,
                    height,
                    depth,
                } => {
                    // `print_cmd_chr` for `pdf_refximage_node`
                    // (`pdftex.web:35649-35656`).
                    let (w, h, d) = self
                        .state
                        .pdf_objects
                        .ximage_def(object.number() as i32)
                        .map(|def| (def.width, def.height, def.depth))
                        .unwrap_or((*width, *height, *depth));
                    self.print_esc("pdfrefximage");
                    self.print_str("(");
                    self.print_scaled(h);
                    self.print_char(b'+' as i32);
                    self.print_scaled(d);
                    self.print_str(")x");
                    self.print_scaled(w);
                }
                PdfWhatsit::RefObj { object } => {
                    self.print_esc("pdfrefobj");
                    let def = self
                        .state
                        .pdf_objects
                        .raw_def(object.number() as i32)
                        .cloned();
                    if let Some(def) = def {
                        if def.stream {
                            if let Some(attr) = &def.attr {
                                self.print_str(" attr");
                                self.print_mark_text(attr);
                            }
                            self.print_str(" stream");
                        }
                        if def.file {
                            self.print_str(" file");
                        }
                        self.print_mark_text(&def.data);
                    } else {
                        self.print_str("{\\CLOBBERED.}");
                    }
                }
                PdfWhatsit::Annot {
                    width,
                    height,
                    depth,
                    data,
                    ..
                } => {
                    self.print_esc("pdfannot");
                    self.print_pdf_rule_spec(*width, *height, *depth);
                    self.print_mark_text(data);
                }
                PdfWhatsit::StartLink {
                    width,
                    height,
                    depth,
                    attr,
                    action,
                    ..
                } => {
                    self.print_esc("pdfstartlink");
                    self.print_pdf_rule_spec(*width, *height, *depth);
                    if let Some(attr) = attr {
                        self.print_str(" attr");
                        self.print_mark_text(attr);
                    }
                    self.print_action(action);
                }
                PdfWhatsit::EndLink => self.print_esc("pdfendlink"),
                PdfWhatsit::Dest {
                    id,
                    dest_type,
                    zoom,
                    width,
                    height,
                    depth,
                } => {
                    self.print_esc("pdfdest");
                    match id {
                        crate::pdf::link::PdfDestId::Num(n) => {
                            self.print_str(" num");
                            self.print_int(*n);
                        }
                        crate::pdf::link::PdfDestId::Name(tokens) => {
                            self.print_str(" name");
                            self.print_mark_text(tokens);
                        }
                    }
                    self.print_char(b' ' as i32);
                    self.print_dest_type(*dest_type);
                    if *dest_type == crate::pdf::link::PdfDestType::Xyz {
                        if let Some(zoom) = zoom {
                            self.print_str(" zoom");
                            self.print_int(*zoom);
                        }
                    }
                    if *dest_type == crate::pdf::link::PdfDestType::FitR {
                        self.print_pdf_rule_spec(*width, *height, *depth);
                    }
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
    r.primitive("hskip", HSKIP, 4);
    r.primitive("hfil", HSKIP, 0);
    r.primitive("hfill", HSKIP, 1);
    r.primitive("hss", HSKIP, 2);
    r.primitive("hfilneg", HSKIP, 3);
    r.primitive("vskip", VSKIP, 4);
    r.primitive("vfil", VSKIP, 0);
    r.primitive("vfill", VSKIP, 1);
    r.primitive("vss", VSKIP, 2);
    r.primitive("vfilneg", VSKIP, 3);
    r.primitive("moveleft", HMOVE, 1);
    r.primitive("moveright", HMOVE, 0);
    r.primitive("raise", VMOVE, 1);
    r.primitive("lower", VMOVE, 0);
    r.primitive("lastbox", MAKE_BOX, LAST_BOX_CODE);
    r.primitive("vsplit", MAKE_BOX, VSPLIT_CODE);
    r.primitive("unhbox", UN_HBOX, 0);
    r.primitive("unhcopy", UN_HBOX, 1);
    r.primitive("unvbox", UN_VBOX, 0);
    r.primitive("unvcopy", UN_VBOX, 1);
    r.primitive("penalty", BREAK_PENALTY, 0);
    // §1257: `remove_item`; chr is tex.web's node type.
    r.primitive("unpenalty", REMOVE_ITEM, 12);
    r.primitive("unkern", REMOVE_ITEM, 11);
    r.primitive("unskip", REMOVE_ITEM, 10);
    r.primitive("vrule", VRULE, 0);
    r.primitive("hrule", HRULE, 0);
    // §1054: the three leader kinds; `\shipout` is `leader_ship` with
    // `a_leaders-1` (`tex.web:20827`).
    r.primitive("leaders", LEADER_SHIP, A_LEADERS as i32);
    r.primitive("cleaders", LEADER_SHIP, C_LEADERS as i32);
    r.primitive("xleaders", LEADER_SHIP, X_LEADERS as i32);
    r.primitive("shipout", LEADER_SHIP, crate::pdf::SHIP_OUT_CODE);
}

/// `tex.web` §1054: the three `\leaders` kinds.  The discriminants are the
/// glue `subtype` values (`a_leaders=100`, `c_leaders=101`, `x_leaders=102`)
/// so a leader context maps to its serialized node subtype exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LeaderKind {
    Aligned,
    Centered,
    Expanded,
}

impl LeaderKind {
    /// The `subtype` stored on the glue node (`tex.web` §1054).
    pub fn subtype(self) -> u8 {
        match self {
            LeaderKind::Aligned => A_LEADERS,
            LeaderKind::Centered => C_LEADERS,
            LeaderKind::Expanded => X_LEADERS,
        }
    }
}

/// The context of a box construction (`tex.web` §640).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BoxContext {
    /// `\setbox<n>=...` (the global flag is decided by the prefix).
    Register { index: u16, global: bool },
    /// `\hbox{...}` / `\vbox{...}` used as an ordinary item.
    Append,
    /// Append shifted by `amount` s.p.  `\raise`/`\lower` and
    /// `\moveleft`/`\moveright` supply a `box_context` below `box_flag`
    /// (§1075), stored as the box's `shift_amount`.
    Shifted { amount: i32 },
    /// `\leaders`/`\cleaders`/`\xleaders` (`leader_flag + kind`,
    /// §1054).  The finished box or rule becomes the `leader` of the glue
    /// node that must follow it.
    Leader { kind: LeaderKind },
    /// `\shipout`: hand the completed box to the consuming PDF hook.
    /// This context is above TeX's `box_flag`, so it does not start an
    /// adjusted hbox (`tex.web:21015`).
    ShipOut,
}

impl BoxContext {
    /// `box_context < box_flag` in §1057: an ordinary or shifted box, as
    /// opposed to a register, leader or shipout context.
    pub fn appends_to_list(self) -> bool {
        matches!(self, BoxContext::Append | BoxContext::Shifted { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::BATCH_MODE;

    #[test]
    fn math_nodes_copy_and_flush_own_their_fields() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let char_kern = vm.nodes.alloc(Node::Kern {
            width: 65536,
            subtype: NORMAL,
        });
        let sub_box = vm.nodes.alloc(Node::HList(BoxNode {
            list: Some(char_kern),
            ..BoxNode::empty(65536)
        }));
        let script = vm.nodes.alloc(Node::Penalty { penalty: 3 });
        let noad = vm.nodes.alloc(Node::Noad(NoadNode {
            nucleus: MathField::SubBox(sub_box),
            supscr: MathField::SubMlist(Some(script)),
            ..NoadNode::new(ORD_NOAD)
        }));
        let copy = vm.nodes.copy_node_list(Some(noad)).unwrap();
        assert_ne!(copy, noad);
        let Node::Noad(c) = vm.nodes.get(copy).unwrap() else {
            panic!("copy is not a noad");
        };
        let MathField::SubBox(copy_box) = c.nucleus else {
            panic!("copy lost the sub_box");
        };
        assert_ne!(copy_box, sub_box);
        let MathField::SubMlist(Some(copy_script)) = c.supscr else {
            panic!("copy lost the sub_mlist");
        };
        assert_ne!(copy_script, script);
        vm.nodes.flush_node_list(Some(noad));
        vm.nodes.flush_node_list(Some(copy));
        assert_eq!(
            vm.nodes.live_count(),
            0,
            "math node copy/flush leaked nodes"
        );
    }

    #[test]
    fn leader_glue_copy_flush_preserve_the_leader_and_its_subtype() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let rule = vm.nodes.alloc(Node::Rule {
            width: 10,
            height: NULL_FLAG,
            depth: NULL_FLAG,
        });
        let glue = vm.nodes.alloc(Node::Glue {
            spec: GlueSpec {
                width: 123,
                stretch: 45,
                stretch_order: 1,
                ..GlueSpec::default()
            },
            subtype: C_LEADERS,
            leader: Some(rule),
        });
        let boxed = vm.nodes.alloc(Node::HList(BoxNode {
            list: Some(glue),
            ..BoxNode::empty(65536)
        }));
        let copy = vm.nodes.copy_node_list(Some(boxed)).unwrap();
        let Node::HList(cb) = vm.nodes.get(copy).unwrap() else {
            panic!("copy is not a box");
        };
        assert_ne!(cb.list, Some(glue));
        let copied_glue = cb.list.unwrap();
        let Some(Node::Glue {
            spec,
            subtype,
            leader: Some(copied_leader),
        }) = vm.nodes.get(copied_glue).cloned()
        else {
            panic!("copy lost the leader association");
        };
        assert_eq!(subtype, C_LEADERS);
        assert_eq!(spec.stretch, 45);
        assert_ne!(copied_leader, rule);
        assert!(matches!(
            vm.nodes.get(copied_leader),
            Some(Node::Rule {
                width: 10,
                height: NULL_FLAG,
                depth: NULL_FLAG
            })
        ));
        vm.nodes.flush_node_list(Some(boxed));
        vm.nodes.flush_node_list(Some(copy));
        assert_eq!(
            vm.nodes.live_count(),
            0,
            "leader copy/flush leaked the leader node or its box"
        );
    }

    #[test]
    fn link_node_geometry_copies_independently_and_formats_reset_live_words() {
        use crate::pdf::link::{PdfAction, PdfActionKind, PdfMarkGeometry, PdfRect};

        let action = PdfAction {
            file: None,
            new_window: 0,
            kind: PdfActionKind::Goto {
                named: None,
                num: Some(1),
            },
        };
        let start = Whatsit::Pdf(PdfWhatsit::StartLink {
            object: crate::pdf::PdfObjId(5),
            width: 1,
            height: 2,
            depth: 3,
            attr: None,
            action: action.clone(),
            geometry: PdfMarkGeometry::dimensions(1, 2, 3),
        });
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let id = vm.nodes.alloc(Node::Whatsit(start.clone()));
        let copy = vm.nodes.copy_node_list(Some(id)).unwrap();
        let mut words = [10, 20, 30, 40];
        if let Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::StartLink { geometry, .. }))) =
            vm.nodes.get_mut(id)
        {
            geometry.words = words;
        }
        // The copy holds the words as they were at copy time, exactly like
        // `copy_node_list` copying `mem[p+1..p+4]`.
        let Node::Whatsit(Whatsit::Pdf(PdfWhatsit::StartLink { geometry, .. })) =
            vm.nodes.get(copy).unwrap()
        else {
            panic!("copy lost the start-link whatsit");
        };
        assert_eq!(geometry.words, [1, 2, 3, 0]);
        // Mutating one node must not alias the other.
        words[2] = 99;
        if let Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::StartLink { geometry, .. }))) =
            vm.nodes.get_mut(copy)
        {
            geometry.words = words;
        }
        let Node::Whatsit(Whatsit::Pdf(PdfWhatsit::StartLink { geometry, .. })) =
            vm.nodes.get(id).unwrap()
        else {
            panic!("original lost the start-link whatsit");
        };
        assert_eq!(geometry.words, [10, 20, 30, 40]);

        // This DTO test establishes reconstruction, not source reachability.
        // Ordinary dump compatibility also relies on shipout consuming its tree.
        let payload = Whatsit::Pdf(PdfWhatsit::StartLink {
            object: crate::pdf::PdfObjId(5),
            width: 1,
            height: 2,
            depth: 3,
            attr: None,
            action: action.clone(),
            geometry: PdfMarkGeometry::from_rect(PdfRect {
                left: 10,
                top: 20,
                right: 30,
                bottom: 40,
            }),
        });
        let mut capture = crate::ids::TokenCapture::new();
        let captured = payload.capture_format(&mut capture);
        let resolver = crate::ids::TokenResolver::new(capture.into_table());
        let restored = Whatsit::restore_format(captured, &resolver).unwrap();
        let Whatsit::Pdf(PdfWhatsit::StartLink {
            object,
            geometry,
            action: restored_action,
            ..
        }) = restored
        else {
            panic!("format lost the start-link whatsit");
        };
        assert_eq!(object, crate::pdf::PdfObjId(5));
        assert_eq!(geometry, PdfMarkGeometry::dimensions(1, 2, 3));
        assert_eq!(restored_action, action);
        vm.nodes.flush_node_list(Some(id));
        vm.nodes.flush_node_list(Some(copy));
        assert_eq!(vm.nodes.live_count(), 0, "link geometry copy leaked nodes");
    }

    #[test]
    fn glue_spec_equality_ignores_tex_pointer_identity() {
        // Dimensions and orders are the value; `shared_zero` is only the
        // `short_display` pointer-identity marker, so code that tests a
        // parameter against `zero_glue` must still see an all-zero value.
        assert_eq!(GlueSpec::default(), GlueSpec::shared_zero());
        assert!(!GlueSpec::default().shared_zero);
        assert!(GlueSpec::shared_zero().shared_zero);
    }

    #[test]
    fn leader_kind_maps_to_the_exact_tex_subtype() {
        assert_eq!(LeaderKind::Aligned.subtype(), A_LEADERS);
        assert_eq!(LeaderKind::Centered.subtype(), C_LEADERS);
        assert_eq!(LeaderKind::Expanded.subtype(), X_LEADERS);
        assert_eq!(
            BoxContext::Leader {
                kind: LeaderKind::Expanded
            }
            .appends_to_list(),
            false
        );
        assert!(BoxContext::Append.appends_to_list());
    }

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
    fn flush_visits_every_owned_child_in_source_order_and_reuses_slots() {
        fn penalty(arena: &mut NodeArena, value: i32) -> NodeId {
            arena.alloc(Node::Penalty { penalty: value })
        }
        let mut arena = NodeArena::new();

        let h_child = penalty(&mut arena, 1);
        let hlist = arena.alloc(Node::HList(BoxNode {
            list: Some(h_child),
            ..BoxNode::empty(0)
        }));
        let v_child = penalty(&mut arena, 2);
        let vlist = arena.alloc(Node::VList(BoxNode {
            list: Some(v_child),
            ..BoxNode::empty(0)
        }));
        let u_span1 = arena.alloc(Node::Span { width: 1, span: 1 });
        let u_span2 = arena.alloc(Node::Span { width: 2, span: 2 });
        arena.set_link(u_span1, Some(u_span2));
        let u_child = penalty(&mut arena, 3);
        let unset = arena.alloc(Node::Unset(UnsetNode {
            width: 0,
            height: 0,
            depth: 0,
            shift: 0,
            list: Some(u_child),
            glue_stretch: 0,
            glue_shrink: 0,
            glue_order: 0,
            glue_sign: 0,
            span_count: 2,
            align_extra: 0,
            u_part: None,
            v_part: None,
            span_head: Some(u_span1),
        }));
        let i_child = penalty(&mut arena, 4);
        let ins = arena.alloc(Node::Ins {
            subtype: 0,
            float_cost: 0,
            height: 0,
            depth: 0,
            split_top: GlueSpec::default(),
            list: Some(i_child),
        });
        let a_child = penalty(&mut arena, 5);
        let adjust = arena.alloc(Node::Adjust(Some(a_child)));
        let l_child = penalty(&mut arena, 6);
        let ligature = arena.alloc(Node::Ligature {
            font: FontId(7),
            character: 65,
            list: Some(l_child),
            subtype: 0,
        });
        let pre = penalty(&mut arena, 7);
        let post = penalty(&mut arena, 8);
        let disc = arena.alloc(Node::Disc {
            replace_count: 0,
            pre_break: Some(pre),
            post_break: Some(post),
        });
        let leader = penalty(&mut arena, 9);
        let glue = arena.alloc(Node::Glue {
            spec: GlueSpec::default(),
            subtype: C_LEADERS,
            leader: Some(leader),
        });
        let n1 = penalty(&mut arena, 10);
        let n2 = penalty(&mut arena, 11);
        let n3 = penalty(&mut arena, 12);
        let n4 = penalty(&mut arena, 13);
        let noad = arena.alloc(Node::Noad(NoadNode {
            nucleus: MathField::SubBox(n1),
            supscr: MathField::SubMlist(Some(n2)),
            subscr: MathField::SubMlist(None),
            accent: MathField::SubBox(n3),
            new_hlist: Some(n4),
            ..NoadNode::new(ORD_NOAD)
        }));
        let c1 = penalty(&mut arena, 14);
        let c2 = penalty(&mut arena, 15);
        let c3 = penalty(&mut arena, 16);
        let c4 = penalty(&mut arena, 17);
        let choice = arena.alloc(Node::Choice {
            display: Some(c1),
            text: Some(c2),
            script: Some(c3),
            script_script: Some(c4),
        });

        // Build the list in source order: each node links to the next.
        for (from, to) in [
            (hlist, vlist),
            (vlist, unset),
            (unset, ins),
            (ins, adjust),
            (adjust, ligature),
            (ligature, disc),
            (disc, glue),
            (glue, noad),
            (noad, choice),
        ] {
            arena.set_link(from, Some(to));
        }

        // Children before parents; Unset list then span chain; Disc pre then
        // post; Noad fields then new_hlist; Choice in order; then list order.
        let expected = vec![
            h_child, hlist, v_child, vlist, u_child, u_span1, u_span2, unset, i_child, ins,
            a_child, adjust, l_child, ligature, pre, post, disc, leader, glue, n1, n2, n3, n4,
            noad, c1, c2, c3, c4, choice,
        ];
        arena.flush_node_list(Some(hlist));
        assert_eq!(arena.free, expected, "flush free-list order changed");
        assert_eq!(arena.live_count(), 0, "flush leaked nodes");
        for id in &expected {
            assert!(!arena.is_valid(*id), "freed id {id:?} is still live");
        }

        // NodeId reuse takes the same last-pushed id the old free sequence
        // produced, not a renumbered or reordered slot.
        let reused = arena.alloc(Node::Penalty { penalty: 99 });
        assert_eq!(reused, choice, "NodeId reuse order changed");
        arena.free_node(reused);
        assert_eq!(arena.live_count(), 0);
    }

    #[test]
    fn flush_preserves_none_invalid_alias_and_already_freed_behaviour() {
        fn penalty(arena: &mut NodeArena, value: i32) -> NodeId {
            arena.alloc(Node::Penalty { penalty: value })
        }
        let mut arena = NodeArena::new();

        arena.flush_node_list(None);
        arena.flush_node_list(Some(NodeId(0)));
        arena.flush_node_list(Some(NodeId(99_999)));
        assert!(
            arena.free.is_empty(),
            "invalid/None flush mutated the arena"
        );

        // Aliased children: the second visit is already freed and stays a
        // no-op, exactly as the old break-on-missing-slot behaviour.
        let shared = penalty(&mut arena, 1);
        let disc = arena.alloc(Node::Disc {
            replace_count: 0,
            pre_break: Some(shared),
            post_break: Some(shared),
        });
        arena.flush_node_list(Some(disc));
        assert_eq!(arena.free, vec![shared, disc]);
        assert_eq!(arena.live_count(), 0);

        // A next link that is already freed stops the loop after the parent.
        let tail = penalty(&mut arena, 2);
        let parent = arena.alloc(Node::HList(BoxNode {
            list: Some(tail),
            ..BoxNode::empty(0)
        }));
        arena.free_node(tail);
        arena.flush_node_list(Some(parent));
        assert_eq!(arena.free, vec![tail, parent]);

        // A plain next-link chain is freed head to tail.
        let a = penalty(&mut arena, 3);
        let b = penalty(&mut arena, 4);
        let c = penalty(&mut arena, 5);
        arena.set_link(a, Some(b));
        arena.set_link(b, Some(c));
        let mark = arena.free.len();
        arena.flush_node_list(Some(a));
        assert_eq!(&arena.free[mark..], &[a, b, c]);
        assert_eq!(arena.live_count(), 0);
    }

    #[test]
    fn delete_last_removes_owned_glue_leader_once() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.mode = -VMODE;
        vm.cur_list.mode = -VMODE;
        let rule = vm.nodes.alloc(Node::Rule {
            width: 10,
            height: 10,
            depth: 0,
        });
        let glue = vm.nodes.alloc(Node::Glue {
            spec: crate::eqtb::GlueSpec::default(),
            subtype: NORMAL,
            leader: Some(rule),
        });
        vm.cur_list.head = Some(glue);
        vm.cur_list.tail = Some(glue);
        vm.cur_chr = 10;
        vm.delete_last();
        assert_eq!(vm.cur_list.head, None);
        assert_eq!(vm.cur_list.tail, None);
        assert_eq!(vm.nodes.live_count(), 0, "removed leader subtree leaked");
    }

    #[test]
    fn delete_last_scans_disc_replacement_and_protects_its_tail() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.mode = -HMODE;
        vm.cur_list.mode = -HMODE;
        let disc = vm.nodes.alloc(Node::Disc {
            replace_count: 1,
            pre_break: None,
            post_break: None,
        });
        let replaced = vm.nodes.alloc(Node::Kern {
            width: 65536,
            subtype: EXPLICIT,
        });
        let tail = vm.nodes.alloc(Node::Glue {
            spec: crate::eqtb::GlueSpec::default(),
            subtype: NORMAL,
            leader: None,
        });
        vm.nodes.set_link(disc, Some(replaced));
        vm.nodes.set_link(replaced, Some(tail));
        vm.cur_list.head = Some(disc);
        vm.cur_list.tail = Some(tail);
        vm.cur_chr = 10;
        vm.delete_last();
        assert!(!vm.nodes.is_valid(tail), "visible tail glue was not freed");
        assert!(vm.nodes.is_valid(replaced));
        assert_eq!(vm.nodes.link(replaced), None);
        assert_eq!(vm.cur_list.tail, Some(replaced));
        vm.nodes.flush_node_list(Some(disc));

        // A tail that is itself the discretionary replacement must stay.
        let disc = vm.nodes.alloc(Node::Disc {
            replace_count: 1,
            pre_break: None,
            post_break: None,
        });
        let hidden = vm.nodes.alloc(Node::Glue {
            spec: crate::eqtb::GlueSpec::default(),
            subtype: NORMAL,
            leader: None,
        });
        vm.nodes.set_link(disc, Some(hidden));
        vm.cur_list.head = Some(disc);
        vm.cur_list.tail = Some(hidden);
        vm.delete_last();
        assert!(vm.nodes.is_valid(hidden), "replacement tail was removed");
        assert_eq!(vm.cur_list.tail, Some(hidden));
        vm.nodes.flush_node_list(Some(disc));
        assert_eq!(vm.nodes.live_count(), 0);
    }

    #[test]
    fn delete_last_handles_math_glue_and_copied_leader_ownership() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.mode = -MMODE;
        vm.cur_list.mode = -MMODE;
        let mu = vm.nodes.alloc(Node::Glue {
            spec: crate::eqtb::GlueSpec {
                width: 98304,
                ..crate::eqtb::GlueSpec::default()
            },
            subtype: MU_GLUE,
            leader: None,
        });
        vm.cur_list.head = Some(mu);
        vm.cur_list.tail = Some(mu);
        vm.cur_chr = 10;
        vm.delete_last();
        assert_eq!(vm.cur_list.tail, None);
        assert!(!vm.nodes.is_valid(mu));

        // A copied leader glue shares no storage: removing the copy must
        // not touch the original list and each subtree is flushed once.
        let rule = vm.nodes.alloc(Node::Rule {
            width: 10,
            height: 10,
            depth: 0,
        });
        let original = vm.nodes.alloc(Node::Glue {
            spec: crate::eqtb::GlueSpec::default(),
            subtype: NORMAL,
            leader: Some(rule),
        });
        let copy = vm.nodes.copy_node_list(Some(original)).unwrap();
        vm.cur_list.head = Some(copy);
        vm.cur_list.tail = Some(copy);
        vm.cur_chr = 10;
        vm.delete_last();
        assert!(!vm.nodes.is_valid(copy));
        assert!(vm.nodes.is_valid(original));
        assert!(
            vm.nodes.is_valid(rule),
            "original leader was freed with copy"
        );
        vm.nodes.flush_node_list(Some(original));
        assert_eq!(vm.nodes.live_count(), 0);
    }

    #[test]
    fn replacing_a_box_register_flushes_the_old_box() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        for _ in 0..1000 {
            let boxed = vm.hpack(None, 0, PackMode::Exactly);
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
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        for _ in 0..1000 {
            vm.new_save_level(0);
            let boxed = vm.hpack(None, 0, PackMode::Exactly);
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
    fn form_whatsit_dimensions_participate_in_hpack_and_vpack() {
        // pdftex.web stores pdfrefxform's width/height/depth in mem[p+1..p+3],
        // which are exactly the words TeX box packing reads.
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let node = vm
            .nodes
            .alloc(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXform {
                object: crate::pdf::PdfObjId(1),
                width: 100,
                height: 200,
                depth: 30,
            })));
        let hbox = vm.hpack(Some(node), 0, PackMode::Additional);
        let Node::HList(h) = vm.nodes.get(hbox).unwrap() else {
            panic!("hbox");
        };
        assert_eq!((h.width, h.height, h.depth), (100, 200, 30));

        let vnode = vm
            .nodes
            .alloc(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXform {
                object: crate::pdf::PdfObjId(1),
                width: 100,
                height: 200,
                depth: 30,
            })));
        let vbox = vm.vpack(Some(vnode), 0, PackMode::Additional, MAX_DIMEN);
        let Node::VList(v) = vm.nodes.get(vbox).unwrap() else {
            panic!("vbox");
        };
        assert_eq!((v.width, v.height, v.depth), (100, 200, 30));
    }

    #[test]
    fn hpack_transfers_adjustments_only_while_collecting() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let child = vm.nodes.alloc(Node::HList(BoxNode::empty(65536)));
        let inner = vm.nodes.alloc(Node::Kern {
            width: 65536,
            subtype: EXPLICIT,
        });
        let adjust = vm.nodes.alloc(Node::Adjust(Some(inner)));
        vm.nodes.set_link(adjust, Some(child));

        // Not collecting: the adjustment stays inside the hbox.
        let boxed = vm.hpack(Some(adjust), 0, PackMode::Additional);
        let Node::HList(b) = vm.nodes.get(boxed).unwrap() else {
            panic!("not a box");
        };
        assert_eq!(b.list, Some(adjust));
        assert!(vm.adjust_head.is_none());

        // Collecting: hpack moves (and frees) the adjust node, leaving its
        // inner list on the adjustment list.
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let child = vm.nodes.alloc(Node::HList(BoxNode::empty(65536)));
        let inner = vm.nodes.alloc(Node::Kern {
            width: 65536,
            subtype: EXPLICIT,
        });
        let adjust = vm.nodes.alloc(Node::Adjust(Some(inner)));
        vm.nodes.set_link(adjust, Some(child));
        vm.adjust_active = true;
        let boxed = vm.hpack(Some(adjust), 0, PackMode::Additional);
        assert_eq!(vm.nodes.live_count(), 3);
        let Node::HList(b) = vm.nodes.get(boxed).unwrap() else {
            panic!("not a box");
        };
        assert_eq!(b.list, Some(child));
        assert_eq!(vm.adjust_head, Some(inner));
        assert_eq!(vm.adjust_tail, Some(inner));

        // append_box hands the list over to the current vertical list and
        // clears the (now dangling) collection state.  This test runs in
        // internal vertical mode so the page builder is not involved.
        vm.mode = -VMODE;
        vm.append_box(boxed);
        assert_eq!(vm.nodes.link(boxed), Some(inner));
        assert_eq!(vm.cur_list.tail, Some(inner));
        assert!(vm.adjust_head.is_none());
        assert!(vm.adjust_tail.is_none());
        assert!(!vm.adjust_active);
        assert_eq!(vm.nodes.live_count(), 3);
        assert_eq!(vm.nodes.link(inner), None);
    }

    #[test]
    fn last_box_keeps_a_discretionary_replacement_list() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.mode = -VMODE;
        let disc = vm.nodes.alloc(Node::Disc {
            replace_count: 1,
            pre_break: None,
            post_break: None,
        });
        let replace = vm.nodes.alloc(Node::Kern {
            width: 65536,
            subtype: EXPLICIT,
        });
        let boxed = vm.nodes.alloc(Node::HList(BoxNode::empty(0)));
        vm.nodes.set_link(disc, Some(replace));
        vm.nodes.set_link(replace, Some(boxed));
        vm.cur_list.head = Some(disc);
        vm.cur_list.tail = Some(boxed);

        assert_eq!(vm.last_box(), Some(boxed));
        assert_eq!(vm.cur_list.head, Some(disc));
        assert_eq!(vm.nodes.link(disc), Some(replace));
        assert_eq!(vm.cur_list.tail, Some(replace));
        assert_eq!(vm.nodes.link(replace), None);
    }

    #[test]
    fn cal_expand_ratio_zero_returns_natural_glue() {
        use crate::eqtb::GlueSpec;
        use crate::fonts::{CharInfo, CharInfoStore, FontInfo, ParsedFont};

        // A two-percent-shrinkable char plus a normal-order glue and a left
        // margin kern, i.e. the hpack shape of a protruding, auto-expanded
        // line.  The shrink capacity is about 13756sp, so an excess of one
        // scaled point makes pdftex.web's `divide_scaled(x, font_shrink, 3)`
        // round to zero.
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let mut info = FontInfo::null();
        info.name = "expand-probe".to_string();
        info.id_text = "expand-probe".to_string();
        info.widths = vec![0, 655_360];
        info.heights = vec![0, 10];
        info.depths = vec![0, 0];
        info.italics = vec![0];
        info.char_info = CharInfoStore::from(vec![CharInfo::default(); 256]);
        info.char_info.set(
            16,
            CharInfo {
                width_index: 1,
                height_index: 1,
                depth_index: 0,
                italic_index: 0,
                tag: 0,
                remainder: 0,
            },
        );
        info.bc = 16;
        info.ec = 16;
        let base = vm.install_parsed_font(ParsedFont {
            info,
            params: vec![0; 7],
        });
        // `font_param(id, 6)` is quad (0-based slot 5).
        vm.set_font_param(base.0 as usize, 5, 655_360);
        vm.font_codes.set_ef(base, 16, 1000);
        vm.font_codes.set_lp(base, 16, 50);
        vm.set_expand_params(base, true, 20, 20, 1, 0);

        let make_list = |vm: &mut Vm| {
            let mkern = vm.nodes.alloc(Node::MarginKern {
                width: -32768,
                font: base,
                character: 16,
                side: MarginSide::Left,
            });
            let ch = vm.nodes.alloc(Node::Char {
                font: base,
                character: 16,
            });
            let glue = vm.nodes.alloc(Node::Glue {
                spec: GlueSpec {
                    width: 1000,
                    stretch: 100,
                    shrink: 100,
                    ..GlueSpec::default()
                },
                subtype: NORMAL,
                leader: None,
            });
            vm.nodes.set_link(mkern, Some(ch));
            vm.nodes.set_link(ch, Some(glue));
            Some(mkern)
        };
        // -32768 + 655360 + 1000
        let natural = 623_592;
        let hlist = |vm: &mut Vm, boxed: NodeId| {
            let Node::HList(b) = vm.nodes.get(boxed).expect("hlist") else {
                panic!("expected an hlist")
            };
            b.clone()
        };

        // Shrink side, ratio rounds to zero: source returns before setting
        // any glue field, so the fresh box stays normal with natural glue.
        let list = make_list(&mut vm);
        let boxed = vm.hpack(list, natural - 1, PackMode::CalExpandRatio);
        let b = hlist(&mut vm, boxed);
        assert_eq!(b.glue_sign, NORMAL);
        assert_eq!(b.glue_order, NORMAL);
        assert_eq!(b.glue_set, 0.0);
        assert_eq!(b.width, natural - 1);

        // Stretch side, ratio also rounds to zero.
        let list = make_list(&mut vm);
        let boxed = vm.hpack(list, natural + 1, PackMode::CalExpandRatio);
        let b = hlist(&mut vm, boxed);
        assert_eq!(b.glue_sign, NORMAL);
        assert_eq!(b.glue_set, 0.0);

        // Neighbour with expansion off: the ordinary pack still sets glue.
        let list = make_list(&mut vm);
        let boxed = vm.hpack(list, natural - 1, PackMode::Exactly);
        let b = hlist(&mut vm, boxed);
        assert_eq!(b.glue_sign, SHRINKING);
        assert!((b.glue_set - 0.01).abs() < 1e-12);

        // Neighbour with a non-zero expansion ratio: the line is re-packed
        // with the substituted font, so it does not take the early return.
        let list = make_list(&mut vm);
        let boxed = vm.hpack(list, natural - 2000, PackMode::CalExpandRatio);
        let b = hlist(&mut vm, boxed);
        assert_eq!(b.glue_sign, SHRINKING);
        assert!(b.glue_set > 0.0);
        let Some(first) = b.list else {
            panic!("re-packed line has a list")
        };
        let expanded = match vm.nodes.get(first) {
            Some(Node::MarginKern { font, .. }) => *font,
            other => panic!("expected the margin kern first, got {other:?}"),
        };
        assert_ne!(expanded, base, "non-zero ratio must substitute a font");

        // Ordinary non-tie control: natural width equals the target.
        let list = make_list(&mut vm);
        let boxed = vm.hpack(list, natural, PackMode::CalExpandRatio);
        let b = hlist(&mut vm, boxed);
        assert_eq!(b.glue_sign, NORMAL);
        assert_eq!(b.glue_set, 0.0);
    }

    #[test]
    fn get_mut_variant_replacement_flushes_children_and_drops_owned_resources() {
        let mut arena = NodeArena::new();
        let child = arena.alloc(Node::Char {
            font: FontId(1),
            character: b'x',
        });
        let box_slot = arena.alloc(Node::Penalty { penalty: 0 });
        let mut b = BoxNode::empty(0);
        b.list = Some(child);
        // Replace a POD slot with a child-bearing HList through public `get_mut`.
        *arena.get_mut(box_slot).unwrap() = Node::HList(b);
        arena.flush_node_list(Some(box_slot));
        assert_eq!(arena.live_count(), 0);
        assert!(!arena.is_valid(child));

        // Replace a POD slot with a Drop-bearing Mark and verify Rc refcount drops.
        let tok_list = TokenList::new(vec![Token::letter(b'm')]);
        let weak = std::rc::Rc::downgrade(&tok_list.0);
        let mark_slot = arena.alloc(Node::Char {
            font: FontId(1),
            character: b'a',
        });
        *arena.get_mut(mark_slot).unwrap() = Node::Mark {
            class: 0,
            tokens: tok_list,
        };
        assert_eq!(weak.strong_count(), 1);
        arena.flush_node_list(Some(mark_slot));
        assert_eq!(weak.strong_count(), 0);
        assert_eq!(arena.live_count(), 0);
    }

    #[test]
    fn format_restore_error_drops_preceding_live_slots() {
        let tokens = TokenList::new(vec![Token::letter(b'm')]);
        let weak = std::rc::Rc::downgrade(&tokens.0);
        let mut capture = TokenCapture::new();
        let valid = capture.intern(&tokens);
        drop(tokens);
        let resolver = TokenResolver::new(capture.into_table());
        let mark = |tokens| {
            Some(FormatNodeSlot {
                link: None,
                node: FormatNode::Mark { class: 0, tokens },
            })
        };
        let broken = FormatNodeArena {
            slots: vec![None, mark(valid), mark(TokenRef::from_raw(1))],
            free: Vec::new(),
        };
        assert!(NodeArena::restore_format(broken, &resolver).is_err());
        assert_eq!(weak.strong_count(), 1);
        drop(resolver);
        assert_eq!(weak.strong_count(), 0);
    }

    #[test]
    fn nest_push_pop_and_tail_append() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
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

    #[test]
    fn cow_copy_and_flush_all_orders_free_every_node() {
        // Test all 6 flush permutations of (orig, copy, unvcopy_box), including
        // mutating outer box dims via `get_mut` (demoting `TAG_BOX` -> `TAG_SLOW`).
        let orders = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        for order in orders {
            let mut arena = NodeArena::new();
            let c1 = arena.alloc(Node::Char {
                font: FontId(1),
                character: b'a',
            });
            let c2 = arena.alloc(Node::Char {
                font: FontId(1),
                character: b'b',
            });
            arena.set_link(c1, Some(c2));
            let line = arena.alloc(Node::HList(BoxNode {
                width: 100,
                height: 50,
                depth: 0,
                list: Some(c1),
                ..BoxNode::empty(0)
            }));
            let orig = arena.alloc(Node::VList(BoxNode {
                width: 100,
                height: 50,
                depth: 0,
                list: Some(line),
                ..BoxNode::empty(0)
            }));
            let copy = arena.copy_node_list_shared(Some(orig)).unwrap();
            assert_eq!(arena.shared_refs, 1);
            assert!(arena.is_shared_head(line));
            // Simulate `\wd1=200sp` (demotes `copy` from `TAG_BOX` to `TAG_SLOW`).
            if let Some(Node::VList(b)) = arena.get_mut(copy) {
                b.width = 200;
            }
            // Simulate `\unvcopy` into a third vbox: copies the spine `line`
            // wrapper and retains `c1`.
            let unvcopy_list = arena.copy_node_list_shared(Some(line));
            let unvcopy_box = arena.alloc(Node::VList(BoxNode {
                width: 100,
                height: 50,
                depth: 0,
                list: unvcopy_list,
                ..BoxNode::empty(0)
            }));
            assert_eq!(arena.shared_refs, 2);
            assert!(arena.is_shared_head(c1));

            let boxes = [orig, copy, unvcopy_box];
            for idx in order {
                arena.flush_node_list(Some(boxes[idx]));
            }
            assert_eq!(arena.live_count(), 0, "order {order:?} leaked nodes");
            assert_eq!(arena.shared_refs, 0, "order {order:?} leaked shared_refs");
        }
    }

    #[test]
    fn cow_unbox_vsplit_and_margin_kern_detach_preserve_original() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let r1 = vm.nodes.alloc(Node::Rule {
            width: 10 * 65536,
            height: 10 * 65536,
            depth: 0,
        });
        let r2 = vm.nodes.alloc(Node::Rule {
            width: 20 * 65536,
            height: 10 * 65536,
            depth: 0,
        });
        let l1 = vm.hpack(Some(r1), 0, PackMode::Additional);
        let l2 = vm.hpack(Some(r2), 0, PackMode::Additional);
        let glue = vm.nodes.alloc(Node::Glue {
            spec: crate::eqtb::GlueSpec {
                width: 10 * 65536,
                ..crate::eqtb::GlueSpec::default()
            },
            subtype: NORMAL,
            leader: None,
        });
        vm.nodes.set_link(l1, Some(glue));
        vm.nodes.set_link(glue, Some(l2));
        let orig = vm.vpack(Some(l1), 0, PackMode::Additional, MAX_DIMEN);
        vm.assign_box_reg(0, Some(orig), false);

        // CoW copy into box 1, then `\vsplit 1 to 12pt`.
        let copy = vm.nodes.copy_node_list_shared(Some(orig)).unwrap();
        vm.assign_box_reg(1, Some(copy), false);
        assert!(vm.nodes.shared_refs > 0);
        let split_top = vm.vsplit(1, 12 * 65536).expect("vsplit result");
        vm.nodes.flush_node_list(Some(split_top));
        vm.assign_box_reg(1, None, false);

        // Original box 0 must still contain both lines and the glue intact.
        let orig_list = match vm.nodes.get(orig) {
            Some(Node::VList(b)) => b.list,
            _ => panic!("expected VList"),
        };
        let n1 = orig_list.expect("first line");
        let g = vm.nodes.link(n1).expect("glue");
        let n2 = vm.nodes.link(g).expect("second line");
        assert!(matches!(vm.nodes.get(n1), Some(Node::HList(b)) if b.width == 10 * 65536));
        assert!(matches!(vm.nodes.get(g), Some(Node::Glue { .. })));
        assert!(matches!(vm.nodes.get(n2), Some(Node::HList(b)) if b.width == 20 * 65536));

        // MarginKern stripping on `\unhcopy` must leave original hbox intact.
        let mk = vm.nodes.alloc(Node::MarginKern {
            width: -65536,
            font: FontId(1),
            character: b'x',
            side: MarginSide::Left,
        });
        let r3 = vm.nodes.alloc(Node::Rule {
            width: 5 * 65536,
            height: 5 * 65536,
            depth: 0,
        });
        vm.nodes.set_link(mk, Some(r3));
        let hbox = vm.hpack(Some(mk), 0, PackMode::Additional);
        let hcopy = vm.nodes.copy_node_list_shared(Some(hbox)).unwrap();
        let detached = vm.nodes.detach_box_list(hcopy);
        vm.nodes.free_node(hcopy);
        let stripped = vm.strip_margin_kerns(detached);
        assert!(matches!(
            stripped.and_then(|id| vm.nodes.get(id)),
            Some(Node::Rule { .. })
        ));
        let orig_head = match vm.nodes.get(hbox) {
            Some(Node::HList(b)) => b.list.unwrap(),
            _ => panic!("expected HList"),
        };
        assert!(matches!(
            vm.nodes.get(orig_head),
            Some(Node::MarginKern { .. })
        ));

        vm.nodes.flush_node_list(stripped);
        vm.nodes.flush_node_list(Some(hbox));
        vm.assign_box_reg(0, None, false);
        assert_eq!(vm.nodes.live_count(), 0);
        assert_eq!(vm.nodes.shared_refs, 0);
    }

    #[test]
    fn cow_arena_clone_isolation() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.nodes.set_cow_box_sharing(true);
        let ch = vm.nodes.alloc(Node::Char {
            font: FontId(1),
            character: b'z',
        });
        let b0 = vm.nodes.alloc(Node::HList(BoxNode {
            width: 100,
            height: 50,
            depth: 0,
            list: Some(ch),
            ..BoxNode::empty(0)
        }));
        let b1 = vm.nodes.copy_node_list_for_tex(Some(b0)).unwrap();
        vm.assign_box_reg(0, Some(b0), false);
        vm.assign_box_reg(1, Some(b1), false);
        assert_eq!(vm.nodes.shared_refs, 1);

        // Clone arena (as SessionSnapshot does), then detach/mutate live arena.
        let mut cloned_arena = vm.nodes.clone();
        assert_eq!(cloned_arena.shared_refs, 1);
        assert!(cloned_arena.cow_box_sharing());
        let detached = vm.nodes.detach_box_list(b1);
        assert_ne!(detached, Some(ch));
        assert_eq!(vm.nodes.shared_refs, 0);
        // Cloned arena must still cleanly own and flush its shared copy.
        cloned_arena.flush_node_list(Some(b0));
        assert_eq!(cloned_arena.shared_refs, 0);
        cloned_arena.flush_node_list(Some(b1));
        assert_eq!(cloned_arena.live_count(), 0);

        vm.assign_box_reg(0, None, false);
        vm.assign_box_reg(1, None, false);
        assert_eq!(vm.nodes.live_count(), 0);
    }

    #[test]
    fn cow_shipout_copied_links_and_leaders_match_deep_copy() {
        let run_doc = |deep_only: bool| -> Vec<u8> {
            let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
            vm.assign_int_par(PDF_OUTPUT_CODE, 1, true);
            vm.assign_int_par(crate::PDF_COMPRESS_LEVEL_CODE, 0, true);
            vm.assign_int_par(crate::PDF_OBJCOMPRESSLEVEL_CODE, 0, true);
            let obj = vm.state.pdf_objects.reserve(crate::pdf::PdfObjectKind::Other);
            let start = vm.nodes.alloc(Node::Whatsit(Whatsit::Pdf(
                PdfWhatsit::StartLink {
                    object: obj,
                    width: 20 * 65536,
                    height: 10 * 65536,
                    depth: 0,
                    geometry: crate::pdf::link::PdfMarkGeometry::dimensions(
                        20 * 65536,
                        10 * 65536,
                        0,
                    ),
                    attr: None,
                    action: crate::pdf::link::PdfAction {
                        file: None,
                        new_window: 0,
                        kind: crate::pdf::link::PdfActionKind::User {
                            tokens: TokenList::new(
                                b"/Subtype /Link /A << /S /URI /URI (https://example.test) >>"
                                    .iter()
                                    .map(|&b| Token::other(b))
                                    .collect(),
                            ),
                        },
                    },
                },
            )));
            let rule = vm.nodes.alloc(Node::Rule {
                width: 20 * 65536,
                height: 10 * 65536,
                depth: 0,
            });
            let end = vm
                .nodes
                .alloc(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::EndLink)));
            vm.nodes.set_link(start, Some(rule));
            vm.nodes.set_link(rule, Some(end));
            let base_box = vm.hpack(Some(start), 0, PackMode::Additional);

            let copy_box = |vm: &mut Vm, b: NodeId| -> NodeId {
                if deep_only {
                    vm.nodes.copy_node_list(Some(b)).unwrap()
                } else {
                    vm.nodes.copy_node_list_shared(Some(b)).unwrap()
                }
            };

            // Page 1: ship a copy of `base_box` alone.
            let p1 = copy_box(&mut vm, base_box);
            vm.ship_out_box(p1, crate::pdf::ShipoutSource::Explicit);

            // Page 2: ship TWO copies of `base_box` side by side PLUS a leader
            // repeating a third copy twice on the same page.
            let c_left = copy_box(&mut vm, base_box);
            let c_right = copy_box(&mut vm, base_box);
            let c_leader = copy_box(&mut vm, base_box);
            let leader_glue = vm.nodes.alloc(Node::Glue {
                spec: crate::eqtb::GlueSpec {
                    width: 45 * 65536,
                    ..crate::eqtb::GlueSpec::default()
                },
                subtype: A_LEADERS,
                leader: Some(c_leader),
            });
            vm.nodes.set_link(c_left, Some(c_right));
            vm.nodes.set_link(c_right, Some(leader_glue));
            let p2 = vm.hpack(Some(c_left), 0, PackMode::Additional);
            vm.ship_out_box(p2, crate::pdf::ShipoutSource::Explicit);

            // Page 3: ship the original `base_box` itself.
            vm.ship_out_box(base_box, crate::pdf::ShipoutSource::Explicit);

            assert_eq!(vm.nodes.live_count(), 0);
            assert_eq!(vm.nodes.shared_refs, 0);
            let doc = vm.pdf_doc.take().expect("pdf_doc");
            let metadata = crate::pdf::meta::PdfMetaRender {
                info_custom: None,
                omit_info: true,
                omit_date: true,
                suppress_ptex: 0,
                ptex_underscore: false,
                creation_date: String::new(),
                catalog_toks: None,
                names_toks: None,
                openaction: None,
                outline: None,
                trailer_toks: None,
                trailer_id: None,
            };
            let map = vm.state.pdf.glyph_to_unicode.clone();
            doc.finish(
                &mut vm.state.pdf_objects,
                false,
                &map,
                None,
                metadata,
                &mut vm.pdf_font_cache,
                &vm.pdf_font_attrs,
                false,
            )
            .expect("finish pdf")
            .bytes
        };

        let expected = run_doc(true);
        let actual = run_doc(false);
        assert!(
            !expected.is_empty(),
            "expected non-empty PDF bytes with link annotations"
        );
        assert_eq!(
            actual, expected,
            "CoW shared shipout of copied links + leader replicas must match deep-copy PDF byte-for-byte"
        );
    }

    #[test]
    fn cow_detach_on_insert_box_append_and_rebox_preserves_original() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        // Test `\setbox0=\vbox{\hbox{r1}}\setbox1=\copy0` followed by
        // mutating `box 1` via `detach_box_list` + linking an extra item.
        let r1 = vm.nodes.alloc(Node::Rule {
            width: 10 * 65536,
            height: 8 * 65536,
            depth: 0,
        });
        let h1 = vm.hpack(Some(r1), 0, PackMode::Additional);
        let orig = vm.vpack(Some(h1), 0, PackMode::Additional, MAX_DIMEN);
        let copy = vm.nodes.copy_node_list_shared(Some(orig)).unwrap();
        assert_eq!(vm.nodes.shared_refs, 1);

        // Detaching `copy` yields a fresh top-level spine (`h1'` != `h1`)
        // while keeping `r1` shared inside `h1` and `h1'`.
        let copy_head = vm.nodes.detach_box_list(copy).expect("detached head");
        assert_ne!(copy_head, h1);
        assert!(vm.nodes.is_shared_head(r1));

        // Append a second rule to `copy`'s detached spine.
        let r2 = vm.nodes.alloc(Node::Rule {
            width: 5 * 65536,
            height: 5 * 65536,
            depth: 0,
        });
        vm.nodes.set_link(copy_head, Some(r2));
        // Original box must still have a single-node list (`link(h1) == None`).
        assert_eq!(vm.nodes.link(h1), None);

        vm.nodes.flush_node_list(Some(orig));
        vm.nodes.flush_node_list(Some(copy));
        assert_eq!(vm.nodes.live_count(), 0);
        assert_eq!(vm.nodes.shared_refs, 0);
    }

    #[test]
    fn cow_clean_box_found_detaches_trailing_kern_without_mutating_original() {
        // Reproduces `\setbox0=\hbox{X\kern20pt}` followed by `$\overline{\copy0}$`:
        // `clean_box_found` drops the trailing kern after a lone character on
        // the copied box and must detach first so `\box0` retains its kern.
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.nodes.set_cow_box_sharing(true);
        let ch = vm.nodes.alloc(Node::Char {
            font: FontId(1),
            character: b'X',
        });
        let kern = vm.nodes.alloc(Node::Kern {
            width: 20 * 65536,
            subtype: EXPLICIT,
        });
        vm.nodes.set_link(ch, Some(kern));
        let orig = vm.nodes.alloc(Node::HList(BoxNode {
            width: 30 * 65536,
            height: 10 * 65536,
            depth: 0,
            list: Some(ch),
            ..BoxNode::empty(0)
        }));
        vm.assign_box_reg(0, Some(orig), false);

        let copy = vm.nodes.copy_node_list_for_tex(Some(orig)).unwrap();
        assert_eq!(vm.nodes.shared_refs, 1);
        let noad = vm.nodes.alloc(Node::Noad(NoadNode {
            kind: OVER_NOAD,
            nucleus: MathField::SubBox(copy),
            ..NoadNode::new(OVER_NOAD)
        }));
        let out = vm.mlist_to_hlist(Some(noad), 0, false);
        vm.nodes.flush_node_list(out);

        // Original box 0 must still have `Char('X') -> Kern(20pt) -> None`
        // with both nodes live.
        let orig_list = match vm.nodes.get(orig) {
            Some(Node::HList(b)) => b.list.expect("orig list"),
            _ => panic!("expected HList"),
        };
        assert_eq!(orig_list, ch);
        assert!(matches!(
            vm.nodes.get(orig_list),
            Some(Node::Char { character: b'X', .. })
        ));
        let tail = vm
            .nodes
            .link(orig_list)
            .expect("trailing kern must survive in original box");
        assert!(matches!(
            vm.nodes.get(tail),
            Some(Node::Kern { width, .. }) if *width == 20 * 65536
        ));
        vm.assign_box_reg(0, None, false);
        assert_eq!(vm.nodes.live_count(), 0);
        assert_eq!(vm.nodes.shared_refs, 0);
    }

    #[test]
    fn cow_nested_dag_vsplit_unbox_and_flush_with_freed_slots() {
        // Exercises nested multi-level CoW `\copy`, freed-slot reuse, `\vsplit`,
        // and flushing all registers in mixed order without leaking nodes.
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        assert!(!vm.nodes.cow_box_sharing(), "default Vm must deep-copy");
        vm.nodes.set_cow_box_sharing(true);

        let a = vm.nodes.alloc(Node::Char {
            font: FontId(1),
            character: b'A',
        });
        let k = vm.nodes.alloc(Node::Kern {
            width: 4 * 65536,
            subtype: EXPLICIT,
        });
        let b = vm.nodes.alloc(Node::Char {
            font: FontId(1),
            character: b'B',
        });
        vm.nodes.set_link(a, Some(k));
        vm.nodes.set_link(k, Some(b));
        let b0 = vm.nodes.alloc(Node::HList(BoxNode {
            width: 20 * 65536,
            height: 10 * 65536,
            depth: 0,
            list: Some(a),
            ..BoxNode::empty(0)
        }));
        let c0a = vm.nodes.copy_node_list_for_tex(Some(b0)).unwrap();
        let c0b = vm.nodes.copy_node_list_for_tex(Some(b0)).unwrap();
        vm.nodes.set_link(c0a, Some(c0b));
        let b1 = vm.hpack(Some(c0a), 0, PackMode::Additional);
        let c1a = vm.nodes.copy_node_list_for_tex(Some(b1)).unwrap();
        let c1b = vm.nodes.copy_node_list_for_tex(Some(b1)).unwrap();
        vm.nodes.set_link(c1a, Some(c1b));
        let b2 = vm.vpack(Some(c1a), 0, PackMode::Additional, MAX_DIMEN);
        let b3 = vm.nodes.copy_node_list_for_tex(Some(b2)).unwrap();
        let c3 = vm.nodes.copy_node_list_for_tex(Some(b3)).unwrap();
        let c2 = vm.nodes.copy_node_list_for_tex(Some(b2)).unwrap();
        vm.nodes.set_link(c3, Some(c2));
        let b4 = vm.vpack(Some(c3), 0, PackMode::Additional, MAX_DIMEN);
        let b5 = vm.nodes.copy_node_list_for_tex(Some(b4)).unwrap();

        // Create freed slots before splitting to exercise free-list reuse.
        let garbage = vm.nodes.alloc(Node::Rule {
            width: 1,
            height: 1,
            depth: 0,
        });
        let b6 = vm.hpack(Some(garbage), 0, PackMode::Additional);
        vm.nodes.flush_node_list(Some(b6));

        vm.assign_box_reg(0, Some(b0), false);
        vm.assign_box_reg(1, Some(b1), false);
        vm.assign_box_reg(2, Some(b2), false);
        vm.assign_box_reg(3, Some(b3), false);
        vm.assign_box_reg(4, Some(b4), false);
        vm.assign_box_reg(5, Some(b5), false);
        assert!(vm.nodes.shared_refs >= 6);

        let split = vm.vsplit(5, 5 * 65536).expect("vsplit nested CoW box");
        vm.nodes.flush_node_list(Some(split));
        for reg in [5, 3, 1, 4, 2, 0] {
            vm.assign_box_reg(reg, None, false);
        }
        assert_eq!(vm.nodes.live_count(), 0);
        assert_eq!(vm.nodes.shared_refs, 0);
    }

    #[test]
    fn default_vm_deep_copies_without_cow_sharing() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        assert!(!vm.nodes.cow_box_sharing());
        let ch = vm.nodes.alloc(Node::Char {
            font: FontId(1),
            character: b'X',
        });
        let b0 = vm.nodes.alloc(Node::HList(BoxNode {
            width: 100,
            height: 50,
            depth: 0,
            list: Some(ch),
            ..BoxNode::empty(0)
        }));
        let b1 = vm.nodes.copy_node_list_for_tex(Some(b0)).unwrap();
        assert_eq!(vm.nodes.shared_refs, 0);
        assert!(vm.nodes.rc.is_empty());
        let l0 = match vm.nodes.get(b0) {
            Some(Node::HList(b)) => b.list.unwrap(),
            _ => panic!("expected HList"),
        };
        let l1 = match vm.nodes.get(b1) {
            Some(Node::HList(b)) => b.list.unwrap(),
            _ => panic!("expected HList"),
        };
        assert_ne!(l0, l1);
        if let Some(Node::Char { character, .. }) = vm.nodes.get_mut(l1) {
            *character = b'Z';
        }
        assert!(matches!(
            vm.nodes.get(l0),
            Some(Node::Char { character: b'X', .. })
        ));
        vm.nodes.flush_node_list(Some(b0));
        vm.nodes.flush_node_list(Some(b1));
        assert_eq!(vm.nodes.live_count(), 0);
    }
}
