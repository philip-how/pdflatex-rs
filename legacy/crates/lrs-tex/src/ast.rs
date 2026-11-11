use std::collections::HashMap;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// A dimension as written in the source.  Named lengths are resolved by the
/// layout engine so that `\parindent`, `\textwidth`, etc. behave dynamically.
#[derive(Clone, Debug)]
pub enum Length {
    Pt(f64),
    Em(f64),
    Ex(f64),
    Named(Rc<str>),
    /// A multiple of a named length, e.g. `0.4	extwidth`.
    Factor(f64, Rc<str>),
}

impl Length {
    pub const ZERO: Length = Length::Pt(0.0);
    pub fn pt(v: f64) -> Self {
        Length::Pt(v)
    }
    pub fn is_zero(&self) -> bool {
        matches!(self, Length::Pt(v) if *v == 0.0)
    }
}

impl PartialEq for Length {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Length::Pt(a), Length::Pt(b)) => a.to_bits() == b.to_bits(),
            (Length::Em(a), Length::Em(b)) => a.to_bits() == b.to_bits(),
            (Length::Ex(a), Length::Ex(b)) => a.to_bits() == b.to_bits(),
            (Length::Named(a), Length::Named(b)) => a == b,
            (Length::Factor(a, n), Length::Factor(b, m)) => a.to_bits() == b.to_bits() && n == m,
            _ => false,
        }
    }
}
impl Eq for Length {}
impl Hash for Length {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Length::Pt(v) => {
                0u8.hash(state);
                v.to_bits().hash(state);
            }
            Length::Em(v) => {
                1u8.hash(state);
                v.to_bits().hash(state);
            }
            Length::Ex(v) => {
                2u8.hash(state);
                v.to_bits().hash(state);
            }
            Length::Named(n) => {
                3u8.hash(state);
                n.hash(state);
            }
            Length::Factor(v, n) => {
                4u8.hash(state);
                v.to_bits().hash(state);
                n.hash(state);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FontFamily {
    Serif,
    Sans,
    Mono,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextStyle {
    pub family: FontFamily,
    pub bold: bool,
    pub italic: bool,
    pub smallcaps: bool,
    pub underline: bool,
    /// Font size in hundredths of a point.
    pub size: u16,
    pub color: u32,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            family: FontFamily::Serif,
            bold: false,
            italic: false,
            smallcaps: false,
            underline: false,
            size: 1000,
            color: 0,
        }
    }
}

impl TextStyle {
    pub fn size_pt(&self) -> f64 {
        self.size as f64 / 100.0
    }
    pub fn with_size(mut self, pt: f64) -> Self {
        self.size = (pt * 100.0).round().clamp(1.0, 60000.0) as u16;
        self
    }
    pub fn scaled(mut self, factor: f64) -> Self {
        self.size = ((self.size as f64 * factor).round() as u16).max(1);
        self
    }
    pub fn family(mut self, family: FontFamily) -> Self {
        self.family = family;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum RefKind {
    #[default]
    Ref,
    EqRef,
    PageRef,
    Cite,
    /// natbib author-year forms: parenthetical, textual, author-only, year-only.
    CiteParen,
    CiteText,
    CiteAuthor,
    CiteYear,
    Nameref,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Inline {
    Text {
        text: String,
        style: TextStyle,
    },
    Math(MathExpr),
    Space(Length),
    /// A glue node with explicit stretch/shrink (LaTeX's `\newblock`).
    StretchSpace {
        width: Length,
        stretch: Length,
        shrink: Length,
    },
    Kern(Length),
    /// A vertical skip (`\vspace`) inside running text.
    VSpace(Length),
    /// TeX's `\/`: insert the preceding character's italic correction.
    ItalicCorrection,
    /// An explicit penalty (e.g. the `\penalty1000` between citation
    /// entries).  The value follows TeX: >= 10000 forbids a break.
    Penalty(i32),
    Nbsp,
    HFill,
    PageNumber,
    LineBreak {
        extra: Length,
    },
    /// NIPS/ICLR style `\And`: starts the next author column.
    ColumnBreak,
    /// NIPS/ICLR style `\AND`: starts the next author row.
    RowBreak,
    Rule {
        width: Length,
        height: Length,
        depth: Length,
    },
    Image {
        path: String,
        width: Option<Length>,
        height: Option<Length>,
        /// Scale in thousandths (1000 = natural size).
        scale: u16,
        /// One-based PDF page number.
        page: u16,
        /// Crop in hundredths of a big point: left, bottom, right, top.
        trim: [i32; 4],
    },
    Footnote(usize),
    /// A `\footnotetext`: registers the note on this page without drawing a
    /// mark in the text.
    FootnoteMarkless(usize),
    Ref {
        key: String,
        kind: RefKind,
        /// Style current where the reference command appeared; synthesized
        /// citation text must inherit it (an 11pt body citation is not 10pt).
        style: TextStyle,
    },
    Link {
        url: String,
        children: Vec<Inline>,
    },
    Anchor(String),
    Superscript(Vec<Inline>),
    Subscript(Vec<Inline>),
    HBox(Vec<Inline>),
    Framed(Vec<Inline>),
    ColorBox {
        color: u32,
        children: Vec<Inline>,
    },
    Picture {
        width: Length,
        height: Length,
        items: Vec<PictureItem>,
    },
    Rotated {
        /// Rotation in thousandths of a degree.
        angle: i32,
        children: Vec<Inline>,
    },
    /// Raise (positive) or lower (negative) a box without changing its size,
    /// as in LaTeX's `\TeX`/`\LaTeX` logo composites.
    Raised {
        dy: Length,
        children: Vec<Inline>,
    },
    /// A zero-width legal breakpoint, used inside URLs.
    BreakOpportunity,
    /// \scalebox / \resizebox: scale the inner box uniformly to a target
    /// width/height (None means keep the aspect ratio, LaTeX's `!`).
    Scaled {
        /// Uniform scale in thousandths (\scalebox).
        factor: Option<i32>,
        width: Option<Length>,
        height: Option<Length>,
        children: Vec<Inline>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Align {
    Justify,
    Left,
    Right,
    Center,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Paragraph {
    pub id: u64,
    pub inlines: Vec<Inline>,
    pub align: Align,
    pub indent: bool,
    /// The paragraph is preceded by a blank line (a TeX `\par`).  A float
    /// between two paragraphs must not join them.
    pub break_before: bool,
    /// Left inset for every line (algorithmic indentation).
    pub left: Length,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Heading {
    pub level: u8,
    pub title: Vec<Inline>,
    /// Empty for starred headings.
    pub number: String,
    pub starred: bool,
    pub toc: bool,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MathRow {
    pub cells: Vec<MathExpr>,
    pub number: Option<String>,
    pub tag: Option<Vec<Inline>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DisplayMath {
    pub id: u64,
    pub rows: Vec<MathRow>,
    pub env: String,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ListBlock {
    pub kind: ListKind,
    pub items: Vec<ListItem>,
    /// enumitem's `leftmargin=...` override, if present.
    pub left_margin: Option<Length>,
    pub line: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListKind {
    Itemize,
    Enumerate,
    Description,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ListItem {
    pub label: Option<Vec<Inline>>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TheoremBlock {
    pub kind: String,
    pub title: Option<Vec<Inline>>,
    /// Empty for unnumbered theorems.
    pub number: String,
    pub body: Vec<Block>,
    pub line: u32,
    pub style: TheoremStyle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TheoremStyle {
    #[default]
    Plain,
    Definition,
    Remark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Placeholder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RuleWeight {
    None,
    Normal,
    Thick,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ColumnValign {
    #[default]
    Top,
    Center,
    Bottom,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ColumnSpec {
    pub align: ColumnAlign,
    pub valign: ColumnValign,
    pub width: Option<Length>,
    pub left_border: bool,
    pub right_border: bool,
    /// `@{}` on this column's outer edge suppresses the tabcolsep there.
    pub left_guard: bool,
    pub right_guard: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableCell {
    pub blocks: Vec<Block>,
    pub span: usize,
    pub align: Option<ColumnAlign>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableRow {
    pub cells: Vec<TableCell>,
    pub rule_above: RuleWeight,
    pub rule_below: RuleWeight,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableBlock {
    pub id: u64,
    pub columns: Vec<ColumnSpec>,
    pub rows: Vec<TableRow>,
    pub caption: Vec<Inline>,
    pub number: String,
    pub placement: String,
    pub wide: bool,
    pub line: u32,
    pub header_rows: usize,
    /// True when `\\caption` appeared before the tabular material.
    pub caption_above: bool,
    /// `\\resizebox{width}{!}{...}` target width, applied to the tabular
    /// material (not the caption).
    pub resize_width: Option<Length>,
    /// Font size of the tabular material at `\begin{tabular}` (e.g. 9pt
    /// after `\small`), used for the row strut.
    pub font_size: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FigureBlock {
    pub content: Vec<Block>,
    pub caption: Vec<Inline>,
    pub number: String,
    pub placement: String,
    pub wide: bool,
    /// Caption label: "Figure" or "Algorithm".
    pub caption_label: String,
    /// True when the caption is printed above the artwork.
    pub caption_above: bool,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BibEntry {
    pub key: String,
    pub label: Vec<Inline>,
    /// The `.bbl`'s optional `[author(year)]` label, retained even when the
    /// bibliography prints numeric labels so `\citet` can name the author.
    pub author_label: Option<Vec<Inline>>,
    /// True when the .bbl supplied an optional `[author(year)]` label.
    pub had_optional: bool,
    pub body: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Block {
    Paragraph(Paragraph),
    Heading(Heading),
    DisplayMath(DisplayMath),
    List(ListBlock),
    Quote(Vec<Block>),
    Abstract(Vec<Block>),
    Aligned {
        align: Align,
        blocks: Vec<Block>,
    },
    Table(TableBlock),
    /// Several tables typeset together inside one LaTeX float (multiple
    /// `\caption`s in a single `table` environment).
    TableGroup(Vec<TableBlock>),
    Verbatim {
        text: String,
        line: u32,
    },
    Theorem(TheoremBlock),
    Figure(FigureBlock),
    Title {
        line: u32,
    },
    /// CERN preprint cover page (preprintcover.sty).
    Cover {
        id: String,
        journal: String,
    },
    TableOfContents,
    Anchor(String),
    Bibliography {
        entries: Vec<BibEntry>,
        /// LaTeX's \itemsep for the thebibliography list.
        itemsep: Option<Length>,
        /// The bibliography is wrapped in \raggedright.
        ragged: bool,
    },
    Rule {
        width: Length,
        thickness: Length,
        space_before: Length,
        space_after: Length,
    },
    VSpace(Length),
    PageBreak {
        clear: bool,
    },
    SetColumns {
        columns: usize,
        line: u32,
    },
    /// `\pagenumbering{style}`: restart page numbering, keeping the style.
    PageNumbering {
        style: String,
        line: u32,
    },
    /// One or more pages from an external PDF (`\includepdf`).
    IncludePdf {
        path: String,
        first_page: u32,
        last_page: Option<u32>,
        line: u32,
    },
    Picture {
        width: Length,
        height: Length,
        items: Vec<PictureItem>,
        line: u32,
    },
    /// A subfigure/minipage box; consecutive boxes are arranged in a row.
    Subfigure {
        blocks: Vec<Block>,
        line: u32,
    },
    /// A `minipage` whose only content is a display.  LaTeX typesets the
    /// minipage as a vertically centered box, so the display is one
    /// unbreakable paragraph line rather than a top-level display.
    MiniPage {
        blocks: Vec<Block>,
        line: u32,
    },
    Row {
        blocks: Vec<Block>,
        line: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PictureItem {
    Line {
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        thickness: i32,
        /// Direction argument of \\line/\\vector, and its length in
        /// deci-points (used to select LINE10 glyphs).
        dir_x: i32,
        dir_y: i32,
        length: i32,
        vector: bool,
        color: u32,
    },
    Circle {
        x: i32,
        y: i32,
        diameter: i32,
        color: u32,
    },
    Fill {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        color: u32,
    },
    Text {
        x: i32,
        y: i32,
        /// Explicit \makebox width/height in deci-points (0 = natural).
        width: i32,
        height: i32,
        inlines: Vec<Inline>,
    },
}

#[derive(Clone, Debug, Default)]
pub struct Metadata {
    pub class: String,
    pub class_options: Vec<String>,
    pub title: Vec<Inline>,
    pub author: Vec<Inline>,
    pub date: Vec<Inline>,
    pub has_date: bool,
    pub abstract_text: Vec<Block>,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Footnote {
    pub blocks: Vec<Block>,
    pub number: u32,
    /// Explicit marker (title/author \thanks notes use symbols and do not
    /// advance the footnote counter).
    pub mark: Option<String>,
    pub line: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Document {
    pub blocks: Vec<Block>,
    pub meta: Metadata,
    pub footnotes: Vec<Footnote>,
    /// Label name -> resolved number (or page, filled by the engine later).
    pub labels: HashMap<String, LabelInfo>,
    /// Bibliography keys in declaration order.
    pub citations: Vec<String>,
    pub line_count: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct LabelInfo {
    pub number: Option<String>,
    pub page: Option<u32>,
    pub kind: RefKind,
}

// ---------------------------------------------------------------------------
// Mathematics
// ---------------------------------------------------------------------------

pub type MathExpr = Vec<MathNode>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AtomClass {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    Inner,
    Fence,
}

impl AtomClass {
    pub fn spacing_class(self) -> AtomClass {
        match self {
            AtomClass::Fence => AtomClass::Ord,
            other => other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MathAlphabet {
    /// Upright latin/greek (math roman).
    Normal,
    Italic,
    Bold,
    BoldItalic,
    Sans,
    Mono,
    Script,
    Fraktur,
    DoubleStruck,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MathSymbol {
    pub ch: char,
    pub class: AtomClass,
    pub alphabet: MathAlphabet,
    /// Optional literal text for symbols that the font lacks (used as fallback).
    pub fallback: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MathStyle {
    Display,
    Text,
    Script,
    ScriptScript,
}

impl MathStyle {
    pub fn next_script(self) -> Self {
        match self {
            MathStyle::Display | MathStyle::Text => MathStyle::Script,
            MathStyle::Script | MathStyle::ScriptScript => MathStyle::ScriptScript,
        }
    }
    pub fn script_scale(self) -> f64 {
        match self {
            MathStyle::Display | MathStyle::Text => 1.0,
            MathStyle::Script => 0.7,
            MathStyle::ScriptScript => 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Limits {
    Auto,
    Yes,
    No,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AccentKind {
    Hat,
    WideHat,
    Bar,
    Tilde,
    WideTilde,
    Dot,
    Ddot,
    Dddot,
    Vec,
    Check,
    Breve,
    Acute,
    Grave,
    Overline,
    Underline,
    Overbrace,
    Underbrace,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MathNode {
    Symbol(MathSymbol),
    Text(String),
    /// Text inside math that carries a text style (\textsc, \textbf, ...).
    TextStyled {
        text: String,
        family: u8,
        bold: bool,
        smallcaps: bool,
    },
    Row(Vec<MathNode>),
    Class {
        class: AtomClass,
        body: Box<MathNode>,
    },
    Boxed(Box<MathNode>),
    Frac {
        num: Box<MathNode>,
        den: Box<MathNode>,
        bar: bool,
        style: FracStyle,
    },
    Sqrt {
        index: Option<Box<MathNode>>,
        body: Box<MathNode>,
    },
    Script {
        base: Box<MathNode>,
        sup: Option<Box<MathNode>>,
        sub: Option<Box<MathNode>>,
        primes: u8,
    },
    Delim {
        left: Delimiter,
        right: Delimiter,
        body: Box<MathNode>,
    },
    ScaledDelim {
        delim: Delimiter,
        size: u8,
    },
    BigOp {
        ch: char,
        limits: Limits,
    },
    Op {
        text: String,
        limits: Limits,
        class: AtomClass,
    },
    Accent {
        kind: AccentKind,
        body: Box<MathNode>,
    },
    UnderOver {
        kind: AccentKind,
        body: Box<MathNode>,
        under: Option<Box<MathNode>>,
        over: Option<Box<MathNode>>,
    },
    Matrix {
        kind: MatrixKind,
        rows: Vec<Vec<MathNode>>,
        cols: Vec<ColumnAlign>,
        /// Extra vertical skip after each row (`\\[len]`), one per row.
        row_skips: Vec<Length>,
    },
    Style {
        style: MathStyle,
        body: Box<MathNode>,
    },
    Styled {
        alphabet: MathAlphabet,
        body: Box<MathNode>,
    },
    Space(MathSpace),
    Rule {
        width: Length,
        height: Length,
        depth: Length,
    },
    Phantom {
        kind: PhantomKind,
        body: Box<MathNode>,
    },
    Not(Box<MathNode>),
    Raise {
        dy: Length,
        body: Box<MathNode>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FracStyle {
    Normal,
    Display,
    Text,
    Script,
    ScriptScript,
    NoBar,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Delimiter {
    Empty,
    Char(char),
    /// A named delimiter that may not have a direct mapping (e.g. \lVert).
    Named(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MatrixKind {
    Plain,
    Paren,
    Bracket,
    Brace,
    VBar,
    DoubleVBar,
    Cases,
    Aligned,
    Gathered,
    Small,
    Substack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ColumnAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MathSpace {
    Thin,
    Medium,
    Thick,
    NegativeThin,
    NegativeMedium,
    NegativeThick,
    Quad,
    QQuad,
    Custom(i32), // in 1/1000 em
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PhantomKind {
    Full,
    Horizontal,
    Vertical,
}

impl fmt::Display for Length {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Length::Pt(v) => write!(f, "{v}pt"),
            Length::Em(v) => write!(f, "{v}em"),
            Length::Ex(v) => write!(f, "{v}ex"),
            Length::Named(n) => write!(f, "\\{n}"),
            Length::Factor(v, n) => write!(f, "{v}\\{n}"),
        }
    }
}

/// Compute stable ids for paragraphs and display equations.  The id is derived
/// from content plus an occurrence counter so cache entries survive edits
/// elsewhere in the document.
pub fn assign_ids(blocks: &mut [Block]) {
    let mut seen: HashMap<u64, u32> = HashMap::new();
    assign_ids_inner(blocks, &mut seen);
}

fn id_for(content: &impl Hash, seen: &mut HashMap<u64, u32>) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    let mut h = DefaultHasher::new();
    content.hash(&mut h);
    let base = h.finish();
    let n = seen.entry(base).or_insert(0);
    let id = base ^ ((*n as u64).wrapping_mul(0x9E3779B97F4A7C15));
    *n += 1;
    id
}

fn assign_ids_inner(blocks: &mut [Block], seen: &mut HashMap<u64, u32>) {
    for block in blocks {
        match block {
            Block::Paragraph(p) => {
                let content = (&p.inlines, p.align, p.indent);
                p.id = id_for(&content, seen);
            }
            Block::DisplayMath(d) => {
                d.id = id_for(&(&d.rows, &d.env), seen);
            }
            Block::List(l) => {
                for item in &mut l.items {
                    assign_ids_inner(&mut item.blocks, seen);
                }
            }
            Block::Quote(b) | Block::Abstract(b) => assign_ids_inner(b, seen),
            Block::Aligned { blocks, .. } => assign_ids_inner(blocks, seen),
            Block::MiniPage { blocks, .. } => assign_ids_inner(blocks, seen),
            Block::Table(t) => {
                t.id = id_for(&(&t.columns, &t.rows), seen);
                for row in &mut t.rows {
                    for cell in &mut row.cells {
                        assign_ids_inner(&mut cell.blocks, seen);
                    }
                }
            }
            Block::Theorem(t) => assign_ids_inner(&mut t.body, seen),
            Block::Figure(f) => assign_ids_inner(&mut f.content, seen),
            Block::Bibliography { entries, .. } => {
                for e in entries {
                    assign_ids_inner(&mut e.body, seen);
                }
            }
            _ => {}
        }
    }
}

/// Walk every inline sequence in the document, in document order.
pub fn walk_inlines_mut(doc: &mut Document, f: &mut impl FnMut(&mut Vec<Inline>)) {
    fn block_list(blocks: &mut [Block], f: &mut impl FnMut(&mut Vec<Inline>)) {
        for b in blocks {
            match b {
                Block::Paragraph(p) => f(&mut p.inlines),
                Block::Heading(h) => f(&mut h.title),
                Block::DisplayMath(d) => {
                    for row in &mut d.rows {
                        if let Some(tag) = &mut row.tag {
                            f(tag);
                        }
                    }
                }
                Block::List(l) => {
                    for item in &mut l.items {
                        if let Some(label) = &mut item.label {
                            f(label);
                        }
                        block_list(&mut item.blocks, f);
                    }
                }
                Block::Quote(v) | Block::Abstract(v) => block_list(v, f),
                Block::Aligned { blocks, .. } => block_list(blocks, f),
                Block::MiniPage { blocks, .. } => block_list(blocks, f),
                Block::Table(t) => {
                    f(&mut t.caption);
                    for row in &mut t.rows {
                        for cell in &mut row.cells {
                            block_list(&mut cell.blocks, f);
                        }
                    }
                }
                Block::TableGroup(tables) => {
                    for t in tables {
                        f(&mut t.caption);
                        for row in &mut t.rows {
                            for cell in &mut row.cells {
                                block_list(&mut cell.blocks, f);
                            }
                        }
                    }
                }
                Block::Theorem(t) => {
                    if let Some(title) = &mut t.title {
                        f(title);
                    }
                    block_list(&mut t.body, f);
                }
                Block::Figure(fig) => {
                    f(&mut fig.caption);
                    block_list(&mut fig.content, f);
                }
                Block::Bibliography { entries, .. } => {
                    for e in entries {
                        f(&mut e.label);
                        block_list(&mut e.body, f);
                    }
                }
                _ => {}
            }
        }
    }
    block_list(&mut doc.blocks, f);
    for note in &mut doc.footnotes {
        block_list(&mut note.blocks, f);
    }
    f(&mut doc.meta.title);
    f(&mut doc.meta.author);
    f(&mut doc.meta.date);
}
