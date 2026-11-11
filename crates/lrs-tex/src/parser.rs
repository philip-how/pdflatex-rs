//! LaTeX document parser.
//!
//! The parser consumes the streaming macro expander and builds a layout-ready
//! AST.  It deliberately implements LaTeX's document-level semantics (implicit
//! paragraphs, section counters, list nesting, display math) rather than trying
//! to interpret TeX's stomach.

use crate::ast::*;
use crate::diag::Diagnostics;
use crate::expander::Expander;
use crate::lexer::lex;
use crate::math;
use crate::symbols;
use crate::token::{Cat, Token, TokenKind, tokens_to_string};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct ParseOptions {
    pub base_font_size: f64,
    pub text_width: f64,
    pub text_height: f64,
    pub margin_left: f64,
    pub margin_top: f64,
    /// Honour optional `\bibitem[author(year)]{...}` labels (natbib's
    /// author-year mode) instead of ignoring them and numbering entries.
    pub bibitem_labels: bool,
    /// natbib's author-year mode prints no label at the start of an entry;
    /// the optional label is only a citation key.  Standard LaTeX and
    /// numeric bibliographies print `[n]` or the optional label itself.
    pub bibitem_print_labels: bool,
    /// Size declarations overridden by document styles, e.g. naaclhlt2019
    /// redefines \small as 9pt instead of size11.clo's 10pt.
    pub size_overrides: Vec<(String, f64)>,
    /// The document has a single text column.  Leading inline groups then
    /// join the following paragraph; in two-column classes a leading group
    /// can be a whole block wrapper.
    pub single_column: bool,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            base_font_size: 10.0,
            text_width: 345.0,
            text_height: 550.0,
            margin_left: 134.0,
            margin_top: 88.0,
            bibitem_labels: false,
            bibitem_print_labels: true,
            size_overrides: Vec::new(),
            single_column: true,
        }
    }
}

/// Rewrite `tabbing` bodies at the source level: drop the `\kill` line,
/// measure its stops, and replace each `\tab` with the corresponding
/// horizontal advance.  The kill line is replaced by a comment so line
/// numbers in diagnostics are unchanged.
fn prepare_tabbing(source: &str) -> String {
    if !source.contains("\\begin{tabbing}") {
        return source.to_string();
    }
    let mut out = String::with_capacity(source.len());
    let mut in_tab = false;
    let mut kill_seen = false;
    let mut stops: Vec<f64> = Vec::new();
    for line in source.split_inclusive('\n') {
        if !in_tab {
            if line.contains("\\begin{tabbing}") {
                in_tab = true;
                kill_seen = false;
                stops.clear();
            }
            out.push_str(line);
            continue;
        }
        if !kill_seen {
            if line.contains("\\kill") {
                let body = line.split("\\kill").next().unwrap_or("");
                for (i, seg) in body.split("\\=").enumerate() {
                    let mut n = 0usize;
                    let mut it = seg.chars().peekable();
                    while let Some(c) = it.next() {
                        if c == '\\' && it.peek() == Some(&' ') {
                            it.next();
                            n += 1;
                        } else if c == ' ' {
                            n += 1;
                        }
                    }
                    // The space after a previous \= is gobbled, but the
                    // leading spaces of the kill line set an absolute stop
                    // from the tabbing list's (negative) left edge.
                    let count = if i == 0 { n } else { n.saturating_sub(1) };
                    stops.push(count as f64 * 0.525);
                }
                out.push_str("%\n");
                kill_seen = true;
                continue;
            }
            // No kill line: leave the content alone.
            out.push_str(line);
            continue;
        }
        if line.contains("\\end{tabbing}") {
            in_tab = false;
            out.push_str(line);
            continue;
        }
        let mut rewritten = String::with_capacity(line.len());
        let mut rest = line;
        let mut tab_index = 0usize;
        while let Some(pos) = rest.find("\\tab") {
            rewritten.push_str(&rest[..pos]);
            let after = &rest[pos + 4..];
            let stop = stops
                .get(tab_index.min(stops.len().saturating_sub(1)))
                .copied()
                .unwrap_or(0.0);
            rewritten.push_str(&format!("\\hspace{{{stop}em}}"));
            tab_index += 1;
            // A control word gobbles one following space.
            rest = after.strip_prefix(' ').unwrap_or(after);
        }
        rewritten.push_str(rest);
        out.push_str(&rewritten);
    }
    out
}

pub fn parse(source: &str, mut options: ParseOptions) -> (Document, Diagnostics) {
    let (class_name, class_options) = scan_documentclass(source);
    if class_options.iter().any(|o| o == "11pt") {
        options.base_font_size = 10.95;
        options.text_width = 360.0;
    } else if class_options.iter().any(|o| o == "12pt") {
        options.base_font_size = 12.0;
        options.text_width = 390.0;
    }
    let prepared_source = prepare_tabbing(source);
    let (tokens, mut lex_diags) = lex(&prepared_source);
    let mut ex = Expander::new(tokens);
    ex.class_name = class_name;
    ex.class_options = class_options;
    ex.base_font_size = options.base_font_size;
    ex.text_width = options.text_width;
    ex.text_height = options.text_height;
    ex.margin_left = options.margin_left;
    ex.margin_top = options.margin_top;
    // Chaptered classes reset sections on a new chapter.
    if ex.class_name == "book" || ex.class_name == "report" {
        ex.counters.values.entry("chapter".into()).or_insert(0);
        ex.counters
            .resets
            .entry("chapter".into())
            .or_default()
            .push("section".into());
        if let Some((tokens, _)) = Some(lex("\\arabic{chapter}")) {
            ex.macros.insert(
                "thechapter".into(),
                crate::expander::MacroDef {
                    params: 0,
                    default: None,
                    body: tokens,
                    scope: 0,
                    global: true,
                },
            );
        }
    }
    let mut p = Parser {
        ex,
        diags: Diagnostics::new(),
        base_size: options.base_font_size,
        class_size: options.base_font_size,
        default_style: TextStyle::default().with_size(options.base_font_size),
        align: Align::Justify,
        next_indent: true,
        saw_par: false,
        after_display: false,
        footnotes: Vec::new(),
        labels: HashMap::new(),
        citations: Vec::new(),
        last_number: None,
        appendix: false,
        list_depth: 0,
        meta: Metadata::default(),
        bib_itemsep: None,
        cover_requested: false,
        cover_id: String::new(),
        cover_journal: String::new(),
        thanks_index: 0,
        thanks_notes: Vec::new(),
        picture_unit: 1.0,
        float_caption: Vec::new(),
        float_captions: Vec::new(),
        float_content_seen: false,
        float_caption_above: false,
        float_number: String::new(),
        float_starred: false,
        in_float: None,
        line_count: source.lines().count() as u32,
        ops: 0,
        bibitem_labels: options.bibitem_labels,
        bibitem_print_labels: options.bibitem_print_labels,
        size_overrides: options.size_overrides,
        single_column: options.single_column,
        column_types: HashMap::new(),
        colors: HashMap::new(),
    };
    p.ex.set_counter("secnumdepth", 3);
    p.meta.class = p.ex.class_name.clone();
    p.meta.class_options = p.ex.class_options.clone();
    p.ex.define_simple_macro("arraystretch", "1");
    p.ex.define_simple_macro("baselinestretch", "1");
    let (mut blocks, stop) = p.parse_blocks(Term::Top);
    if !matches!(stop, BlockStop::Eof | BlockStop::EndEnv(_)) {
        // A stray \item at top level is recoverable.
        if matches!(stop, BlockStop::Item) {
            blocks.push(Block::VSpace(Length::Pt(0.0)));
        }
    }
    p.ex.finish_environment_check();
    if p.meta.class != "elsarticle" && !p.meta.has_date && p.meta.date.is_empty() {
        p.meta.date = vec![Inline::Text {
            text: current_date(),
            style: TextStyle::default().with_size(options.base_font_size),
        }];
    }
    p.ex.set_counter("secnumdepth", 3);
    p.meta.class = p.ex.class_name.clone();
    p.meta.class_options = p.ex.class_options.clone();
    blocks = merge_float_paragraphs(blocks);
    blocks = merge_leadin_paragraphs(blocks);
    blocks = group_subfigures(blocks);
    assign_ids(&mut blocks);
    let doc = Document {
        blocks,
        meta: p.meta,
        footnotes: p.footnotes,
        labels: p.labels,
        citations: p.citations,
        line_count: p.line_count,
    };
    lex_diags.extend(std::mem::take(&mut p.diags));
    lex_diags.extend(p.ex.take_diagnostics());
    (doc, lex_diags)
}

#[derive(Clone, Debug)]
enum Term {
    Top,
    Group,
    Env(String),
}

#[derive(Clone, Debug)]
enum BlockStop {
    Eof,
    EndGroup,
    EndEnv(#[allow(dead_code)] String),
    Item,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InlineStop {
    Paragraph,
    Group,
    Cell,
    Bracket,
    Algorithmic,
}

struct Parser {
    ex: Expander,
    diags: Diagnostics,
    base_size: f64,
    class_size: f64,
    default_style: TextStyle,
    align: Align,
    next_indent: bool,
    /// A blank line (`\par`) was consumed since the last block.
    saw_par: bool,
    /// The last block was display math; a blank line after it starts an
    /// indented paragraph, but text immediately after it does not.
    after_display: bool,
    footnotes: Vec<Footnote>,
    labels: HashMap<String, LabelInfo>,
    citations: Vec<String>,
    last_number: Option<String>,
    appendix: bool,
    list_depth: usize,
    meta: Metadata,
    bib_itemsep: Option<Length>,
    cover_requested: bool,
    cover_id: String,
    cover_journal: String,
    thanks_index: usize,
    thanks_notes: Vec<(Vec<Block>, usize)>,
    picture_unit: f64,
    float_caption: Vec<Inline>,
    /// Every `\caption` inside the current float, with the number of
    /// content blocks seen when it was parsed.
    float_captions: Vec<(usize, Vec<Inline>, String, bool, bool)>,
    float_content_seen: bool,
    float_caption_above: bool,
    float_number: String,
    float_starred: bool,
    in_float: Option<String>,
    line_count: u32,
    ops: usize,
    bibitem_labels: bool,
    bibitem_print_labels: bool,
    size_overrides: Vec<(String, f64)>,
    single_column: bool,
    column_types: HashMap<char, (usize, String)>,
    colors: HashMap<String, u32>,
}

impl Parser {
    fn command_size(&self, name: &str) -> Option<f64> {
        self.size_overrides
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, size)| *size)
            .or_else(|| symbols::latex_size(name, self.class_size))
    }

    fn warn(&mut self, line: u32, msg: impl Into<String>) {
        self.diags.warning(line, 1, msg);
    }

    fn tick(&mut self, line: u32) {
        self.ops += 1;
        if std::env::var("LRS_TRACE_PARSE").is_ok() && self.ops % 1000 == 0 {
            eprintln!("parser ops {} at line {}", self.ops, line);
        }
    }

    // ------------------------------------------------------------------
    // Blocks
    // ------------------------------------------------------------------

    fn inlines_from_tokens(&mut self, tokens: Vec<Token>, style: TextStyle) -> Vec<Inline> {
        let old = std::mem::replace(&mut self.ex, Expander::new(tokens));
        let mut s = style;
        let out = self.parse_inlines(InlineStop::Paragraph, &mut s);
        self.ex = old;
        out
    }

    fn algorithm_line(
        &self,
        blocks: &mut Vec<Block>,
        indent: f64,
        mut inlines: Vec<Inline>,
        line: u32,
    ) {
        trim_inlines(&mut inlines);
        if inlines.is_empty() {
            return;
        }
        blocks.push(Block::Paragraph(Paragraph {
            id: 0,
            inlines,
            align: Align::Left,
            indent: false,
            break_before: false,
            left: Length::Pt(indent),
            line,
        }));
    }

    fn algorithm_keyword(&self, text: &str) -> Inline {
        let mut style = self.default_style;
        style.bold = true;
        Inline::Text {
            text: text.into(),
            style,
        }
    }

    fn parse_algorithmic(&mut self, line: u32, blocks: &mut Vec<Block>) {
        // algorithmic's top-level blocks are indented by \algorithmicindent
        // (1em); nested FOR/WHILE/IF add another em.
        let mut indent = self.base_size;
        let mut style = self.default_style;
        loop {
            let current = self.parse_inlines(InlineStop::Algorithmic, &mut style);
            if !current.is_empty() {
                self.algorithm_line(blocks, indent, current, line);
            }
            let Some(tok) = self.ex.next() else { break };
            let TokenKind::Control(name) = &tok.kind else {
                // A stray end-group closes the brace around a STATE body.
                if tok.is_end_group() {
                    continue;
                }
                break;
            };
            match &**name {
                "end" => {
                    let env = self.read_env_name().unwrap_or_default();
                    if env.starts_with("algorithmic") {
                        break;
                    }
                }
                "STATE" | "LOOP" | "ENDLOOP" => {}
                "[" => {
                    let tokens = self.collect_until_control("]", line);
                    blocks.push(self.build_display_math(tokens, "displaymath", line));
                }
                "FOR" | "WHILE" => {
                    let head = if &**name == "FOR" { "for " } else { "while " };
                    let cond = self.ex.read_group().unwrap_or_default();
                    let mut l = vec![self.algorithm_keyword(head)];
                    l.extend(self.inlines_from_tokens(cond, style));
                    l.push(self.algorithm_keyword(" do"));
                    self.algorithm_line(blocks, indent, l, line);
                    indent += self.base_size;
                }
                "ENDFOR" | "ENDWHILE" => {
                    indent = (indent - self.base_size).max(0.0);
                    let word = if &**name == "ENDFOR" {
                        "end for"
                    } else {
                        "end while"
                    };
                    self.algorithm_line(blocks, indent, vec![self.algorithm_keyword(word)], line);
                }
                "IF" => {
                    let cond = self.ex.read_group().unwrap_or_default();
                    let mut l = vec![self.algorithm_keyword("if ")];
                    l.extend(self.inlines_from_tokens(cond, style));
                    l.push(self.algorithm_keyword(" then"));
                    self.algorithm_line(blocks, indent, l, line);
                    indent += self.base_size;
                }
                "ELSIF" => {
                    indent = (indent - self.base_size).max(0.0);
                    let cond = self.ex.read_group().unwrap_or_default();
                    let mut l = vec![self.algorithm_keyword("else if ")];
                    l.extend(self.inlines_from_tokens(cond, style));
                    l.push(self.algorithm_keyword(" then"));
                    self.algorithm_line(blocks, indent, l, line);
                    indent += self.base_size;
                }
                "ELSE" => {
                    indent = (indent - self.base_size).max(0.0);
                    self.algorithm_line(blocks, indent, vec![self.algorithm_keyword("else")], line);
                    indent += self.base_size;
                }
                "ENDIF" => {
                    indent = (indent - self.base_size).max(0.0);
                    self.algorithm_line(
                        blocks,
                        indent,
                        vec![self.algorithm_keyword("end if")],
                        line,
                    );
                }
                "REPEAT" => {
                    self.algorithm_line(
                        blocks,
                        indent,
                        vec![self.algorithm_keyword("repeat")],
                        line,
                    );
                    indent += self.base_size;
                }
                "UNTIL" => {
                    indent = (indent - self.base_size).max(0.0);
                    let cond = self.ex.read_group().unwrap_or_default();
                    let mut l = vec![self.algorithm_keyword("until ")];
                    l.extend(self.inlines_from_tokens(cond, style));
                    self.algorithm_line(blocks, indent, l, line);
                }
                "REQUIRE" | "ENSURE" => {
                    let cond = self.ex.read_group().unwrap_or_default();
                    let word = if &**name == "REQUIRE" {
                        "Require: "
                    } else {
                        "Ensure: "
                    };
                    let mut l = vec![self.algorithm_keyword(word)];
                    l.extend(self.inlines_from_tokens(cond, style));
                    self.algorithm_line(blocks, indent, l, line);
                }
                "RETURN" => {
                    let mut l = vec![self.algorithm_keyword("return ")];
                    let rest = self.parse_inlines(InlineStop::Algorithmic, &mut style);
                    l.extend(rest);
                    self.algorithm_line(blocks, indent, l, line);
                }
                "label" => {
                    let _ = self.ex.read_group();
                }
                _ => {}
            }
        }
    }

    fn parse_blocks(&mut self, term: Term) -> (Vec<Block>, BlockStop) {
        let saved_align = self.align;
        let saved_indent = self.next_indent;
        let saved_style = self.default_style;
        let result = self.parse_blocks_scoped(term.clone());
        if !matches!(term, Term::Top) {
            self.align = saved_align;
            self.next_indent = saved_indent;
            self.default_style = saved_style;
        }
        result
    }

    fn parse_blocks_scoped(&mut self, term: Term) -> (Vec<Block>, BlockStop) {
        let mut blocks = Vec::new();
        loop {
            let Some(tok) = self.ex.next() else {
                return (blocks, BlockStop::Eof);
            };
            self.tick(tok.line);
            if tok.is_space() {
                continue;
            }
            if tok.is_control("par") {
                self.saw_par = true;
                // A blank line after display math starts an indented
                // paragraph; elsewhere the pending indent state is kept
                // (a heading suppresses it, the document start keeps it).
                if self.after_display {
                    self.next_indent = true;
                    self.after_display = false;
                }
                continue;
            }
            if tok.is_end_group() {
                if matches!(term, Term::Group) {
                    return (blocks, BlockStop::EndGroup);
                }
                self.warn(tok.line, "unmatched '}'");
                continue;
            }
            if tok.is_begin_group() {
                // A group at the start of a paragraph is inline material
                // ({\bf ...}, {\it ...}) and joins the following text, as in
                // TeX.  Only groups that begin with a block command are laid
                // out as their own block.
                let (block_group, style_group) = match self.ex.peek_non_space() {
                    Some(next) => match &next.kind {
                        TokenKind::Control(name) => (
                            is_paragraph_breaker(name)
                                || matches!(&**name, "centering" | "raggedright" | "raggedleft"),
                            matches!(
                                &**name,
                                "sc" | "it"
                                    | "bf"
                                    | "em"
                                    | "rm"
                                    | "sf"
                                    | "tt"
                                    | "sl"
                                    | "small"
                                    | "footnotesize"
                                    | "scriptsize"
                                    | "tiny"
                                    | "large"
                                    | "Large"
                                    | "LARGE"
                                    | "huge"
                                    | "Huge"
                                    | "normalsize"
                                    | "bfseries"
                                    | "itshape"
                                    | "scshape"
                                    | "slshape"
                                    | "upshape"
                                    | "rmfamily"
                                    | "sffamily"
                                    | "ttfamily"
                                    | "mdseries"
                            ),
                        ),
                        _ => (false, false),
                    },
                    None => (true, false),
                };
                if !block_group && self.single_column && style_group {
                    // `{\tt\begin{tabbing}...}` applies the declaration to
                    // a block environment, so it must not be parsed as an
                    // inline paragraph that stops at `\begin`.
                    let saved_style = self.default_style;
                    let mut style = self.default_style;
                    let mut consumed = Vec::new();
                    loop {
                        let Some(next) = self.ex.peek_non_space() else {
                            break;
                        };
                        let TokenKind::Control(name) = &next.kind else {
                            break;
                        };
                        let Some((family, bold, italic, smallcaps, underline)) =
                            symbols::declaration_style(name)
                        else {
                            break;
                        };
                        self.ex.next_non_space();
                        style.family = match family {
                            1 => FontFamily::Sans,
                            2 => FontFamily::Mono,
                            _ => FontFamily::Serif,
                        };
                        style.bold = bold;
                        style.italic = italic;
                        style.smallcaps = smallcaps;
                        style.underline = underline;
                        consumed.push(next);
                    }
                    let begins_block = consumed
                        .iter()
                        .any(|t| matches!(&t.kind, TokenKind::Control(n) if &**n == "begin"))
                        || self.ex.peek_non_space().is_some_and(
                            |t| matches!(&t.kind, TokenKind::Control(n) if &**n == "begin"),
                        );
                    if begins_block {
                        self.default_style = style;
                        let (inner, _) = self.parse_blocks(Term::Group);
                        self.default_style = saved_style;
                        blocks.extend(inner);
                        continue;
                    }
                    for t in consumed.into_iter().rev() {
                        self.ex.unread(t);
                    }
                    self.ex.unread(tok.clone());
                    if let Some(p) = self.parse_paragraph(tok.line) {
                        blocks.push(Block::Paragraph(p));
                    }
                    continue;
                }
                self.ex.begin_scope();
                let (inner, _) = self.parse_blocks(Term::Group);
                self.ex.end_scope();
                blocks.extend(inner);
                continue;
            }
            if tok.is_char('$') {
                let next = self.ex.next();
                if next.as_ref().is_some_and(|t| t.is_char('$')) {
                    let tokens = self.collect_until_display_dollar(tok.line);
                    blocks.push(self.build_display_math(tokens, "displaymath", tok.line));
                    self.next_indent = false;
                    continue;
                }
                if let Some(n) = next {
                    self.ex.unread(n);
                }
                self.ex.unread(tok.clone());
                if let Some(p) = self.parse_paragraph(tok.line) {
                    blocks.push(Block::Paragraph(p));
                }
                continue;
            }
            match &tok.kind {
                TokenKind::Verbatim(text) => {
                    blocks.push(Block::Verbatim {
                        text: text.to_string(),
                        line: tok.line,
                    });
                    continue;
                }
                TokenKind::Control(name) => {
                    if &**name == "end" {
                        let env = self.read_env_name().unwrap_or_default();
                        match &term {
                            Term::Env(expected) if expected == &env => {
                                return (blocks, BlockStop::EndEnv(env));
                            }
                            Term::Top if env == "document" => {
                                return (blocks, BlockStop::EndEnv(env));
                            }
                            _ => {
                                self.warn(
                                    tok.line,
                                    format!("\\end{{{env}}} does not match the open environment"),
                                );
                                continue;
                            }
                        }
                    }
                    if &**name == "item" || &**name == "bibitem" {
                        self.ex.unread(tok);
                        return (blocks, BlockStop::Item);
                    }
                    if self.handle_block_command(&name, tok.line, &mut blocks) {
                        continue;
                    }
                    self.ex.unread(tok.clone());
                    if let Some(p) = self.parse_paragraph(tok.line) {
                        blocks.push(Block::Paragraph(p));
                    }
                    continue;
                }
                _ => {
                    self.ex.unread(tok.clone());
                    if let Some(p) = self.parse_paragraph(tok.line) {
                        blocks.push(Block::Paragraph(p));
                    }
                }
            }
        }
    }

    fn handle_block_command(&mut self, name: &str, line: u32, blocks: &mut Vec<Block>) -> bool {
        match name {
            "part" | "chapter" | "section" | "subsection" | "subsubsection" | "paragraph"
            | "subparagraph" => {
                self.section_command(name, line, blocks);
                true
            }
            "begin" => {
                self.begin_environment(line, blocks);
                true
            }
            "documentclass" | "usepackage" => true,
            "documentstyle" => {
                let _ = self.ex.read_optional_group();
                let _ = self.ex.read_group();
                true
            }
            "numberwithin" => {
                let counter = self.read_group_string(line).unwrap_or_default();
                let within = self.read_group_string(line).unwrap_or_default();
                if !counter.trim().is_empty() && !within.trim().is_empty() {
                    self.ex.number_within(counter.trim(), within.trim());
                }
                true
            }
            "title" => {
                self.meta.title = self.parse_arg_inlines(self.default_style);
                true
            }
            "author" => {
                // article.cls sets the author block in \large; keep that
                // size so inline declarations such as \normalsize or
                // \footnotesize inside the author group remain relative.
                let style = self.default_style.with_size(
                    symbols::latex_size("large", self.class_size).unwrap_or(self.base_size * 1.2),
                );
                self.meta.author = self.parse_arg_inlines(style);
                true
            }
            "date" => {
                self.meta.date = self.parse_arg_inlines(self.default_style);
                self.meta.has_date = true;
                true
            }
            "maketitle" => {
                blocks.push(Block::Title { line });
                true
            }
            "tableofcontents" => {
                blocks.push(Block::TableOfContents);
                true
            }
            "listoffigures" | "listoftables" => {
                self.warn(line, format!("\\{name} is not implemented; ignoring"));
                true
            }
            "appendix" => {
                self.appendix = true;
                self.ex.set_counter("section", 0);
                self.ex.set_counter("subsection", 0);
                self.ex.define_simple_macro("thesection", "\\Alph{section}");
                self.last_number = None;
                true
            }
            "resizebox" | "resizebox*" if self.in_float.is_some() => {
                let raw_w = self.read_group_string(line).unwrap_or_default();
                let _raw_h = self.read_group_string(line).unwrap_or_default();
                let target = if raw_w.trim() == "!" {
                    None
                } else {
                    Some(parse_length_string(&raw_w))
                };
                self.ex.next_non_space();
                self.ex.begin_scope();
                let (mut inner, _) = self.parse_blocks(Term::Group);
                self.ex.end_scope();
                if let Some(mut t) = extract_first_table(&mut inner) {
                    t.resize_width = target;
                    blocks.push(Block::Table(t));
                }
                blocks.extend(inner);
                true
            }
            "noindent" => {
                self.next_indent = false;
                true
            }
            "indent" => {
                self.next_indent = true;
                true
            }
            "centering" => {
                self.align = Align::Center;
                true
            }
            "raggedright" => {
                self.align = Align::Left;
                true
            }
            "raggedleft" => {
                self.align = Align::Right;
                true
            }
            "[" => {
                let tokens = self.collect_until_control("]", line);
                blocks.push(self.build_display_math(tokens, "displaymath", line));
                true
            }
            "]" => true,
            "newpage" | "clearpage" | "cleardoublepage" => {
                blocks.push(Block::PageBreak {
                    clear: name != "newpage",
                });
                true
            }
            "pagebreak" => {
                let _ = self.ex.read_optional_group();
                blocks.push(Block::PageBreak { clear: false });
                true
            }
            "nopagebreak" | "allowdisplaybreaks" => true,
            "onecolumn" | "twocolumn" => {
                let _ = self.ex.read_optional_group();
                blocks.push(Block::PageBreak { clear: true });
                blocks.push(Block::SetColumns {
                    columns: if name == "twocolumn" { 2 } else { 1 },
                    line,
                });
                true
            }
            "pdfoutput" => {
                if let Some(t) = self.ex.next_non_space() {
                    if t.is_char('=') {
                        let _ = self.ex.next_non_space();
                    } else {
                        self.ex.unread(t);
                    }
                }
                true
            }
            "includepdf" => {
                let options = self
                    .ex
                    .read_optional_group()
                    .map(|t| tokens_to_string(&t))
                    .unwrap_or_default();
                let path = self.read_group_string(line).unwrap_or_default();
                let mut first_page = 1u32;
                let mut last_page = None;
                for part in options.split(',') {
                    let mut kv = part.splitn(2, '=');
                    let key = kv.next().unwrap_or("").trim();
                    let value = kv.next().unwrap_or("").trim();
                    if key == "pages" {
                        let value = value.trim_start_matches('{').trim_end_matches('}');
                        let mut range = value.split('-');
                        first_page = range
                            .next()
                            .and_then(|s| s.trim().parse::<u32>().ok())
                            .unwrap_or(1)
                            .max(1);
                        last_page = match range.next().map(str::trim) {
                            Some("last") | None if value.contains('-') => None,
                            Some(s) => s.parse::<u32>().ok(),
                            None => Some(first_page),
                        };
                    }
                }
                blocks.push(Block::IncludePdf {
                    path,
                    first_page,
                    last_page,
                    line,
                });
                true
            }
            "center" => {
                self.align = Align::Center;
                true
            }
            "centerline" => {
                let inlines = self.parse_arg_inlines(self.default_style);
                blocks.push(Block::Paragraph(Paragraph {
                    id: 0,
                    inlines,
                    align: Align::Center,
                    indent: false,
                    break_before: false,
                    left: Length::ZERO,
                    line,
                }));
                true
            }
            "hfuzz"
            | "vfuzz"
            | "tolerance"
            | "pretolerance"
            | "emergencystretch"
            | "hbadness"
            | "vbadness"
            | "widowpenalty"
            | "clubpenalty"
            | "brokenpenalty"
            | "interlinepenalty"
            | "linepenalty"
            | "hyphenpenalty"
            | "exhyphenpenalty"
            | "doublehyphendemerits"
            | "finalhyphendemerits"
            | "adjdemerits"
            | "displaywidowpenalty"
            | "predisplaypenalty"
            | "postdisplaypenalty"
            | "abovedisplayskip"
            | "belowdisplayskip"
            | "abovedisplayshortskip"
            | "belowdisplayshortskip"
            | "parskip" => {
                if let Some(t) = self.ex.peek_non_space() {
                    if t.is_char('=') {
                        self.ex.next();
                    }
                }
                let _ = self.parse_length_arg(line);
                true
            }
            "vskip" => {
                let len = self.parse_length_arg(line);
                blocks.push(Block::VSpace(len));
                true
            }
            "vfill" => {
                blocks.push(Block::VSpace(Length::Pt(0.0)));
                true
            }
            "vspace" | "vspace*" => {
                let len = self.parse_length_arg(line);
                blocks.push(Block::VSpace(len));
                true
            }
            "setlength" | "addtolength" => {
                let name = self.read_group_string(line).unwrap_or_default();
                let value = self.read_group_string(line).unwrap_or_default();
                let len = parse_length_string(&value);
                let key = value_key(&name);
                if !key.is_empty() {
                    let len = if name == "addtolength" {
                        match (self.ex.lengths.get(&key).cloned(), len) {
                            (Some(Length::Pt(a)), Length::Pt(b)) => Length::Pt(a + b),
                            (_, other) => other,
                        }
                    } else {
                        len
                    };
                    self.ex.lengths.insert(key, len);
                }
                true
            }
            "smallskip" => {
                blocks.push(Block::VSpace(Length::Pt(3.0)));
                true
            }
            "medskip" => {
                blocks.push(Block::VSpace(Length::Pt(6.0)));
                true
            }
            "bigskip" => {
                blocks.push(Block::VSpace(Length::Pt(12.0)));
                true
            }
            "hrule" => {
                blocks.push(Block::Rule {
                    width: Length::Named("linewidth".into()),
                    thickness: Length::Pt(0.4),
                    space_before: Length::Pt(3.0),
                    space_after: Length::Pt(3.0),
                });
                true
            }
            "label" => {
                let key = self.read_group_string(line).unwrap_or_default();
                self.register_label(&key, self.last_number.clone(), RefKind::Ref, line);
                if !key.is_empty() {
                    blocks.push(Block::Anchor(key));
                }
                true
            }
            "caption" => {
                self.caption_command(line);
                if self.in_float.is_some() {
                    self.float_captions.push((
                        blocks.len(),
                        self.float_caption.clone(),
                        self.float_number.clone(),
                        self.float_caption_above,
                        self.float_starred,
                    ));
                }
                true
            }
            "bibliography" => {
                let _ = self.ex.read_group();
                self.warn(
                    line,
                    "\\bibliography was not resolved from a .bbl file; author a thebibliography environment",
                );
                true
            }
            "bibliographystyle" | "printbibliography" => {
                let _ = self.ex.read_group();
                true
            }
            "pagenumbering" => {
                let style = self.read_group_string(line).unwrap_or_default();
                blocks.push(Block::PageNumbering { style, line });
                true
            }
            "pagestyle" | "thispagestyle" | "geometry" | "hypersetup" | "graphicspath"
            | "lstset" | "captionsetup" | "sisetup" | "setlist" | "addbibresource"
            | "usetikzlibrary" | "pgfplotsset" | "crefname" | "Crefname" | "newcommand*" => {
                let _ = self.ex.read_group();
                true
            }
            "definecolor" => {
                let _ = self.ex.read_optional_group();
                let name = self.read_group_string(line).unwrap_or_default();
                let model = self.read_group_string(line).unwrap_or_default();
                let spec = self.read_group_string(line).unwrap_or_default();
                let rgb = match model.trim().to_ascii_lowercase().as_str() {
                    "html" => u32::from_str_radix(spec.trim().trim_start_matches('#'), 16).ok(),
                    "rgb" => {
                        let vals: Vec<f64> = spec
                            .split(',')
                            .filter_map(|v| v.trim().parse::<f64>().ok())
                            .collect();
                        if vals.len() == 3 {
                            let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
                            Some((c(vals[0]) << 16) | (c(vals[1]) << 8) | c(vals[2]))
                        } else {
                            None
                        }
                    }
                    "gray" => spec.trim().parse::<f64>().ok().map(|v| {
                        let g = (v.clamp(0.0, 1.0) * 255.0).round() as u32;
                        (g << 16) | (g << 8) | g
                    }),
                    _ => parse_color(&spec),
                };
                if let Some(rgb) = rgb {
                    self.colors.insert(name.trim().to_string(), rgb);
                }
                true
            }
            "colorlet" => {
                let _ = self.ex.read_optional_group();
                let name = self.read_group_string(line).unwrap_or_default();
                let spec = self.read_group_string(line).unwrap_or_default();
                if let Some(rgb) = self.lookup_color(&spec) {
                    self.colors.insert(name.trim().to_string(), rgb);
                }
                true
            }
            "input" | "include" => {
                let _ = self.ex.read_group();
                self.warn(line, "\\input must be resolved before tokenization");
                true
            }
            _ => {
                if let Some((family, bold, italic, smallcaps, underline)) =
                    symbols::declaration_style(name)
                {
                    self.default_style = TextStyle {
                        family: match family {
                            1 => FontFamily::Sans,
                            2 => FontFamily::Mono,
                            _ => FontFamily::Serif,
                        },
                        bold,
                        italic,
                        smallcaps,
                        underline,
                        ..self.default_style
                    };
                    return true;
                }
                if let Some(size) = self.command_size(name) {
                    self.default_style = self.default_style.with_size(size);
                    return true;
                }
                false
            }
        }
    }

    fn section_command(&mut self, name: &str, line: u32, blocks: &mut Vec<Block>) {
        let mut starred = false;
        if let Some(t) = self.ex.peek_non_space() {
            if t.is_char('*') {
                self.ex.next();
                starred = true;
            }
        }
        let _short = self.ex.read_optional_group();
        let title = self.parse_arg_inlines(self.default_style);
        let level = match name {
            "part" => 0,
            "chapter" => 1,
            "section" => 2,
            "subsection" => 3,
            "subsubsection" => 4,
            "paragraph" => 5,
            _ => 6,
        };
        let latex_level = match name {
            "part" => -1,
            "chapter" => 0,
            "section" => 1,
            "subsection" => 2,
            "subsubsection" => 3,
            "paragraph" => 4,
            _ => 5,
        };
        let numbered = !starred && latex_level <= self.ex.counter("secnumdepth") as i32;
        let number = if !numbered {
            String::new()
        } else {
            let counter = match name {
                "part" => "part",
                "chapter" => "chapter",
                "section" => "section",
                "subsection" => "subsection",
                "subsubsection" => "subsubsection",
                "paragraph" => "paragraph",
                _ => "subparagraph",
            };
            self.ex.step_counter(counter);
            let n = if counter == "section" && self.appendix {
                alpha_number(self.ex.counter("section"), true)
            } else {
                self.ex.counter_text(counter)
            };
            self.last_number = Some(n.clone());
            n
        };
        if starred {
            self.last_number = None;
        }
        if matches!(name, "part" | "chapter") && !blocks.is_empty() {
            blocks.push(Block::PageBreak { clear: true });
        }
        blocks.push(Block::Heading(Heading {
            level,
            title,
            number,
            starred: starred || !numbered,
            toc: !starred,
            line,
        }));
        // LaTeX suppresses the first-line indent of the paragraph following a
        // heading.
        self.next_indent = false;
        self.after_display = false;
    }

    fn caption_command(&mut self, line: u32) {
        let mut starred = false;
        if let Some(t) = self.ex.peek_non_space() {
            if t.is_char('*') {
                self.ex.next();
                starred = true;
            }
        }
        let caption = self.parse_arg_inlines(self.default_style);
        self.float_caption_above = !self.float_content_seen;
        self.float_caption = caption;
        self.float_starred = starred;
        let _ = line;
        if !starred {
            let counter = match self.in_float.as_deref() {
                Some("table") | Some("table*") => "table",
                Some("algorithm") | Some("algorithm*") => "algorithm",
                _ => "figure",
            };
            self.ex.step_counter(counter);
            self.float_number = self.ex.counter_text(counter);
            self.last_number = Some(self.float_number.clone());
        }
    }

    fn begin_environment(&mut self, line: u32, blocks: &mut Vec<Block>) {
        let Some(name) = self.read_env_name() else {
            self.warn(line, "\\begin without an environment name");
            return;
        };
        match name.as_str() {
            "document" => {
                if self.cover_requested {
                    blocks.push(Block::Cover {
                        id: std::mem::take(&mut self.cover_id),
                        journal: std::mem::take(&mut self.cover_journal),
                    });
                }
                let (inner, _) = self.parse_blocks(Term::Env("document".into()));
                blocks.extend(inner);
            }
            "itemize" | "enumerate" | "description" => {
                let options = self.ex.read_optional_group().unwrap_or_default();
                let option_text = tokens_to_string(&options);
                let left_margin = option_text.split(',').find_map(|part| {
                    let part = part.trim();
                    let value = part.strip_prefix("leftmargin=")?;
                    Some(parse_length_string(value.trim()))
                });
                let kind = match name.as_str() {
                    "itemize" => ListKind::Itemize,
                    "enumerate" => ListKind::Enumerate,
                    _ => ListKind::Description,
                };
                blocks.push(self.parse_list(kind, &name, line, left_margin));
            }
            "center" => {
                let (inner, _) = self.parse_blocks(Term::Env(name));
                blocks.push(Block::Aligned {
                    align: Align::Center,
                    blocks: inner,
                });
            }
            "flushleft" => {
                let (inner, _) = self.parse_blocks(Term::Env(name));
                blocks.push(Block::Aligned {
                    align: Align::Left,
                    blocks: inner,
                });
            }
            "flushright" => {
                let (inner, _) = self.parse_blocks(Term::Env(name));
                blocks.push(Block::Aligned {
                    align: Align::Right,
                    blocks: inner,
                });
            }
            "quote" | "quotation" | "verse" => {
                let (inner, _) = self.parse_blocks(Term::Env(name));
                blocks.push(Block::Quote(inner));
            }
            "abstract" => {
                let (inner, _) = self.parse_blocks(Term::Env(name));
                self.meta.abstract_text = inner.clone();
                blocks.push(Block::Abstract(inner));
            }
            "figure" | "figure*" => {
                let placement = self
                    .ex
                    .read_optional_group()
                    .map(|t| tokens_to_string(&t))
                    .unwrap_or_default();
                blocks.extend(self.parse_float(&name, placement, line));
            }
            "table" | "table*" => {
                let placement = self
                    .ex
                    .read_optional_group()
                    .map(|t| tokens_to_string(&t))
                    .unwrap_or_default();
                blocks.extend(self.parse_float(&name, placement, line));
            }
            "algorithm" | "algorithm*" => {
                let placement = self
                    .ex
                    .read_optional_group()
                    .map(|t| tokens_to_string(&t))
                    .unwrap_or_default();
                blocks.extend(self.parse_float(&name, placement, line));
            }
            "tabular" | "tabular*" | "array" => {
                blocks.push(self.parse_table(&name, line));
                if self.in_float.is_some() {
                    self.float_content_seen = true;
                }
            }
            "equation" | "equation*" | "align" | "align*" | "gather" | "gather*" | "multline"
            | "multline*" | "eqnarray" | "eqnarray*" | "displaymath" => {
                blocks.push(self.parse_display_env(&name, line));
            }
            "math" => {
                let tokens = self.collect_until_env("math", line);
                let expr = math::parse_expr(&tokens, false, &mut self.diags);
                blocks.push(Block::Paragraph(Paragraph {
                    id: 0,
                    inlines: vec![Inline::Math(expr)],
                    align: self.align,
                    indent: false,
                    break_before: false,
                    left: Length::ZERO,
                    line,
                }));
            }
            "thebibliography" => {
                blocks.push(self.parse_bibliography(line));
            }
            "picture" | "picture*" => {
                blocks.push(self.parse_picture(line));
            }
            "tikzpicture" | "axis" => {
                let _ = self.collect_until_env(&name, line);
                blocks.push(Block::Paragraph(Paragraph {
                    id: 0,
                    inlines: vec![Inline::Text {
                        text: "[TikZ graphic]".into(),
                        style: TextStyle::default().with_size(self.base_size * 0.8),
                    }],
                    align: Align::Center,
                    indent: false,
                    break_before: false,
                    left: Length::ZERO,
                    line,
                }));
            }
            "proof" => {
                blocks.push(self.parse_proof(line));
            }
            "frontmatter" => {
                // elsarticle/elsevier classes print the title block when the
                // frontmatter environment runs, not via \maketitle.
                blocks.push(Block::Title { line });
                let (inner, _) = self.parse_blocks(Term::Env(name));
                blocks.extend(inner);
            }
            "titlepage" | "titlepage*" => {
                let (inner, _) = self.parse_blocks(Term::Env(name));
                blocks.extend(inner);
            }
            "subfigure" | "subfigure*" => {
                let _ = self.ex.read_optional_group();
                let _ = self.ex.read_group();
                let (inner, _) = self.parse_blocks(Term::Env(name));
                blocks.push(Block::Subfigure {
                    blocks: inner,
                    line,
                });
            }
            "wrapfigure" => {
                let _ = self.ex.read_optional_group();
                let _ = self.ex.read_group();
                let (inner, _) = self.parse_blocks(Term::Env(name));
                blocks.push(Block::Aligned {
                    align: Align::Center,
                    blocks: inner,
                });
            }
            "algorithmic" | "algorithmic*" => {
                self.parse_algorithmic(line, blocks);
            }
            "minipage" => {
                let _pos = self.ex.read_optional_group();
                let _width = self.ex.read_group();
                let (inner, _) = self.parse_blocks(Term::Env(name));
                if matches!(inner.as_slice(), [Block::DisplayMath(_)]) {
                    blocks.push(Block::MiniPage {
                        blocks: inner,
                        line,
                    });
                } else {
                    blocks.extend(inner);
                }
            }
            "multicols" | "multicols*" => {
                let _n = self.ex.read_group();
                let (inner, _) = self.parse_blocks(Term::Env(name));
                blocks.extend(inner);
            }
            "verbatim" | "verbatim*" | "lstlisting" => {
                let text = self
                    .ex
                    .read_group()
                    .map(|t| tokens_to_string(&t))
                    .unwrap_or_default();
                blocks.push(Block::Verbatim { text, line });
            }
            _ => {
                if self.ex.theorems.contains_key(&name) {
                    blocks.push(self.parse_theorem(&name, line));
                    return;
                }
                self.warn(
                    line,
                    format!("unknown environment {name}; treating it as a group"),
                );
                let (inner, _) = self.parse_blocks(Term::Env(name));
                blocks.extend(inner);
            }
        }
    }

    fn read_env_name(&mut self) -> Option<String> {
        let t = self.ex.peek_non_space()?;
        if t.is_begin_group() {
            let group = self.ex.read_group()?;
            Some(tokens_to_string(&group).trim().to_string())
        } else if let Some(c) = t.control_name() {
            self.ex.next();
            Some(c.to_string())
        } else {
            None
        }
    }

    // ------------------------------------------------------------------
    // Paragraphs and inline content
    // ------------------------------------------------------------------

    fn parse_paragraph(&mut self, line: u32) -> Option<Paragraph> {
        let align = self.align;
        let indent = self.next_indent;
        self.next_indent = true;
        let break_before = std::mem::take(&mut self.saw_par);
        self.after_display = false;
        let mut style = self.default_style;
        let mut inlines = self.parse_inlines(InlineStop::Paragraph, &mut style);
        trim_inlines(&mut inlines);
        if std::env::var("LRS_DEBUG_AST").is_ok() {
            let dbg = format!("{:?}", inlines);
            if dbg.contains('§') {
                eprintln!("PARA {dbg}");
            }
        }
        if inlines.is_empty() {
            return None;
        }
        Some(Paragraph {
            id: 0,
            inlines,
            align,
            indent,
            break_before,
            left: Length::ZERO,
            line,
        })
    }

    fn parse_inlines(&mut self, stop: InlineStop, style: &mut TextStyle) -> Vec<Inline> {
        let mut out = Vec::new();
        loop {
            let Some(tok) = self.ex.next() else { break };
            self.tick(tok.line);
            if tok.is_end_group() {
                if stop == InlineStop::Group {
                    break;
                }
                self.ex.unread(tok.clone());
                break;
            }
            if tok.is_begin_group() {
                self.ex.begin_scope();
                let mut inner_style = *style;
                let inner = self.parse_inlines(InlineStop::Group, &mut inner_style);
                self.ex.end_scope();
                extend_inlines(&mut out, inner);
                continue;
            }
            match &tok.kind {
                TokenKind::Char(']', _) if stop == InlineStop::Bracket => break,
                TokenKind::Char('&', Cat::Align) if stop == InlineStop::Cell => {
                    self.ex.unread(tok.clone());
                    break;
                }
                TokenKind::Control(name)
                    if stop == InlineStop::Cell
                        && (&**name == "\\" || &**name == "tabularnewline") =>
                {
                    self.ex.unread(tok.clone());
                    break;
                }
                TokenKind::Char('$', Cat::MathShift) => {
                    let next = self.ex.next();
                    if next.as_ref().is_some_and(|t| t.is_char('$')) {
                        // A $$...$$ display is a block, not an inline box:
                        // stop the paragraph so the caller can typeset it.
                        if let Some(n) = next {
                            self.ex.unread(n);
                        }
                        self.ex.unread(tok.clone());
                        break;
                    }
                    if let Some(n) = next {
                        self.ex.unread(n);
                    }
                    let tokens = self.collect_until_dollar(tok.line);
                    let expr = math::parse_expr(&tokens, false, &mut self.diags);
                    out.push(Inline::Math(expr));
                }
                TokenKind::Char('~', _) | TokenKind::Char('\u{a0}', _) => {
                    out.push(Inline::Nbsp);
                }
                TokenKind::Char(c, _) => {
                    let mut text = String::new();
                    text.push(*c);
                    loop {
                        let Some(next) = self.ex.next() else { break };
                        let stop = match &next.kind {
                            TokenKind::Char('$', Cat::MathShift) => true,
                            TokenKind::Char('{', Cat::BeginGroup) => true,
                            TokenKind::Char('}', Cat::EndGroup) => true,
                            TokenKind::Char(']', _) if stop == InlineStop::Bracket => true,
                            TokenKind::Char('&', Cat::Align) if stop == InlineStop::Cell => true,
                            TokenKind::Control(n) if &**n == "\\" && stop == InlineStop::Cell => {
                                true
                            }
                            TokenKind::Char(ch, _) => {
                                text.push(*ch);
                                false
                            }
                            _ => true,
                        };
                        if stop {
                            self.ex.unread(next);
                            break;
                        }
                    }
                    self.push_text(&mut out, &text, *style);
                }
                TokenKind::Verbatim(text) => {
                    if stop == InlineStop::Paragraph && text.contains('\n') {
                        self.ex.unread(tok.clone());
                        break;
                    }
                    let mut s = *style;
                    s.family = FontFamily::Mono;
                    s.smallcaps = false;
                    self.push_text(&mut out, &text.replace('\n', " "), s);
                }
                TokenKind::Control(name) => {
                    if stop == InlineStop::Algorithmic && is_algorithmic_command(name) {
                        self.ex.unread(tok.clone());
                        break;
                    }
                    if self.handle_inline_command(name, tok.line, style, &mut out, stop) {
                        continue;
                    }
                    if is_paragraph_breaker(name) {
                        self.ex.unread(tok.clone());
                        break;
                    }
                    // Unknown command.  Preserve an immediately following
                    // argument so that user text is not silently lost.
                    self.warn(tok.line, format!("unknown command \\{name}"));
                    if self.ex.peek_non_space().is_some_and(|t| t.is_begin_group()) {
                        let inner = self.parse_arg_inlines(*style);
                        extend_inlines(&mut out, inner);
                    }
                }
            }
        }
        out
    }

    fn handle_inline_command(
        &mut self,
        name: &str,
        line: u32,
        style: &mut TextStyle,
        out: &mut Vec<Inline>,
        stop: InlineStop,
    ) -> bool {
        match name {
            "par" => {
                if stop == InlineStop::Group {
                    return true;
                }
                false
            }
            "begin" => {
                let Some(env) = self.read_env_name() else {
                    return true;
                };
                if env == "picture" || env == "picture*" {
                    let block = self.parse_picture(line);
                    if let Block::Picture {
                        width,
                        height,
                        items,
                        ..
                    } = block
                    {
                        out.push(Inline::Picture {
                            width,
                            height,
                            items,
                        });
                    }
                    true
                } else if stop == InlineStop::Cell {
                    if env == "tabular" || env == "tabular*" || env == "array" {
                        let _ = self.ex.read_optional_group();
                        let _ = self.ex.read_group();
                    }
                    let body = self.collect_until_env(&env, line);
                    let text = inline_text_from_tokens(&body);
                    if !text.trim().is_empty() {
                        self.push_text(out, &text, *style);
                    }
                    true
                } else {
                    // The environment name was consumed while peeking.  Put it
                    // back so the block parser can dispatch the environment.
                    let mut replay = vec![Token::begin_group(line)];
                    for c in env.chars() {
                        let cat = if c.is_ascii_alphabetic() {
                            Cat::Letter
                        } else {
                            Cat::Other
                        };
                        replay.push(Token::char(c, cat, line));
                    }
                    replay.push(Token::end_group(line));
                    self.ex.replay_tokens(replay);
                    false
                }
            }
            "/" => {
                out.push(Inline::ItalicCorrection);
                true
            }
            "(" => {
                let tokens = self.collect_until_control(")", line);
                let expr = math::parse_expr(&tokens, false, &mut self.diags);
                out.push(Inline::Math(expr));
                true
            }
            "\\" | "newline" | "linebreak" => {
                let extra = self
                    .ex
                    .read_optional_group()
                    .map(|t| parse_length_tokens(&t))
                    .unwrap_or(Length::Pt(0.0));
                // The lexer represents a source line break as the control
                // sequence named "\\".
                out.push(Inline::LineBreak { extra });
                true
            }
            "pagebreak" | "nopagebreak" | "nolinebreak" => {
                let _ = self.ex.read_optional_group();
                true
            }
            "relax" | "protect" | "ignorespaces" | "unskip" | "noindent" | "indent" | "sloppy"
            | "fussy" => true,
            "centering" => {
                self.align = Align::Center;
                true
            }
            "raggedright" => {
                self.align = Align::Left;
                true
            }
            "raggedleft" => {
                self.align = Align::Right;
                true
            }
            "and" => {
                self.push_text(out, "    ", *style);
                true
            }
            "And" => {
                out.push(Inline::ColumnBreak);
                true
            }
            "AND" => {
                out.push(Inline::RowBreak);
                true
            }
            "newblock" | "LRSnewblock" => {
                out.push(Inline::StretchSpace {
                    width: Length::Em(0.11),
                    // 0.330 rather than 0.33 aligns the justified TJ
                    // boundaries with pdfTeX for the plain bibliography.
                    stretch: Length::Em(0.330),
                    shrink: Length::Em(0.07),
                });
                true
            }
            "LaTeX" => {
                out.push(Inline::HBox(latex_logo(*style)));
                true
            }
            "textbackslash" | "ldots" | "dots" | "TeX" | "today" | "ss" | "ae" | "AE" | "oe"
            | "OE" | "o" | "O" | "l" | "L" | "aa" | "AA" | "i" | "j" | "dh" | "DH" | "dj"
            | "DJ" | "th" | "TH" | "ng" | "NG" | "S" | "P" | "copyright" | "pounds" | "euro"
            | "textendash" | "textemdash" | "textquoteleft" | "textquoteright"
            | "textquotedblleft" | "textquotedblright" | "textbullet" | "textdegree"
            | "checkmark" => {
                if let Some(sym) = symbols::text_symbol(name) {
                    self.push_text(out, sym, *style);
                }
                true
            }
            "textbf" => {
                let mut s = *style;
                s.bold = true;
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                true
            }
            "textit" | "textsl" => {
                let mut s = *style;
                s.italic = true;
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                self.push_italic_correction(out);
                true
            }
            "emph" => {
                let mut s = *style;
                s.italic = !s.italic;
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                if s.italic {
                    self.push_italic_correction(out);
                }
                true
            }
            "textmd" => {
                let mut s = *style;
                s.bold = false;
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                true
            }
            "textup" => {
                let mut s = *style;
                s.italic = false;
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                true
            }
            "textsc" => {
                let mut s = *style;
                s.smallcaps = true;
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                true
            }
            "texttt" => {
                let mut s = *style;
                s.family = FontFamily::Mono;
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                true
            }
            "textsf" => {
                let mut s = *style;
                s.family = FontFamily::Sans;
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                true
            }
            "textrm" => {
                let mut s = *style;
                s.family = FontFamily::Serif;
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                true
            }
            "textnormal" | "normalfont" => {
                let mut s = TextStyle::default().with_size(style.size_pt());
                s.color = style.color;
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                true
            }
            "underline" | "uline" => {
                let mut s = *style;
                s.underline = true;
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                true
            }
            "textsuperscript" => {
                let inner = self.parse_arg_inlines(*style);
                out.push(Inline::Superscript(inner));
                true
            }
            "textsubscript" => {
                let inner = self.parse_arg_inlines(*style);
                out.push(Inline::Subscript(inner));
                true
            }
            "colorbox" => {
                let color = self.read_group_string(line).unwrap_or_default();
                let rgb = self.lookup_color(&color).unwrap_or(0xffffff);
                let inner = self.parse_arg_inlines(*style);
                out.push(Inline::ColorBox {
                    color: rgb,
                    children: inner,
                });
                true
            }
            "textcolor" => {
                let color = self.read_group_string(line).unwrap_or_default();
                let mut s = *style;
                s.color = self.lookup_color(&color).unwrap_or(s.color);
                let inner = self.parse_arg_inlines(s);
                extend_inlines(out, inner);
                true
            }
            "color" => {
                let color = self.read_group_string(line).unwrap_or_default();
                if let Some(rgb) = self.lookup_color(&color) {
                    style.color = rgb;
                }
                true
            }
            "href" => {
                let url = unescape_url(&self.read_group_string(line).unwrap_or_default());
                let children = self.parse_arg_inlines(*style);
                out.push(Inline::Link { url, children });
                true
            }
            "url" => {
                let url = unescape_url(&self.read_group_string(line).unwrap_or_default());
                let mut s = *style;
                s.family = FontFamily::Mono;
                let children = url_break_inlines(&url, s);
                out.push(Inline::Link { url, children });
                true
            }
            "nolinkurl" => {
                let text = unescape_url(&self.read_group_string(line).unwrap_or_default());
                let mut s = *style;
                s.family = FontFamily::Mono;
                extend_inlines(out, url_break_inlines(&text, s));
                true
            }
            "ref" | "eqref" | "pageref" | "autoref" | "cref" | "Cref" | "labelcref" => {
                let key = self.read_group_string(line).unwrap_or_default();
                let kind = if name == "eqref" {
                    RefKind::EqRef
                } else if name == "pageref" {
                    RefKind::PageRef
                } else if name == "autoref" || name == "cref" || name == "Cref" {
                    RefKind::Nameref
                } else {
                    RefKind::Ref
                };
                out.push(Inline::Ref {
                    key,
                    kind,
                    style: *style,
                });
                true
            }
            "cite" | "newcite" | "shortcite" => {
                let key = self.read_group_string(line).unwrap_or_default();
                out.push(Inline::Ref {
                    key,
                    kind: RefKind::Cite,
                    style: *style,
                });
                true
            }
            "citet" | "textcite" => {
                let key = self.read_group_string(line).unwrap_or_default();
                out.push(Inline::Ref {
                    key,
                    kind: RefKind::CiteText,
                    style: *style,
                });
                true
            }
            "citep" | "parencite" | "autocite" => {
                let key = self.read_group_string(line).unwrap_or_default();
                out.push(Inline::Ref {
                    key,
                    kind: RefKind::CiteParen,
                    style: *style,
                });
                true
            }
            "citeauthor" => {
                let key = self.read_group_string(line).unwrap_or_default();
                out.push(Inline::Ref {
                    key,
                    kind: RefKind::CiteAuthor,
                    style: *style,
                });
                true
            }
            "citeyear" | "citeyearpar" => {
                let key = self.read_group_string(line).unwrap_or_default();
                out.push(Inline::Ref {
                    key,
                    kind: RefKind::CiteYear,
                    style: *style,
                });
                true
            }
            "label" => {
                let key = self.read_group_string(line).unwrap_or_default();
                self.register_label(&key, self.last_number.clone(), RefKind::Ref, line);
                if !key.is_empty() {
                    out.push(Inline::Anchor(key));
                }
                true
            }
            "footnote" | "thanks" => {
                let t = self.ex.next_non_space();
                if let Some(t) = t {
                    if t.is_begin_group() {
                        self.ex.begin_scope();
                        let (blocks, _) = self.parse_blocks(Term::Group);
                        self.ex.end_scope();
                        if name == "thanks" {
                            // Identical thanks texts share one symbol note
                            // (the NIPS author block repeats the equal-
                            // contribution note on every author).
                            if let Some((_, idx)) =
                                self.thanks_notes.iter().find(|(b, _)| *b == blocks)
                            {
                                out.push(Inline::Footnote(*idx));
                                return true;
                            }
                            let marks = [
                                "\u{2217}", "\u{2020}", "\u{2021}", "\u{00a7}", "\u{00b6}",
                                "\u{2016}",
                            ];
                            let m = marks[self.thanks_index % marks.len()].to_string();
                            self.thanks_index += 1;
                            self.footnotes.push(Footnote {
                                blocks: blocks.clone(),
                                number: 0,
                                mark: Some(m),
                                line,
                            });
                            let idx = self.footnotes.len() - 1;
                            self.thanks_notes.push((blocks, idx));
                            out.push(Inline::Footnote(idx));
                            return true;
                        }
                        self.ex.step_counter("footnote");
                        let number = self.ex.counter("footnote") as u32;
                        self.footnotes.push(Footnote {
                            blocks,
                            number,
                            mark: None,
                            line,
                        });
                        out.push(Inline::Footnote(self.footnotes.len() - 1));
                    } else {
                        self.ex.unread(t);
                    }
                }
                true
            }
            "footnotemark" => {
                let optional = self.ex.read_optional_group();
                let number = if let Some(group) = optional {
                    tokens_to_string(&group).trim().parse::<u32>().unwrap_or(0)
                } else {
                    // \footnotetext uses the current footnote counter
                    // without stepping it.
                    self.ex.counter("footnote").max(0) as u32
                };
                let idx = self
                    .footnotes
                    .iter()
                    .position(|f| f.number == number)
                    .or_else(|| {
                        // In an author block, \footnotemark[1] refers to the
                        // first title/author thanks note (which is unnumbered).
                        if number >= 1 {
                            self.footnotes
                                .iter()
                                .enumerate()
                                .filter(|(_, f)| f.number == 0 && f.mark.is_some())
                                .nth(number as usize - 1)
                                .map(|(i, _)| i)
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| {
                        self.footnotes.push(Footnote {
                            blocks: Vec::new(),
                            number,
                            mark: None,
                            line,
                        });
                        self.footnotes.len() - 1
                    });
                out.push(Inline::Footnote(idx));
                true
            }
            "footnotetext" => {
                let optional = self.ex.read_optional_group();
                let number = if let Some(n) = optional
                    .as_ref()
                    .and_then(|g| tokens_to_string(g).trim().parse::<u32>().ok())
                {
                    n
                } else {
                    // \footnotetext uses the current footnote counter
                    // without stepping it.
                    self.ex.counter("footnote").max(0) as u32
                };
                let t = self.ex.next_non_space();
                if let Some(t) = t {
                    if t.is_begin_group() {
                        self.ex.begin_scope();
                        let (blocks, _) = self.parse_blocks(Term::Group);
                        self.ex.end_scope();
                        let idx = if let Some(pos) =
                            self.footnotes.iter().position(|f| f.number == number)
                        {
                            self.footnotes[pos].blocks = blocks;
                            pos
                        } else {
                            self.footnotes.push(Footnote {
                                blocks,
                                number,
                                mark: None,
                                line,
                            });
                            self.footnotes.len() - 1
                        };
                        out.push(Inline::FootnoteMarkless(idx));
                    }
                }
                true
            }
            "thepage" => {
                out.push(Inline::PageNumber);
                true
            }
            "allowdisplaybreaks" | "algrenewcommand" | "algorithmicindent" | "penalty" => {
                let _ = self.ex.read_optional_group();
                let _ = self.ex.read_optional_group();
                true
            }
            "hskip" => {
                let len = self.parse_length_arg(line);
                out.push(Inline::Space(len));
                true
            }
            "makecell" => {
                let _ = self.ex.read_optional_group();
                let inner = self.parse_arg_inlines(*style);
                extend_inlines(out, inner);
                true
            }
            "parbox" => {
                let _ = self.ex.read_optional_group();
                let _ = self.ex.read_group();
                let inner = self.parse_arg_inlines(*style);
                extend_inlines(out, inner);
                true
            }
            "rlap" | "llap" | "clap" => {
                let inner = self.parse_arg_inlines(*style);
                extend_inlines(out, inner);
                true
            }
            "mathsfit" => {
                let inner = self.parse_arg_inlines(*style);
                extend_inlines(out, inner);
                true
            }
            "DeclareMathAlphabet" => {
                for _ in 0..5 {
                    let _ = self.ex.read_group();
                }
                true
            }
            "SetMathAlphabet" => {
                for _ in 0..6 {
                    let _ = self.ex.read_group();
                }
                true
            }
            "captionof" => {
                let _ = self.read_group_string(line);
                self.caption_command(line);
                true
            }
            "natexlab" => {
                let inner = self.parse_arg_inlines(*style);
                extend_inlines(out, inner);
                true
            }
            "xspace" => {
                let next = self.ex.peek_non_space();
                let no_space = next.is_none_or(|t| {
                    t.is_end_group()
                        || matches!(
                            t.kind,
                            TokenKind::Char(
                                '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '\'',
                                _
                            )
                        )
                });
                if !no_space {
                    self.push_text(out, " ", *style);
                }
                true
            }
            "hyphenation" => {
                let _ = self.ex.read_group();
                true
            }
            "eg" | "Eg" => {
                self.push_text(out, if name == "eg" { "e.g." } else { "E.g." }, *style);
                true
            }
            "ie" | "Ie" => {
                self.push_text(out, if name == "ie" { "i.e." } else { "I.e." }, *style);
                true
            }
            "vs" | "Vs" => {
                self.push_text(out, if name == "vs" { "vs." } else { "Vs." }, *style);
                true
            }
            "etal" => {
                self.push_text(out, "et al.", *style);
                true
            }
            "etc" => {
                self.push_text(out, "etc.", *style);
                true
            }
            "fontsize" => {
                let _ = self.ex.read_group();
                let _ = self.ex.read_group();
                true
            }
            "selectfont" => true,
            "newcolumntype" => {
                let name = self.read_group_string(line).unwrap_or_default();
                let nargs = self
                    .ex
                    .read_optional_group()
                    .map(|t| tokens_to_string(&t).trim().parse::<usize>().unwrap_or(0))
                    .unwrap_or(0);
                let body = self.read_group_string(line).unwrap_or_default();
                if let Some(c) = name.trim().chars().next() {
                    self.column_types.insert(c, (nargs, body));
                }
                true
            }
            "aclfinalcopy" | "cvprfinalcopy" | "cvprfinalcopy*" | "iclrfinalcopy" => true,
            "hspace" | "hspace*" => {
                let len = self.parse_length_arg(line);
                out.push(Inline::Space(len));
                true
            }
            "vspace" | "vspace*" => {
                let len = self.parse_length_arg(line);
                out.push(Inline::VSpace(len));
                true
            }
            "setlength" | "addtolength" => {
                let name = self.read_group_string(line).unwrap_or_default();
                let value = self.read_group_string(line).unwrap_or_default();
                let len = parse_length_string(&value);
                let key = value_key(&name);
                if !key.is_empty() {
                    let len = if name == "addtolength" {
                        match (self.ex.lengths.get(&key).cloned(), len) {
                            (Some(Length::Pt(a)), Length::Pt(b)) => Length::Pt(a + b),
                            (_, other) => other,
                        }
                    } else {
                        len
                    };
                    self.ex.lengths.insert(key, len);
                }
                true
            }
            "kern" | "mkern" => {
                let len = self.parse_length_arg(line);
                out.push(Inline::Kern(len));
                true
            }
            "texorpdfstring" => {
                let inner = self.parse_arg_inlines(*style);
                let _ = self.parse_arg_inlines(*style);
                extend_inlines(out, inner);
                true
            }
            "leavevmode" | "nipsfinalcopy" | "aclfinalcopy" | "cvprfinalcopy" => true,
            "onedot" => {
                self.push_text(out, ".", *style);
                true
            }
            "fill" => {
                out.push(Inline::HFill);
                true
            }
            "vrule" => {
                let mut width = Length::ZERO;
                let mut height = Length::ZERO;
                let mut depth = Length::ZERO;
                loop {
                    // TeX primitives take bare keywords (`\vrule height 2pt`),
                    // not control sequences, so read letters as a word.
                    let Some(word) = self.read_keyword() else {
                        break;
                    };
                    if word == "width" || word == "height" || word == "depth" {
                        let v = self.parse_length_arg(line);
                        match word.as_str() {
                            "width" => width = v,
                            "height" => height = v,
                            _ => depth = v,
                        }
                    } else {
                        break;
                    }
                }
                out.push(Inline::Rule {
                    width,
                    height,
                    depth,
                });
                true
            }
            "hfuzz"
            | "vfuzz"
            | "tolerance"
            | "pretolerance"
            | "emergencystretch"
            | "hbadness"
            | "vbadness"
            | "widowpenalty"
            | "clubpenalty"
            | "brokenpenalty"
            | "interlinepenalty"
            | "linepenalty"
            | "hyphenpenalty"
            | "exhyphenpenalty"
            | "doublehyphendemerits"
            | "finalhyphendemerits"
            | "adjdemerits"
            | "displaywidowpenalty"
            | "predisplaypenalty"
            | "postdisplaypenalty"
            | "abovedisplayskip"
            | "belowdisplayskip"
            | "abovedisplayshortskip"
            | "belowdisplayshortskip" => {
                if let Some(t) = self.ex.peek_non_space() {
                    if t.is_char('=') {
                        self.ex.next();
                    }
                }
                let _ = self.parse_length_arg(line);
                true
            }
            "vskip" => {
                let len = self.parse_length_arg(line);
                out.push(Inline::Space(Length::Pt(0.0)));
                let _ = len;
                true
            }
            "right" => {
                if let Some(t) = self.ex.next_non_space() {
                    if t.is_begin_group() {
                        let _ = self.ex.read_group();
                    }
                }
                true
            }
            "itemsep" => {
                if let Some(t) = self.ex.peek_non_space() {
                    if t.is_begin_group() {
                        let group = self.ex.read_group().unwrap_or_default();
                        self.bib_itemsep = Some(parse_length_tokens(&group));
                    } else {
                        if t.is_char('=') {
                            self.ex.next();
                        }
                        if let Some(len) = self.ex.read_length(line) {
                            self.bib_itemsep = Some(len);
                        }
                    }
                }
                true
            }
            "markboth" => {
                let _ = self.ex.read_group();
                let _ = self.ex.read_group();
                true
            }
            "theoremstyle" => {
                let name = self
                    .ex
                    .read_group()
                    .map(|g| tokens_to_text(&g))
                    .unwrap_or_default();
                self.ex.set_theorem_style(&name);
                true
            }
            "thispagestyle" | "pagestyle" | "biboptions" | "swapnumbers" | "nipsfinalcopy*" => {
                let _ = self.ex.read_group();
                true
            }
            "numberwithin" => {
                let counter = self.read_group_string(line).unwrap_or_default();
                let within = self.read_group_string(line).unwrap_or_default();
                if !counter.trim().is_empty() && !within.trim().is_empty() {
                    self.ex.number_within(counter.trim(), within.trim());
                }
                true
            }
            "addtoreset" | "@addtoreset" => {
                let counter = self.read_group_string(line).unwrap_or_default();
                let within = self.read_group_string(line).unwrap_or_default();
                if !counter.trim().is_empty() && !within.trim().is_empty() {
                    self.ex.add_to_reset(counter.trim(), within.trim());
                }
                true
            }
            "patchAmsMathEnvironmentForLineno" | "patchAmsMathEnvironmentForLineno*" => {
                let _ = self.ex.read_group();
                true
            }
            "sbox" => {
                let _ = self.ex.read_group();
                let _ = self.ex.read_group();
                true
            }
            "journal" => {
                // elsarticle metadata; the journal name appears on the
                // preprint cover, not in the body.
                let text = self.read_group_string(line).unwrap_or_default();
                if self.cover_journal.is_empty() {
                    self.cover_journal = text;
                }
                true
            }
            "papertitle" => {
                let _ = self.ex.read_group();
                true
            }
            "PreprintCoverPaperTitle" => {
                let _ = self.ex.read_group();
                self.cover_requested = true;
                true
            }
            "PreprintCoverAbstract" => {
                let _ = self.ex.read_group();
                true
            }
            "PreprintIdNumber" => {
                self.cover_id = self.read_group_string(line).unwrap_or_default();
                true
            }
            "PreprintJournalName" => {
                self.cover_journal = self.read_group_string(line).unwrap_or_default();
                true
            }
            "multirow" | "multispan" => {
                // \multirow{n}{width}{content}
                let _ = self.read_group_string(line);
                let _ = self.read_group_string(line);
                let inner = self.parse_arg_inlines(*style);
                extend_inlines(out, inner);
                true
            }
            "rotatebox" => {
                let _ = self.ex.read_optional_group();
                let angle = self
                    .read_group_string(line)
                    .and_then(|s| s.trim().parse::<f64>().ok())
                    .unwrap_or(0.0);
                let inner = self.parse_arg_inlines(*style);
                out.push(Inline::Rotated {
                    angle: (angle * 1000.0).round() as i32,
                    children: inner,
                });
                true
            }
            "scalebox" => {
                let raw = self.read_group_string(line).unwrap_or_default();
                let factor = raw
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .map(|f| (f * 1000.0).round() as i32);
                let inner = self.parse_arg_inlines(*style);
                out.push(Inline::Scaled {
                    factor,
                    width: None,
                    height: None,
                    children: inner,
                });
                true
            }
            "resizebox" | "resizebox*" => {
                let raw_w = self.read_group_string(line).unwrap_or_default();
                let raw_h = self.read_group_string(line).unwrap_or_default();
                let width = if raw_w.trim() == "!" {
                    None
                } else {
                    Some(parse_length_string(&raw_w))
                };
                let height = if raw_h.trim() == "!" {
                    None
                } else {
                    Some(parse_length_string(&raw_h))
                };
                let inner = self.parse_arg_inlines(*style);
                out.push(Inline::Scaled {
                    factor: None,
                    width,
                    height,
                    children: inner,
                });
                true
            }
            "raisebox*" => {
                let _ = self.read_group_string(line);
                let inner = self.parse_arg_inlines(*style);
                extend_inlines(out, inner);
                true
            }
            "boldmath" | "unboldmath" => true,
            "State" | "Statex" => {
                out.push(Inline::LineBreak {
                    extra: Length::ZERO,
                });
                true
            }
            "EndFor" | "EndIf" | "EndWhile" | "EndProcedure" | "EndFunction" => {
                let word = match name {
                    "EndFor" => "end for",
                    "EndIf" => "end if",
                    "EndWhile" => "end while",
                    "EndProcedure" => "end procedure",
                    _ => "end function",
                };
                self.push_text(out, word, *style);
                out.push(Inline::LineBreak {
                    extra: Length::ZERO,
                });
                true
            }
            "Else" => {
                self.push_text(out, "else", *style);
                out.push(Inline::LineBreak {
                    extra: Length::ZERO,
                });
                true
            }
            "For" | "While" | "If" | "ElsIf" | "Until" => {
                let word = match name {
                    "For" => "for",
                    "While" => "while",
                    "If" => "if",
                    "ElsIf" => "else if",
                    _ => "until",
                };
                self.push_text(out, word, *style);
                self.push_text(out, " ", *style);
                let inner = self.parse_arg_inlines(*style);
                extend_inlines(out, inner);
                if name == "For" || name == "While" {
                    self.push_text(out, " do", *style);
                }
                out.push(Inline::LineBreak {
                    extra: Length::ZERO,
                });
                true
            }
            "Repeat" | "Procedure" | "Function" => {
                let word = match name {
                    "Repeat" => "repeat",
                    "Procedure" => "procedure",
                    _ => "function",
                };
                self.push_text(out, word, *style);
                if name != "Repeat" {
                    self.push_text(out, " ", *style);
                    let inner = self.parse_arg_inlines(*style);
                    extend_inlines(out, inner);
                }
                out.push(Inline::LineBreak {
                    extra: Length::ZERO,
                });
                true
            }
            "Return" | "Require" | "Ensure" => {
                let word = match name {
                    "Return" => "return",
                    "Require" => "Require:",
                    _ => "Ensure:",
                };
                self.push_text(out, word, *style);
                self.push_text(out, " ", *style);
                let inner = self.parse_arg_inlines(*style);
                extend_inlines(out, inner);
                out.push(Inline::LineBreak {
                    extra: Length::ZERO,
                });
                true
            }
            "hfill" | "dotfill" | "hrulefill" => {
                out.push(Inline::HFill);
                true
            }
            "quad" => {
                // \quad is one em of the *current* font, not of the
                // paragraph's base size (the author tabular runs at 12pt
                // inside an 11pt document).
                out.push(Inline::Space(Length::Pt(style.size_pt())));
                true
            }
            "qquad" => {
                out.push(Inline::Space(Length::Pt(2.0 * style.size_pt())));
                true
            }
            " " => {
                self.push_text(out, " ", *style);
                true
            }
            "," => {
                out.push(Inline::Space(Length::Em(0.167)));
                true
            }
            ":" | ">" => {
                out.push(Inline::Space(Length::Em(0.222)));
                true
            }
            ";" => {
                out.push(Inline::Space(Length::Em(0.278)));
                true
            }
            "!" => {
                out.push(Inline::Space(Length::Em(-0.167)));
                true
            }
            "rule" => {
                let width = self.parse_length_arg(line);
                let height = self.parse_length_arg(line);
                let _ = self.ex.read_optional_group();
                out.push(Inline::Rule {
                    width,
                    height,
                    depth: Length::Pt(0.0),
                });
                true
            }
            "mbox" | "hbox" | "text" => {
                let inner = self.parse_arg_inlines(*style);
                out.push(Inline::HBox(inner));
                true
            }
            "fbox" => {
                let inner = self.parse_arg_inlines(*style);
                out.push(Inline::Framed(inner));
                true
            }
            "framebox" => {
                let _ = self.ex.read_optional_group();
                let _ = self.ex.read_optional_group();
                let inner = self.parse_arg_inlines(*style);
                out.push(Inline::Framed(inner));
                true
            }
            "makebox" => {
                let _ = self.ex.read_optional_group();
                let _ = self.ex.read_optional_group();
                let inner = self.parse_arg_inlines(*style);
                out.push(Inline::HBox(inner));
                true
            }
            "raisebox" => {
                let _ = self.parse_length_arg(line);
                let inner = self.parse_arg_inlines(*style);
                out.push(Inline::Superscript(inner));
                true
            }
            "includegraphics" => {
                let opts = self.ex.read_optional_group().unwrap_or_default();
                let opts = tokens_to_string(&opts);
                let mut width = None;
                let mut height = None;
                let mut scale = 1.0f64;
                let mut page = 1u16;
                let mut trim = [0i32; 4];
                for part in opts.split(',') {
                    let mut kv = part.splitn(2, '=');
                    let key = kv.next().unwrap_or("").trim();
                    let value = kv.next().unwrap_or("").trim();
                    if key == "width" {
                        width = Some(parse_length_string(value));
                    } else if key == "height" {
                        height = Some(parse_length_string(value));
                    } else if key == "scale" {
                        scale = value.parse().unwrap_or(1.0);
                    } else if key == "page" {
                        page = value.parse().unwrap_or(1).max(1);
                    } else if key == "trim" {
                        for (slot, token) in trim.iter_mut().zip(value.split_whitespace()) {
                            *slot = (parse_trim_bp(token) * 100.0).round() as i32;
                        }
                    }
                }
                let path = self.read_group_string(line).unwrap_or_default();
                out.push(Inline::Image {
                    path,
                    width,
                    height,
                    scale: (scale * 1000.0).round().clamp(1.0, 100_000.0) as u16,
                    page,
                    trim,
                });
                true
            }
            "caption" => {
                self.caption_command(line);
                true
            }
            "marginpar" | "index" | "glossary" => {
                let _ = self.ex.read_optional_group();
                let _ = self.ex.read_group();
                self.warn(line, format!("\\{name} is ignored"));
                true
            }
            "mathbb" | "mathcal" | "mathscr" | "mathfrak" | "mathsf" | "mathtt" | "mathbf"
            | "mathit" | "mathrm" | "boldsymbol" | "bm" => {
                let tokens = self.ex.read_group().unwrap_or_default();
                let alphabet = match name {
                    "mathbb" => MathAlphabet::DoubleStruck,
                    "mathcal" | "mathscr" => MathAlphabet::Script,
                    "mathfrak" => MathAlphabet::Fraktur,
                    "mathsf" => MathAlphabet::Sans,
                    "mathtt" => MathAlphabet::Mono,
                    "mathbf" => MathAlphabet::Bold,
                    "boldsymbol" | "bm" => MathAlphabet::BoldItalic,
                    "mathit" => MathAlphabet::Italic,
                    _ => MathAlphabet::Normal,
                };
                let expr = math::parse_expr(&tokens, false, &mut self.diags);
                out.push(Inline::Math(vec![MathNode::Styled {
                    alphabet,
                    body: Box::new(MathNode::Row(expr)),
                }]));
                true
            }
            "ensuremath" => {
                let tokens = self.ex.read_group().unwrap_or_default();
                let expr = math::parse_expr(&tokens, false, &mut self.diags);
                out.push(Inline::Math(expr));
                true
            }
            "displaystyle" | "textstyle" | "scriptstyle" | "scriptscriptstyle" => true,
            "verb" => {
                // The lexer normally handles \verb directly.
                self.warn(line, "malformed \\verb");
                true
            }
            _ => {
                if let Some(sym) = symbols::text_symbol(name) {
                    self.push_text(out, sym, *style);
                    return true;
                }
                if let Some(acc) = symbols::text_accent(name) {
                    self.apply_text_accent(acc, style, out, line);
                    return true;
                }
                if let Some(node) = symbols::math_symbol(name) {
                    out.push(Inline::Math(vec![node]));
                    return true;
                }
                if let Some((family, bold, italic, smallcaps, underline)) =
                    symbols::declaration_style(name)
                {
                    style.family = match family {
                        1 => FontFamily::Sans,
                        2 => FontFamily::Mono,
                        _ => FontFamily::Serif,
                    };
                    style.bold = bold;
                    style.italic = italic;
                    style.smallcaps = smallcaps;
                    style.underline = underline;
                    return true;
                }
                if let Some(size) = self.command_size(name) {
                    style.size = (size * 100.0).round() as u16;
                    return true;
                }
                false
            }
        }
    }

    fn apply_text_accent(
        &mut self,
        acc: char,
        style: &TextStyle,
        out: &mut Vec<Inline>,
        line: u32,
    ) {
        let Some(t) = self.ex.peek_non_space() else {
            return;
        };
        let text = if t.is_begin_group() {
            let group = self.ex.read_group().unwrap_or_default();
            tokens_to_text(&group)
        } else {
            let Some(t) = self.ex.next_non_space() else {
                return;
            };
            if let TokenKind::Char(c, _) = t.kind {
                c.to_string()
            } else {
                self.warn(line, "accent without a base character");
                return;
            }
        };
        let mut s = String::new();
        for ch in text.chars() {
            s.push(ch);
            s.push(acc);
        }
        use unicode_normalization::UnicodeNormalization;
        let normalized: String = s.nfc().collect();
        self.push_text(out, &normalized, *style);
    }

    fn parse_arg_inlines(&mut self, style: TextStyle) -> Vec<Inline> {
        let Some(t) = self.ex.next_non_space() else {
            return Vec::new();
        };
        if t.is_begin_group() {
            self.ex.begin_scope();
            let mut s = style;
            let result = self.parse_inlines(InlineStop::Group, &mut s);
            self.ex.end_scope();
            result
        } else {
            let mut out = Vec::new();
            match t.kind {
                TokenKind::Char(c, _) => {
                    let mut s = String::new();
                    s.push(c);
                    self.push_text(&mut out, &s, style);
                }
                TokenKind::Control(name) => {
                    let mut s = style;
                    let _ = self.handle_inline_command(
                        &name,
                        t.line,
                        &mut s,
                        &mut out,
                        InlineStop::Group,
                    );
                }
                _ => {}
            }
            out
        }
    }

    fn lookup_color(&self, spec: &str) -> Option<u32> {
        let spec = spec.trim();
        if let Some((base, rest)) = spec.split_once('!') {
            let (pct, other) = match rest.split_once('!') {
                Some((p, o)) => (p, Some(o)),
                None => (rest, None),
            };
            let base = self.lookup_color(base)?;
            let other = other.and_then(|o| self.lookup_color(o)).unwrap_or(0xffffff);
            let t = (pct.trim().trim_end_matches('%').parse::<f64>().ok()? / 100.0).clamp(0.0, 1.0);
            let mix = |a: u32, b: u32| (a as f64 * t + b as f64 * (1.0 - t)).round() as u32;
            return Some(
                (mix((base >> 16) & 0xff, (other >> 16) & 0xff) << 16)
                    | (mix((base >> 8) & 0xff, (other >> 8) & 0xff) << 8)
                    | mix(base & 0xff, other & 0xff),
            );
        }
        self.colors.get(spec).copied().or_else(|| parse_color(spec))
    }

    fn read_group_string(&mut self, line: u32) -> Option<String> {
        let t = self.ex.peek_non_space()?;
        if !t.is_begin_group() {
            self.warn(line, "expected a brace-delimited argument");
            return None;
        }
        let group = self.ex.read_group()?;
        Some(tokens_to_string(&group).trim().to_string())
    }

    fn read_keyword(&mut self) -> Option<String> {
        let mut word = String::new();
        loop {
            let t = self.ex.next()?;
            if t.is_space() {
                if word.is_empty() {
                    continue;
                }
                break;
            }
            match t.as_char() {
                Some(c) if c.is_ascii_alphabetic() => word.push(c),
                _ => {
                    self.ex.unread(t);
                    break;
                }
            }
        }
        if word.is_empty() { None } else { Some(word) }
    }

    fn parse_length_arg(&mut self, line: u32) -> Length {
        let t = match self.ex.peek_non_space() {
            Some(t) => t,
            None => return Length::ZERO,
        };
        if t.is_begin_group() {
            let group = self.ex.read_group().unwrap_or_default();
            parse_length_tokens(&group)
        } else {
            self.ex.read_length(line).unwrap_or(Length::ZERO)
        }
    }

    /// LaTeX's `\DeclareTextFontCommand` adds the trailing italic
    /// correction for slanted commands through `\check@icr`, unless the
    /// next token is in `\nocorrlist` (comma or period).
    fn push_italic_correction(&mut self, out: &mut Vec<Inline>) {
        let next = self.ex.next();
        let nocorr = matches!(&next, Some(t) if t.is_char(',') || t.is_char('.'));
        if let Some(t) = next {
            self.ex.unread(t);
        }
        if !nocorr {
            out.push(Inline::ItalicCorrection);
        }
    }

    fn push_text(&mut self, out: &mut Vec<Inline>, text: &str, style: TextStyle) {
        if text.is_empty() {
            return;
        }
        let plain = text.is_ascii()
            && !text
                .bytes()
                .any(|b| matches!(b, b'-' | b'`' | b'\'' | b'!' | b'?'));
        let normalized;
        let text = if plain {
            text
        } else {
            normalized = normalize_tex_text(text);
            normalized.as_str()
        };
        if text.is_empty() {
            return;
        }
        if text == " " {
            if out.is_empty() {
                return;
            }
            if matches!(out.last(), Some(Inline::Text { text, .. }) if text.ends_with(' ')) {
                return;
            }
        }
        if let Some(Inline::Text {
            text: prev,
            style: prev_style,
        }) = out.last_mut()
        {
            if *prev_style == style {
                prev.push_str(text);
                return;
            }
        }
        out.push(Inline::Text {
            text: text.to_string(),
            style,
        });
    }

    fn register_label(&mut self, key: &str, number: Option<String>, kind: RefKind, line: u32) {
        if key.is_empty() {
            return;
        }
        if self.labels.contains_key(key) {
            self.warn(line, format!("duplicate label {key}; the last one wins"));
        }
        self.labels.insert(
            key.to_string(),
            LabelInfo {
                number,
                page: None,
                kind,
            },
        );
    }

    // ------------------------------------------------------------------
    // Lists
    // ------------------------------------------------------------------

    fn parse_list(
        &mut self,
        kind: ListKind,
        env: &str,
        line: u32,
        left_margin: Option<Length>,
    ) -> Block {
        self.list_depth += 1;
        let mut items: Vec<ListItem> = Vec::new();
        let mut current: Vec<Block> = Vec::new();
        let mut current_label: Option<Vec<Inline>> = None;
        let mut started = false;
        loop {
            let (blocks, stop) = self.parse_blocks(Term::Env(env.to_string()));
            current.extend(blocks);
            match stop {
                BlockStop::Item => {
                    let tok = self.ex.next();
                    let is_bib = tok.as_ref().is_some_and(|t| t.is_control("bibitem"));
                    if is_bib {
                        self.ex.unread(tok.unwrap());
                        break;
                    }
                    // Optional custom item label.
                    let label = if let Some(t) = self.ex.peek_non_space() {
                        if t.is_char('[') {
                            self.ex.next();
                            let mut s = self.default_style;
                            let v = self.parse_inlines(InlineStop::Bracket, &mut s);
                            Some(v)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if started {
                        items.push(ListItem {
                            label: current_label.take(),
                            blocks: std::mem::take(&mut current),
                        });
                    }
                    started = true;
                    current_label = label.or_else(|| self.default_list_label(kind));
                }
                BlockStop::EndEnv(_) => {
                    if started || !current.is_empty() {
                        items.push(ListItem {
                            label: current_label.take(),
                            blocks: std::mem::take(&mut current),
                        });
                    }
                    break;
                }
                BlockStop::Eof => {
                    self.warn(line, format!("unterminated {env} environment"));
                    if started || !current.is_empty() {
                        items.push(ListItem {
                            label: current_label.take(),
                            blocks: std::mem::take(&mut current),
                        });
                    }
                    break;
                }
                BlockStop::EndGroup => break,
            }
        }
        self.list_depth -= 1;
        Block::List(ListBlock {
            kind,
            items,
            left_margin,
            line,
        })
    }

    fn default_list_label(&mut self, kind: ListKind) -> Option<Vec<Inline>> {
        if kind == ListKind::Description {
            return None;
        }
        let depth = self.list_depth.saturating_sub(1).min(3);
        let text = if kind == ListKind::Itemize {
            ["•", "–", "*", "·"][depth].to_string()
        } else {
            let counter = ["enumi", "enumii", "enumiii", "enumiv"][depth];
            self.ex.step_counter(counter);
            let n = self.ex.counter(counter);
            match depth {
                0 => format!("{n}."),
                1 => format!("({})", alpha_number(n, false)),
                2 => format!("{}.", roman_number(n).to_lowercase()),
                _ => format!("{}.", alpha_number(n, true)),
            }
            .to_string()
        };
        let style = self.default_style;
        Some(vec![Inline::Text { text, style }])
    }

    // ------------------------------------------------------------------
    // Display mathematics
    // ------------------------------------------------------------------

    fn parse_display_env(&mut self, env: &str, line: u32) -> Block {
        let tokens = self.collect_until_env(env, line);
        self.build_display_math(tokens, env, line)
    }

    fn build_display_math(&mut self, tokens: Vec<Token>, env: &str, line: u32) -> Block {
        // Text after a display continues the interrupted paragraph without
        // a first-line indent.
        self.next_indent = false;
        self.after_display = true;
        let starred = env.ends_with('*');
        let rows_tokens = math::split_rows(&tokens);
        let mut rows = Vec::new();
        let mut pending_labels: Vec<(String, Option<String>, usize)> = Vec::new();
        for row_tokens in rows_tokens {
            let (clean, ann) = math::extract_annotations(&row_tokens, &mut self.diags);
            if clean.iter().all(|t| t.is_space()) {
                continue;
            }
            let cells = if matches!(
                env.trim_end_matches('*'),
                "equation" | "gather" | "multline" | "displaymath"
            ) {
                vec![clean]
            } else {
                math::split_cells(&clean)
            };
            let parsed: Vec<MathExpr> = cells
                .iter()
                .map(|c| math::parse_expr(c, true, &mut self.diags))
                .collect();
            let number = if starred || ann.no_number || env == "displaymath" {
                None
            } else {
                self.ex.step_counter("equation");
                let n = self.ex.counter_text("equation");
                self.last_number = Some(n.clone());
                Some(n)
            };
            let tag = ann.tag.map(|t| {
                vec![Inline::Text {
                    text: t,
                    style: self.default_style,
                }]
            });
            if let Some(n) = tag.as_ref().and_then(|_| None::<String>) {
                let _ = n;
            }
            let row_index = rows.len();
            for key in &ann.labels {
                pending_labels.push((
                    key.clone(),
                    number
                        .clone()
                        .or_else(|| tag.as_ref().map(|_| String::new())),
                    row_index,
                ));
            }
            rows.push(MathRow {
                cells: parsed,
                number,
                tag,
            });
        }
        for (key, number, row) in pending_labels {
            // A \label on a \nonumber row refers to the equation number that
            // the next numbered row will print (amsmath's counter advances at
            // the numbered row; the reference still resolves to it).
            let resolved = number.or_else(|| {
                rows.get(row + 1..)
                    .and_then(|rest| rest.iter().find_map(|r| r.number.clone()))
                    .or_else(|| {
                        rows.get(..row)
                            .and_then(|prev| prev.iter().rev().find_map(|r| r.number.clone()))
                    })
            });
            self.register_label(&key, resolved, RefKind::Ref, line);
        }
        if rows.is_empty() {
            rows.push(MathRow {
                cells: vec![Vec::new()],
                number: None,
                tag: None,
            });
        }
        Block::DisplayMath(DisplayMath {
            id: 0,
            rows,
            env: env.to_string(),
            line,
        })
    }

    fn collect_until_env(&mut self, env: &str, line: u32) -> Vec<Token> {
        let mut tokens = Vec::new();
        loop {
            let Some(t) = self.ex.next() else {
                self.warn(line, format!("unterminated environment {env}"));
                break;
            };
            if t.is_control("end") {
                let name = self.read_env_name_in_math();
                if name.as_deref() == Some(env) {
                    break;
                }
                if let Some(name) = name {
                    tokens.push(Token::control("end", t.line));
                    tokens.push(Token::begin_group(t.line));
                    for c in name.chars() {
                        tokens.push(Token::char(c, Cat::Letter, t.line));
                    }
                    tokens.push(Token::end_group(t.line));
                }
                continue;
            }
            if t.is_control("document") {
                break;
            }
            tokens.push(t);
        }
        tokens
    }

    fn read_env_name_in_math(&mut self) -> Option<String> {
        let t = self.ex.peek_non_space()?;
        if t.is_begin_group() {
            let group = self.ex.read_group()?;
            Some(tokens_to_string(&group).trim().to_string())
        } else {
            None
        }
    }

    fn collect_until_display_dollar(&mut self, line: u32) -> Vec<Token> {
        let mut tokens = Vec::new();
        loop {
            let Some(t) = self.ex.next() else {
                self.warn(line, "unterminated $$...$$ mathematics");
                break;
            };
            if t.is_char('$') {
                let Some(next) = self.ex.next() else {
                    break;
                };
                if next.is_char('$') {
                    break;
                }
                tokens.push(t);
                self.ex.unread(next);
            } else {
                tokens.push(t);
            }
        }
        tokens
    }

    fn collect_until_dollar(&mut self, line: u32) -> Vec<Token> {
        let mut tokens = Vec::new();
        loop {
            let Some(t) = self.ex.next() else {
                self.warn(line, "unterminated $...$ mathematics");
                break;
            };
            if t.is_char('$') {
                break;
            }
            tokens.push(t);
        }
        tokens
    }

    fn collect_until_control(&mut self, name: &str, line: u32) -> Vec<Token> {
        let mut tokens = Vec::new();
        loop {
            let Some(t) = self.ex.next() else {
                self.warn(line, format!("unterminated \\({name}"));
                break;
            };
            if t.is_control(name) {
                break;
            }
            tokens.push(t);
        }
        tokens
    }

    // ------------------------------------------------------------------
    // Floats, tables, theorems, bibliography
    // ------------------------------------------------------------------

    fn read_paren_pair(&mut self) -> Option<(f64, f64)> {
        let t = self.ex.next_non_space()?;
        if !t.is_char('(') {
            self.ex.unread(t);
            return None;
        }
        let mut s = String::new();
        loop {
            let t = self.ex.next()?;
            if t.is_char(')') {
                break;
            }
            s.push_str(&t.display());
        }
        let mut parts = s.split(',');
        let x = parts.next()?.trim().parse::<f64>().ok()?;
        let y = parts.next()?.trim().parse::<f64>().ok()?;
        Some((x, y))
    }

    fn parse_picture(&mut self, line: u32) -> Block {
        let (width, height) = self.read_paren_pair().unwrap_or((0.0, 0.0));
        // Optional reference-point offset for the picture.
        let _ = self.read_paren_pair();
        let unit = match self
            .ex
            .lengths
            .get("unitlength")
            .or_else(|| self.ex.lengths.get("\\unitlength"))
        {
            Some(Length::Pt(v)) => *v,
            Some(Length::Em(v)) => *v * self.base_size,
            Some(Length::Ex(v)) => *v * self.base_size * 0.43,
            _ => 1.0,
        };
        if std::env::var("LRS_DEBUG_PICTURE").is_ok() {
            eprintln!(
                "picture unit={unit} lengths={:?}",
                self.ex.lengths.get("unitlength")
            );
        }
        let saved_unit = self.picture_unit;
        self.picture_unit = unit;
        let mut items = Vec::new();
        loop {
            let Some(tok) = self.ex.next() else {
                self.warn(line, "unterminated picture environment");
                break;
            };
            if tok.is_control("end") {
                let name = self.read_env_name();
                if name.as_deref() == Some("picture") || name.as_deref() == Some("picture*") {
                    break;
                }
                continue;
            }
            if tok.is_control("put") {
                let (x, y) = self.read_paren_pair().unwrap_or((0.0, 0.0));
                let group = self.ex.read_group().unwrap_or_default();
                let group = self.ex.expand_all(group);
                self.picture_tokens(&group, x, y, &mut items);
            } else if let Some(name) = tok.control_name() {
                self.picture_command(name, &mut items);
            }
        }
        self.picture_unit = saved_unit;
        Block::Picture {
            width: Length::Pt(width * unit),
            height: Length::Pt(height * unit),
            items,
            line,
        }
    }

    /// Parse a token sequence appearing inside a `\put` argument.  Picture
    /// coordinates are expressed in units of `\unitlength`, which defaults to
    /// one point in the article class.
    fn picture_tokens(&mut self, tokens: &[Token], x: f64, y: f64, items: &mut Vec<PictureItem>) {
        let unit = self.picture_unit;
        let x = x * unit;
        let y = y * unit;
        let mut i = 0usize;
        while i < tokens.len() {
            let tok = &tokens[i];
            i += 1;
            let Some(name) = tok.control_name() else {
                continue;
            };
            match name {
                "line" | "vector" => {
                    let dir = tokens_paren_pair(tokens, &mut i).unwrap_or((1.0, 0.0));
                    let len = tokens_group_number(tokens, &mut i).unwrap_or(0.0) * unit;
                    if len <= 0.0 {
                        continue;
                    }
                    let (dx, dy) = dir;
                    let (ex, ey) = if dx.abs() > 0.001 {
                        (x + len * dx.signum(), y + len * dy / dx.abs())
                    } else {
                        (x, y + len * dy.signum())
                    };
                    items.push(PictureItem::Line {
                        x1: (x * 10.0).round() as i32,
                        y1: (y * 10.0).round() as i32,
                        x2: (ex * 10.0).round() as i32,
                        y2: (ey * 10.0).round() as i32,
                        thickness: 4,
                        dir_x: dx as i32,
                        dir_y: dy as i32,
                        length: (len * 10.0).round() as i32,
                        vector: name == "vector",
                        color: 0,
                    });
                }
                "circle" => {
                    let mut filled = false;
                    if i < tokens.len() && tokens[i].is_char('*') {
                        filled = true;
                        i += 1;
                    }
                    let d = tokens_group_number(tokens, &mut i).unwrap_or(0.0) * unit;
                    if d > 0.0 {
                        items.push(PictureItem::Circle {
                            x: (x * 10.0).round() as i32,
                            y: (y * 10.0).round() as i32,
                            diameter: (d * 10.0).round() as i32,
                            color: 0,
                        });
                        let _ = filled;
                    }
                }
                "rule" => {
                    let w = tokens_group_number(tokens, &mut i).unwrap_or(0.0);
                    let h = tokens_group_number(tokens, &mut i).unwrap_or(0.0);
                    items.push(PictureItem::Fill {
                        x: (x * 10.0).round() as i32,
                        y: (y * 10.0).round() as i32,
                        width: (w * 10.0).round() as i32,
                        height: (h * 10.0).round() as i32,
                        color: 0,
                    });
                }
                "makebox" | "framebox" => {
                    let dims = tokens_paren_pair(tokens, &mut i);
                    let _ = tokens_bracket_words(tokens, &mut i);
                    let group = tokens_group(tokens, &mut i).unwrap_or_default();
                    let text = tokens_to_string(&group);
                    let text = normalize_tex_text(&text);
                    if !text.trim().is_empty() {
                        let (bw, bh) = dims.unwrap_or((0.0, 0.0));
                        items.push(PictureItem::Text {
                            x: (x * 10.0).round() as i32,
                            y: (y * 10.0).round() as i32,
                            width: (bw * 10.0).round() as i32,
                            height: (bh * 10.0).round() as i32,
                            inlines: vec![Inline::Text {
                                text,
                                style: TextStyle::default().with_size(self.base_size),
                            }],
                        });
                    }
                }
                "put" => {
                    let pos = tokens_paren_pair(tokens, &mut i).unwrap_or((0.0, 0.0));
                    let group = tokens_group(tokens, &mut i).unwrap_or_default();
                    self.picture_tokens(&group, x + pos.0, y + pos.1, items);
                }
                _ => {}
            }
        }
    }

    fn picture_command(&mut self, name: &str, _items: &mut Vec<PictureItem>) {
        // Bare picture commands without `\put` are uncommon; consume any
        // arguments so the rest of the environment stays in sync.
        match name {
            "line" | "vector" => {
                let _ = self.read_paren_pair();
                let _ = self.ex.read_group();
            }
            "circle" => {
                if let Some(t) = self.ex.peek_non_space() {
                    if t.is_char('*') {
                        self.ex.next();
                    }
                }
                let _ = self.ex.read_group();
            }
            "rule" => {
                let _ = self.ex.read_group();
                let _ = self.ex.read_group();
            }
            _ => {}
        }
    }

    fn parse_float(&mut self, env: &str, placement: String, line: u32) -> Vec<Block> {
        let is_table = env.starts_with("table");
        let wide = env.ends_with('*');
        let saved = (
            std::mem::take(&mut self.float_caption),
            std::mem::take(&mut self.float_number),
            self.float_starred,
            self.in_float.take(),
            std::mem::take(&mut self.float_captions),
        );
        self.in_float = Some(env.to_string());
        self.float_content_seen = false;
        self.float_caption_above = false;
        let (content, _) = self.parse_blocks(Term::Env(env.to_string()));
        let caption_above = self.float_caption_above;
        let caption = std::mem::take(&mut self.float_caption);
        let number = std::mem::take(&mut self.float_number);
        let starred = self.float_starred;
        self.float_caption = saved.0;
        self.float_number = saved.1;
        self.float_starred = saved.2;
        self.in_float = saved.3;
        let captions = std::mem::replace(&mut self.float_captions, saved.4);
        if is_table {
            let mut content = content;
            // A single float may contain several tabulars and captions (a
            // common way to keep related tables together).  Each caption
            // numbers its own table, so split them back into separate floats
            // instead of dropping everything after the first tabular.
            if captions.len() > 1 {
                let mut tables = Vec::new();
                extract_tables(&mut content, &mut tables);
                if tables.len() >= captions.len() {
                    let mut out = Vec::new();
                    for (i, (_, cap, num, above, star)) in captions.iter().enumerate() {
                        let mut t = tables[i].clone();
                        t.caption = cap.clone();
                        t.caption_above = *above;
                        t.number = if *star { String::new() } else { num.clone() };
                        t.placement = placement.clone();
                        t.wide = wide;
                        out.push(t);
                    }
                    return vec![Block::TableGroup(out)];
                }
            }
            let mut other = Vec::new();
            let table = extract_first_table(&mut content);
            other.append(&mut content);
            if let Some(mut t) = table {
                t.caption = caption;
                t.caption_above = caption_above;
                t.number = if starred { String::new() } else { number };
                t.placement = placement;
                t.wide = wide;
                vec![Block::Table(t)]
            } else {
                // A table without a tabular still contributes its content, so
                // nothing silently disappears.
                if !other.is_empty() {
                    vec![Block::Quote(other)]
                } else {
                    vec![Block::VSpace(Length::ZERO)]
                }
            }
        } else {
            let is_algorithm = env.starts_with("algorithm");
            vec![Block::Figure(FigureBlock {
                content,
                caption,
                number: if starred { String::new() } else { number },
                placement,
                wide,
                line,
                caption_label: if is_algorithm {
                    "Algorithm".into()
                } else {
                    "Figure".into()
                },
                caption_above: is_algorithm,
            })]
        }
    }

    fn next_table_token(&mut self) -> Option<Token> {
        loop {
            let t = self.ex.next_non_space()?;
            if t.is_control("par") {
                continue;
            }
            return Some(t);
        }
    }

    fn skip_parenthesized_options(&mut self) {
        if let Some(t) = self.ex.peek_non_space() {
            if matches!(t.kind, TokenKind::Char('(', _)) {
                let mut depth = 0i32;
                while let Some(t) = self.ex.next() {
                    match t.kind {
                        TokenKind::Char('(', _) => depth += 1,
                        TokenKind::Char(')', _) => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn parse_table(&mut self, env: &str, line: u32) -> Block {
        if env == "tabular*" {
            let _width = self.ex.read_group();
        }
        let _pos = self.ex.read_optional_group();
        let spec_tokens = self.ex.read_group().unwrap_or_default();
        let columns = parse_column_spec_with(&spec_tokens, &self.column_types);
        let wide = env.ends_with('*');
        let mut rows: Vec<TableRow> = Vec::new();
        let mut pending_rule = RuleWeight::None;
        let mut header_rows = 0usize;
        loop {
            // Row-level rules.
            loop {
                let Some(t) = self.next_table_token() else {
                    break;
                };
                let Some(name) = t.control_name() else {
                    self.ex.unread(t);
                    break;
                };
                match name {
                    "hline" => pending_rule = RuleWeight::Normal,
                    "toprule" => pending_rule = RuleWeight::Thick,
                    "midrule" => {
                        pending_rule = RuleWeight::Normal;
                        header_rows = rows.len();
                    }
                    "bottomrule" => pending_rule = RuleWeight::Thick,
                    "cline" | "cmidrule" | "specialrule" => {
                        if name == "cmidrule" {
                            self.skip_parenthesized_options();
                        }
                        let _ = self.ex.read_group();
                        pending_rule = RuleWeight::Normal;
                    }
                    "addlinespace" | "morecmidrules" => {
                        let _ = self.ex.read_optional_group();
                    }
                    "end" => {
                        let name = self.read_env_name_in_math().unwrap_or_default();
                        if name != env {
                            self.warn(line, format!("table ended by \\end{{{name}}}"));
                        }
                        return Block::Table(TableBlock {
                            id: 0,
                            columns,
                            rows,
                            caption: Vec::new(),
                            number: String::new(),
                            placement: String::new(),
                            wide,
                            line,
                            header_rows,
                            caption_above: false,
                            resize_width: None,
                            font_size: (self.default_style.size_pt() * 100.0).round() as u16,
                        });
                    }
                    _ => {
                        self.ex.unread(t);
                        break;
                    }
                }
            }
            let Some(t) = self.next_table_token() else {
                self.warn(line, "unterminated tabular");
                break;
            };
            if t.is_control("end") {
                let name = self.read_env_name_in_math().unwrap_or_default();
                if name != env {
                    self.warn(line, format!("table ended by \\end{{{name}}}"));
                }
                break;
            }
            self.ex.unread(t);
            let mut cells = Vec::new();
            let mut row_done = false;
            loop {
                if !cells.is_empty() {
                    // A separator was consumed by the cell loop below.
                }
                let first = self.next_table_token();
                let Some(first) = first else { break };
                if first.is_control("end") {
                    self.ex.unread(first);
                    row_done = true;
                    break;
                }
                if matches!(first.kind, TokenKind::Char('&', Cat::Align)) {
                    cells.push(TableCell {
                        blocks: Vec::new(),
                        span: 1,
                        align: None,
                    });
                    continue;
                }
                if first.is_control("\\") || first.is_control("tabularnewline") {
                    row_done = true;
                    let _ = self.ex.read_optional_group();
                    break;
                }
                if first.is_control("hline") || first.is_control("midrule") {
                    self.ex.unread(first);
                    row_done = true;
                    break;
                }
                if first.is_control("multicolumn") {
                    let span = self
                        .read_group_string(line)
                        .and_then(|s| s.trim().parse::<usize>().ok())
                        .unwrap_or(1);
                    let spec = self.read_group_string(line).unwrap_or_default();
                    let align = parse_column_spec(
                        &spec
                            .chars()
                            .map(|c| Token::char(c, Cat::Letter, line))
                            .collect::<Vec<_>>(),
                    )
                    .first()
                    .map(|c| c.align);
                    let content = self.parse_arg_inlines(self.default_style);
                    cells.push(TableCell {
                        blocks: vec![Block::Paragraph(Paragraph {
                            id: 0,
                            inlines: content,
                            align: Align::Justify,
                            indent: false,
                            break_before: false,
                            left: Length::ZERO,
                            line,
                        })],
                        span: span.max(1),
                        align,
                    });
                    continue;
                }
                self.ex.unread(first);
                let saved_align = self.align;
                let mut style = self.default_style;
                let inlines = self.parse_inlines(InlineStop::Cell, &mut style);
                // A cell-level \centering/\raggedright changes the
                // paragraph alignment inside the column; the cell is its
                // own group, so restore the outer alignment afterwards.
                let cell_align = if self.align == saved_align {
                    None
                } else {
                    match self.align {
                        Align::Center => Some(ColumnAlign::Center),
                        Align::Right => Some(ColumnAlign::Right),
                        Align::Left => Some(ColumnAlign::Left),
                        Align::Justify => None,
                    }
                };
                self.align = saved_align;
                let mut inlines = inlines;
                trim_inlines(&mut inlines);
                cells.push(TableCell {
                    blocks: if inlines.is_empty() {
                        Vec::new()
                    } else {
                        vec![Block::Paragraph(Paragraph {
                            id: 0,
                            inlines,
                            align: Align::Justify,
                            indent: false,
                            break_before: false,
                            left: Length::ZERO,
                            line,
                        })]
                    },
                    span: 1,
                    align: cell_align,
                });
                // Consume the separator if present.
                match self.next_table_token() {
                    Some(t) if matches!(t.kind, TokenKind::Char('&', Cat::Align)) => continue,
                    Some(t) if t.is_control("\\") || t.is_control("tabularnewline") => {
                        let _ = self.ex.read_optional_group();
                        row_done = true;
                        break;
                    }
                    Some(t) if t.is_control("end") => {
                        self.ex.unread(t);
                        row_done = true;
                        break;
                    }
                    Some(t) => {
                        self.ex.unread(t);
                        row_done = true;
                        break;
                    }
                    None => {
                        row_done = true;
                        break;
                    }
                }
            }
            if row_done && !cells.is_empty() {
                rows.push(TableRow {
                    cells,
                    rule_above: pending_rule,
                    rule_below: RuleWeight::None,
                });
                pending_rule = RuleWeight::None;
            }
            // Look for \end or another row.
            let Some(t) = self.next_table_token() else {
                break;
            };
            if t.is_control("end") {
                let name = self.read_env_name_in_math().unwrap_or_default();
                if name != env {
                    self.warn(line, format!("table ended by \\end{{{name}}}"));
                }
                break;
            }
            self.ex.unread(t);
        }
        Block::Table(TableBlock {
            id: 0,
            columns,
            rows,
            caption: Vec::new(),
            number: String::new(),
            placement: String::new(),
            wide,
            line,
            header_rows,
            caption_above: false,
            resize_width: None,
            font_size: (self.default_style.size_pt() * 100.0).round() as u16,
        })
    }

    fn parse_theorem(&mut self, env: &str, line: u32) -> Block {
        let def = self.ex.theorems.get(env).cloned().unwrap();
        let title_tokens = self.ex.expand_theorem_title(&def.title);
        let kind_title = tokens_to_text(&title_tokens);
        let mut note = self.ex.read_optional_group();
        // LaTeX's theorem environment steps its counter at \begin, before
        // the body is read, so a \label inside the body refers to this
        // theorem (not to the preceding equation).
        let number = if def.numbered {
            if let Some(within) = &def.within {
                let _ = within;
            }
            self.ex.step_counter(&def.counter);
            let n = self.ex.counter_text(&def.counter);
            self.last_number = Some(n.clone());
            n
        } else {
            String::new()
        };
        let body = self.parse_blocks(Term::Env(env.to_string())).0;
        if let Some(n) = note.take() {
            let _ = n;
        }
        if kind_title.is_empty() {
            Block::Aligned {
                align: Align::Justify,
                blocks: body,
            }
        } else {
            Block::Theorem(TheoremBlock {
                kind: kind_title,
                title: None,
                number,
                body,
                line,
                style: def.style,
            })
        }
    }

    fn parse_proof(&mut self, line: u32) -> Block {
        let note = self.ex.read_optional_group();
        let body = self.parse_blocks(Term::Env("proof".into())).0;
        let mut title = Vec::new();
        title.push(Inline::Text {
            text: "Proof".into(),
            style: self.default_style,
        });
        if let Some(note) = note {
            let text = tokens_to_text(&note);
            if !text.is_empty() {
                title.push(Inline::Text {
                    text: format!(" ({text})"),
                    style: self.default_style,
                });
            }
        }
        Block::Theorem(TheoremBlock {
            kind: "proof".into(),
            title: Some(title),
            number: String::new(),
            body,
            line,
            style: TheoremStyle::Remark,
        })
    }

    fn parse_bibliography(&mut self, line: u32) -> Block {
        let _widest = self.ex.read_group();
        self.bib_itemsep = None;
        let mut entries: Vec<BibEntry> = Vec::new();
        let mut current: Vec<Block> = Vec::new();
        let mut current_key = String::new();
        let mut current_label: Vec<Inline> = Vec::new();
        let mut current_author_label: Option<Vec<Inline>> = None;
        let mut had_optional_current = false;
        let mut started = false;
        loop {
            let (blocks, stop) = self.parse_blocks(Term::Env("thebibliography".into()));
            current.extend(blocks);
            match stop {
                BlockStop::Item => {
                    let tok = self.ex.next();
                    if !tok.as_ref().is_some_and(|t| t.is_control("bibitem")) {
                        break;
                    }
                    let optional = if let Some(t) = self.ex.peek_non_space() {
                        if t.is_char('[') {
                            self.ex.next();
                            let mut s = self.default_style;
                            Some(self.parse_inlines(InlineStop::Bracket, &mut s))
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let key = self.read_group_string(line).unwrap_or_default();
                    if started {
                        entries.push(BibEntry {
                            key: std::mem::take(&mut current_key),
                            label: std::mem::take(&mut current_label),
                            author_label: current_author_label.take(),
                            had_optional: had_optional_current,
                            body: merge_bib_blocks(std::mem::take(&mut current)),
                        });
                    }
                    had_optional_current = optional.is_some();
                    current_author_label = optional.clone();
                    started = true;
                    current_key = key.clone();
                    if !key.is_empty() {
                        self.citations.push(key);
                    }
                    current_label = if !self.bibitem_print_labels {
                        Vec::new()
                    } else if self.bibitem_labels {
                        optional.unwrap_or_else(|| {
                            let n = entries.len() + 1;
                            vec![Inline::Text {
                                text: format!("[{n}]"),
                                style: self.default_style,
                            }]
                        })
                    } else {
                        let n = entries.len() + 1;
                        vec![Inline::Text {
                            text: format!("[{n}]"),
                            style: self.default_style,
                        }]
                    };
                }
                BlockStop::EndEnv(_) => {
                    if started {
                        entries.push(BibEntry {
                            key: current_key,
                            label: current_label,
                            author_label: current_author_label.take(),
                            had_optional: had_optional_current,
                            body: merge_bib_blocks(current),
                        });
                    }
                    break;
                }
                BlockStop::Eof => {
                    self.warn(line, "unterminated thebibliography");
                    break;
                }
                BlockStop::EndGroup => break,
            }
        }
        Block::Bibliography {
            entries,
            itemsep: self.bib_itemsep.take(),
            ragged: self.align == Align::Left,
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Group consecutive subfigure boxes so the layout can place them side by
/// side instead of stacking them vertically.
fn group_subfigures(blocks: Vec<Block>) -> Vec<Block> {
    fn recurse(block: Block) -> Block {
        match block {
            Block::Figure(mut f) => {
                f.content = group_subfigures(f.content);
                Block::Figure(f)
            }
            Block::Table(mut t) => {
                for row in &mut t.rows {
                    for cell in &mut row.cells {
                        cell.blocks = group_subfigures(std::mem::take(&mut cell.blocks));
                    }
                }
                Block::Table(t)
            }
            Block::List(mut l) => {
                for item in &mut l.items {
                    item.blocks = group_subfigures(std::mem::take(&mut item.blocks));
                }
                Block::List(l)
            }
            Block::Quote(v) => Block::Quote(group_subfigures(v)),
            Block::Abstract(v) => Block::Abstract(group_subfigures(v)),
            Block::Aligned { align, blocks } => Block::Aligned {
                align,
                blocks: group_subfigures(blocks),
            },
            Block::Theorem(mut t) => {
                t.body = group_subfigures(t.body);
                Block::Theorem(t)
            }
            other => other,
        }
    }
    let mut out: Vec<Block> = Vec::new();
    let mut row: Vec<Block> = Vec::new();
    let mut line = 0u32;
    for block in blocks.into_iter().map(recurse) {
        match block {
            Block::Subfigure { blocks, line: l } => {
                if row.is_empty() {
                    line = l;
                }
                row.push(Block::Subfigure { blocks, line: l });
            }
            other => {
                if !row.is_empty() {
                    let grouped = std::mem::take(&mut row);
                    if grouped.len() > 1 {
                        out.push(Block::Row {
                            blocks: grouped,
                            line,
                        });
                    } else {
                        out.extend(grouped);
                    }
                }
                out.push(other);
            }
        }
    }
    if !row.is_empty() {
        if row.len() > 1 {
            out.push(Block::Row { blocks: row, line });
        } else {
            out.extend(row);
        }
    }
    out
}

/// LaTeX floats do not interrupt the surrounding paragraph, so paragraphs
/// separated only by figure/table blocks are merged and the floats are moved
/// ahead of the combined paragraph.
fn extract_tables(blocks: &mut Vec<Block>, out: &mut Vec<TableBlock>) {
    let mut i = 0;
    while i < blocks.len() {
        let found = match &mut blocks[i] {
            Block::Table(_) => {
                if let Block::Table(t) = blocks.remove(i) {
                    out.push(t);
                    true
                } else {
                    false
                }
            }
            Block::Aligned { blocks, .. } | Block::Quote(blocks) => {
                extract_tables(blocks, out);
                false
            }
            _ => false,
        };
        if !found {
            i += 1;
        }
    }
}

fn extract_first_table(blocks: &mut Vec<Block>) -> Option<TableBlock> {
    let mut i = 0;
    while i < blocks.len() {
        match &mut blocks[i] {
            Block::Table(_) => {
                if let Block::Table(t) = blocks.remove(i) {
                    return Some(t);
                }
                return None;
            }
            Block::Aligned { blocks, .. } => {
                if let Some(t) = extract_first_table(blocks) {
                    return Some(t);
                }
            }
            Block::Quote(blocks) => {
                if let Some(t) = extract_first_table(blocks) {
                    return Some(t);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn merge_float_paragraphs(blocks: Vec<Block>) -> Vec<Block> {
    let mut out = Vec::new();
    let mut floats: Vec<Block> = Vec::new();
    let mut para: Option<Paragraph> = None;
    let mut after_float = false;
    for block in blocks {
        match block {
            Block::Figure(_) | Block::Table(_) => {
                let here = match &block {
                    Block::Figure(f) => f.placement.contains('h'),
                    Block::Table(t) => t.placement.contains('h'),
                    _ => false,
                };
                if here {
                    // A [h] float occupies its source position; do not move
                    // it ahead of the surrounding paragraphs.
                    if let Some(p) = para.take() {
                        out.push(Block::Paragraph(p));
                    }
                    // Flush any page floats collected before this here-float
                    // so source order is preserved.
                    out.append(&mut floats);
                    out.push(block);
                    after_float = false;
                } else if para.is_some() {
                    floats.push(block);
                    after_float = true;
                } else {
                    out.push(block);
                }
            }
            Block::Paragraph(p) => {
                if after_float && p.break_before {
                    // A blank line after the float ends the interrupted
                    // paragraph: the float stays between the two paragraphs
                    // instead of being pulled ahead of the first one.
                    if let Some(done) = para.take() {
                        out.push(Block::Paragraph(done));
                    }
                    out.append(&mut floats);
                    para = Some(p);
                    after_float = false;
                    continue;
                }
                if let Some(acc) = &mut para {
                    if after_float {
                        // A newline after a float is still interword space;
                        // keep the paragraph flowing without gluing the two
                        // runs together.
                        let needs_space = !matches!(
                            acc.inlines.last(),
                            Some(Inline::Text { text, .. }) if text.ends_with(' ')
                                || text.ends_with('\u{a0}')
                        ) && !matches!(
                            p.inlines.first(),
                            Some(Inline::Text { text, .. }) if text.starts_with(' ')
                                || text.starts_with('\u{a0}')
                        );
                        if needs_space {
                            let style = acc
                                .inlines
                                .iter()
                                .rev()
                                .find_map(|i| match i {
                                    Inline::Text { style, .. } => Some(*style),
                                    _ => None,
                                })
                                .unwrap_or_default();
                            // A float between two runs of text leaves one
                            // interword space.  LaTeX restores the
                            // spacefactor saved at \\begin{float}, so when
                            // the preceding text ends a sentence these are
                            // sentence spaces (width plus \\fontdimen7 and
                            // triple stretch).
                            let sentence = acc
                                .inlines
                                .iter()
                                .rev()
                                .find_map(|i| match i {
                                    Inline::Text { text, .. } => text.chars().last(),
                                    Inline::Math(_) => Some('x'),
                                    _ => None,
                                })
                                .is_some_and(|c| matches!(c, '.' | '!' | '?'));
                            for _ in 0..floats.len().max(1) {
                                if sentence {
                                    acc.inlines.push(Inline::StretchSpace {
                                        width: Length::Em(0.444444),
                                        stretch: Length::Em(0.499997),
                                        shrink: Length::Em(0.037036),
                                    });
                                } else {
                                    acc.inlines.push(Inline::Text {
                                        text: " ".into(),
                                        style,
                                    });
                                }
                            }
                        }
                        acc.inlines.extend(p.inlines);
                        after_float = false;
                    } else {
                        let done = std::mem::replace(acc, p);
                        out.append(&mut floats);
                        out.push(Block::Paragraph(done));
                    }
                } else {
                    out.append(&mut floats);
                    para = Some(p);
                }
            }
            other => {
                if let Some(p) = para.take() {
                    out.append(&mut floats);
                    out.push(Block::Paragraph(p));
                }
                after_float = false;
                out.push(other);
            }
        }
    }
    if let Some(p) = para {
        out.append(&mut floats);
        out.push(Block::Paragraph(p));
    }
    out
}

fn current_date() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0)
        });
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    let months = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    format!("{} {}, {}", months[(m - 1) as usize], d, y)
}

fn scan_documentclass(source: &str) -> (String, Vec<String>) {
    let mut name = "article".to_string();
    let mut options = Vec::new();
    let Some(pos) = source.find("\\documentclass") else {
        return (name, options);
    };
    let mut rest = &source[pos + "\\documentclass".len()..];
    rest = rest.trim_start();
    if rest.starts_with('[') {
        if let Some(end) = rest.find(']') {
            options = rest[1..end]
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            rest = &rest[end + 1..];
        }
    }
    rest = rest.trim_start();
    if rest.starts_with('{') {
        if let Some(end) = rest.find('}') {
            name = rest[1..end].trim().to_string();
        }
    }
    (name, options)
}

fn is_algorithmic_command(name: &str) -> bool {
    matches!(
        name,
        "STATE"
            | "FOR"
            | "ENDFOR"
            | "IF"
            | "ELSIF"
            | "ELSE"
            | "ENDIF"
            | "WHILE"
            | "ENDWHILE"
            | "REPEAT"
            | "UNTIL"
            | "LOOP"
            | "ENDLOOP"
            | "REQUIRE"
            | "ENSURE"
            | "RETURN"
            | "PRINT"
            | "COMMENT"
    )
}

fn is_paragraph_breaker(name: &str) -> bool {
    symbols::is_block_command(name)
        || matches!(
            name,
            "begin"
                | "end"
                | "item"
                | "bibitem"
                | "label"
                | "caption"
                | "maketitle"
                | "tableofcontents"
                | "appendix"
                | "bibliography"
                | "bibliographystyle"
                | "include"
                | "input"
                | "["
                | "]"
        )
}

fn parse_trim_bp(value: &str) -> f64 {
    let value = value.trim();
    let split = value
        .char_indices()
        .find(|(_, c)| c.is_ascii_alphabetic())
        .map(|(i, _)| i)
        .unwrap_or(value.len());
    let number: f64 = value[..split].trim().parse().unwrap_or(0.0);
    match value[split..].trim() {
        "cm" => number * 72.0 / 2.54,
        "mm" => number * 72.0 / 25.4,
        "in" => number * 72.0,
        "pt" => number * 72.0 / 72.27,
        "pc" => number * 12.0 * 72.0 / 72.27,
        _ => number,
    }
}

fn inline_text_from_tokens(tokens: &[Token]) -> String {
    let mut out = String::new();
    for token in tokens {
        match &token.kind {
            TokenKind::Char(_, Cat::BeginGroup) | TokenKind::Char(_, Cat::EndGroup) => {}
            TokenKind::Char('&', Cat::Align) => out.push(' '),
            TokenKind::Char(c, _) => out.push(*c),
            TokenKind::Control(name) if &**name == "\\" => out.push(' '),
            TokenKind::Verbatim(text) => out.push_str(text),
            _ => {}
        }
    }
    out
}

fn extend_inlines(out: &mut Vec<Inline>, more: Vec<Inline>) {
    for item in more {
        match item {
            Inline::Text { text, style } => {
                if let Some(Inline::Text {
                    text: prev,
                    style: prev_style,
                }) = out.last_mut()
                {
                    if *prev_style == style {
                        prev.push_str(&text);
                        continue;
                    }
                }
                out.push(Inline::Text { text, style });
            }
            other => out.push(other),
        }
    }
}

fn trim_inlines(inlines: &mut Vec<Inline>) {
    while let Some(Inline::Text { text, .. }) = inlines.first_mut() {
        let start = text.len() - text.trim_start().len();
        if start == 0 {
            break;
        }
        if start == text.len() {
            inlines.remove(0);
        } else {
            text.drain(..start);
            break;
        }
    }
    while let Some(Inline::Text { text, .. }) = inlines.last_mut() {
        let end = text.trim_end().len();
        if end == 0 {
            inlines.pop();
            continue;
        }
        if end < text.len() {
            text.truncate(end);
        }
        break;
    }
}

fn normalize_tex_text(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '-' {
            if i + 2 < chars.len() && chars[i + 1] == '-' && chars[i + 2] == '-' {
                out.push('—');
                i += 3;
                continue;
            }
            if i + 1 < chars.len() && chars[i + 1] == '-' {
                out.push('–');
                i += 2;
                continue;
            }
        }
        if c == '`' {
            if i + 1 < chars.len() && chars[i + 1] == '`' {
                out.push('“');
                i += 2;
                continue;
            }
            out.push('‘');
            i += 1;
            continue;
        }
        if c == '\'' {
            if i + 1 < chars.len() && chars[i + 1] == '\'' {
                out.push('”');
                i += 2;
                continue;
            }
            out.push('’');
            i += 1;
            continue;
        }
        if c == '!' && i + 1 < chars.len() && chars[i + 1] == '`' {
            out.push('¡');
            i += 2;
            continue;
        }
        if c == '?' && i + 1 < chars.len() && chars[i + 1] == '`' {
            out.push('¿');
            i += 2;
            continue;
        }
        out.push(c);
        i += 1;
    }
    // TeX collapses source spaces; the lexer already did that.
    out.nfc().collect()
}

/// `\bibitem` bodies frequently begin with a braced author group such as
/// `{\sc L.~M. Adleman}`.  The block parser turns that group into its own
/// paragraph; in TeX it is just the start of the entry's paragraph.  Join
/// consecutive paragraphs so author-year bibliographies flow normally.
fn is_number_lead(p: &Paragraph) -> bool {
    if p.inlines.len() != 1 {
        return false;
    }
    if let Inline::Text { text, .. } = &p.inlines[0] {
        let t = text.trim();
        !t.is_empty()
            && t.chars()
                .all(|c| c.is_ascii_digit() || c == '.' || c == '*')
            && t.chars().any(|c| c.is_ascii_digit())
    } else {
        false
    }
}

fn is_em_lead(p: &Paragraph) -> bool {
    let Some(Inline::Text { text, style }) = p.inlines.first() else {
        return false;
    };
    if !style.italic {
        return false;
    }
    let t = text.trim().trim_end_matches('.');
    !t.is_empty() && t.split_whitespace().count() <= 3
}

/// `\par {\bf 1.3} {\it Remark.} The functional ...` is one TeX paragraph.
/// The block parser sees the style groups as separate paragraphs; join the
/// numeric lead-in, the italic label and the following body again.
fn merge_leadin_paragraphs(blocks: Vec<Block>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    let mut i = 0usize;
    while i < blocks.len() {
        let is_lead = matches!(&blocks[i], Block::Paragraph(p) if is_number_lead(p));
        if is_lead
            && i + 2 < blocks.len()
            && matches!(&blocks[i + 1], Block::Paragraph(p) if is_em_lead(p))
        {
            if let (Block::Paragraph(head0), Block::Paragraph(label), Block::Paragraph(body)) =
                (&blocks[i], &blocks[i + 1], &blocks[i + 2])
            {
                let mut head = head0.clone();
                head.inlines.push(Inline::Space(Length::Em(0.333)));
                head.inlines.extend(label.inlines.iter().cloned());
                head.inlines.push(Inline::Space(Length::Em(0.333)));
                head.inlines.extend(body.inlines.iter().cloned());
                out.push(Block::Paragraph(head));
                i += 3;
                continue;
            }
        }
        out.push(blocks[i].clone());
        i += 1;
    }
    out
}

/// LaTeX's `\LaTeX`: `L\kern-.36em` then a script-size A in a vbox to the
/// T height, `\kern-.15em`, and `\TeX` (`T`, lowered E, X).
fn latex_logo(style: TextStyle) -> Vec<Inline> {
    let mut base = style;
    base.family = FontFamily::Serif;
    base.bold = false;
    base.italic = false;
    let em = base.size_pt();
    let mut text = |t: &str, size: f64| Inline::Text {
        text: t.into(),
        style: TextStyle {
            size: (size * 100.0).round() as u16,
            ..base
        },
    };
    vec![
        text("L", em),
        Inline::Kern(Length::Em(-0.36)),
        Inline::Raised {
            dy: Length::Em(0.2066),
            children: vec![text("A", em * 0.7)],
        },
        Inline::Kern(Length::Em(-0.3096)),
        text("T", em),
        Inline::Kern(Length::Em(-0.1667)),
        Inline::Raised {
            dy: Length::Em(-0.21525),
            children: vec![text("E", em)],
        },
        Inline::Kern(Length::Em(-0.125)),
        text("X", em),
    ]
}

fn merge_bib_blocks(blocks: Vec<Block>) -> Vec<Block> {
    let mut out = Vec::new();
    let mut pending: Option<Paragraph> = None;
    for block in blocks {
        match block {
            Block::Paragraph(mut q) => {
                if let Some(mut p) = pending.take() {
                    // `{LeCun}, Y.` splits into a group paragraph and the
                    // rest; TeX has no interword space before the comma.
                    let punctuation = q
                        .inlines
                        .first()
                        .and_then(|i| match i {
                            Inline::Text { text, .. } => text.chars().next(),
                            _ => None,
                        })
                        .is_some_and(|c| ",;:.!?)]}".contains(c));
                    if !punctuation {
                        p.inlines.push(Inline::Space(Length::Em(0.333)));
                    }
                    p.inlines.append(&mut q.inlines);
                    pending = Some(p);
                } else {
                    pending = Some(q);
                }
            }
            other => {
                if let Some(p) = pending.take() {
                    out.push(Block::Paragraph(p));
                }
                out.push(other);
            }
        }
    }
    if let Some(p) = pending {
        out.push(Block::Paragraph(p));
    }
    out
}

/// `\url{...}` uses `\#`/`\%`/`\&` escapes; the printed URL drops the
/// backslash (and the link target is the unescaped form).
fn unescape_url(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\'
            && let Some(&next) = chars.peek()
            && matches!(next, '#' | '%' | '&' | '_' | '{' | '}' | '$')
        {
            out.push(next);
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

/// `\url` and `\nolinkurl` may break between any two characters; emit
/// zero-width breakpoints so a long URL does not force a whole line.
fn url_break_inlines(url: &str, style: TextStyle) -> Vec<Inline> {
    let mut out = Vec::new();
    for (i, c) in url.chars().enumerate() {
        if i > 0 {
            out.push(Inline::BreakOpportunity);
        }
        out.push(Inline::Text {
            text: c.to_string(),
            style,
        });
    }
    out
}

fn value_key(name: &str) -> String {
    name.trim().trim_start_matches('\\').to_string()
}

fn parse_length_string(s: &str) -> Length {
    let (tokens, _) = lex(s);
    parse_length_tokens(&tokens)
}

fn tokens_skip_space(tokens: &[Token], i: &mut usize) {
    while *i < tokens.len() && tokens[*i].is_space() {
        *i += 1;
    }
}

fn tokens_paren_pair(tokens: &[Token], i: &mut usize) -> Option<(f64, f64)> {
    tokens_skip_space(tokens, i);
    if *i >= tokens.len() || !tokens[*i].is_char('(') {
        return None;
    }
    *i += 1;
    let mut s = String::new();
    while *i < tokens.len() {
        let t = &tokens[*i];
        *i += 1;
        if t.is_char(')') {
            break;
        }
        s.push_str(&t.display());
    }
    let mut parts = s.split(',');
    let x = parts.next()?.trim().parse::<f64>().ok()?;
    let y = parts.next()?.trim().parse::<f64>().ok()?;
    Some((x, y))
}

fn tokens_group(tokens: &[Token], i: &mut usize) -> Option<Vec<Token>> {
    tokens_skip_space(tokens, i);
    if *i >= tokens.len() || !tokens[*i].is_begin_group() {
        return None;
    }
    *i += 1;
    let mut depth = 1usize;
    let mut out = Vec::new();
    while *i < tokens.len() {
        let t = tokens[*i].clone();
        *i += 1;
        if t.is_begin_group() {
            depth += 1;
            out.push(t);
        } else if t.is_end_group() {
            depth -= 1;
            if depth == 0 {
                break;
            }
            out.push(t);
        } else {
            out.push(t);
        }
    }
    Some(out)
}

fn tokens_bracket_words(tokens: &[Token], i: &mut usize) -> Option<String> {
    tokens_skip_space(tokens, i);
    if *i >= tokens.len() || !tokens[*i].is_char('[') {
        return None;
    }
    *i += 1;
    let mut s = String::new();
    while *i < tokens.len() {
        let t = &tokens[*i];
        *i += 1;
        if t.is_char(']') {
            break;
        }
        s.push_str(&t.display());
    }
    Some(s)
}

fn tokens_group_number(tokens: &[Token], i: &mut usize) -> Option<f64> {
    let group = tokens_group(tokens, i)?;
    let s = tokens_to_string(&group);
    let trimmed = s.trim();
    let mut num = String::new();
    for c in trimmed.chars() {
        if c.is_ascii_digit() || c == '.' || c == '-' || c == '+' {
            num.push(c);
        } else {
            break;
        }
    }
    let value = num.parse::<f64>().ok()?;
    let unit = trimmed[num.len()..].trim();
    Some(match unit {
        "pt" | "" => value,
        "mm" => value * 72.27 / 25.4,
        "cm" => value * 72.27 / 2.54,
        "in" => value * 72.27,
        "bp" => value * 72.27 / 72.0,
        "em" => value * 10.0,
        "ex" => value * 4.3,
        _ => value,
    })
}

fn parse_length_tokens(tokens: &[Token]) -> Length {
    let s = tokens_to_string(tokens);
    let s = s.trim();
    if s.is_empty() {
        return Length::ZERO;
    }
    if let Some(name) = s.strip_prefix('\\') {
        return Length::Named(name.trim().into());
    }
    for name in [
        "textwidth",
        "linewidth",
        "columnwidth",
        "textheight",
        "parindent",
    ] {
        let suffix = format!("\\{name}");
        if let Some(prefix) = s.strip_suffix(&suffix) {
            if let Ok(factor) = prefix.trim().parse::<f64>() {
                return Length::Factor(factor, name.into());
            }
        }
    }
    let mut num = String::new();
    let mut unit = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' || c == '-' || c == '+' {
            if unit.is_empty() {
                num.push(c);
            }
        } else if !c.is_whitespace() {
            unit.push(c);
        }
    }
    let value: f64 = num.parse().unwrap_or(0.0);
    match unit.as_str() {
        "pt" => Length::Pt(value),
        "bp" => Length::Pt(value * 72.27 / 72.0),
        "in" => Length::Pt(value * 72.27),
        "cm" => Length::Pt(value * 72.27 / 2.54),
        "mm" => Length::Pt(value * 72.27 / 25.4),
        "pc" => Length::Pt(value * 12.0),
        "em" => Length::Em(value),
        "ex" => Length::Ex(value),
        _ => Length::Pt(value),
    }
}

fn parse_column_spec(tokens: &[Token]) -> Vec<ColumnSpec> {
    parse_column_spec_with(tokens, &HashMap::new())
}

fn parse_column_spec_with(
    tokens: &[Token],
    custom: &HashMap<char, (usize, String)>,
) -> Vec<ColumnSpec> {
    let mut cols = Vec::new();
    let mut i = 0;
    let mut border_left = false;
    let mut guard_left = false;
    while i < tokens.len() {
        let t = &tokens[i];
        match t.as_char() {
            Some('l') => {
                cols.push(ColumnSpec {
                    align: ColumnAlign::Left,
                    valign: ColumnValign::Top,
                    width: None,
                    left_border: border_left,
                    right_border: false,
                    left_guard: guard_left,
                    right_guard: false,
                });
                border_left = false;
            }
            Some('c') | Some('S') => {
                cols.push(ColumnSpec {
                    align: ColumnAlign::Center,
                    valign: ColumnValign::Top,
                    width: None,
                    left_border: border_left,
                    right_border: false,
                    left_guard: guard_left,
                    right_guard: false,
                });
                border_left = false;
            }
            Some('r') => {
                cols.push(ColumnSpec {
                    align: ColumnAlign::Right,
                    valign: ColumnValign::Top,
                    width: None,
                    left_border: border_left,
                    right_border: false,
                    left_guard: guard_left,
                    right_guard: false,
                });
                border_left = false;
            }
            Some('|') => {
                border_left = true;
                if let Some(last) = cols.last_mut() {
                    last.right_border = true;
                }
            }
            Some('p') | Some('m') | Some('b') => {
                let width = if tokens.get(i + 1).is_some_and(|t| t.is_begin_group()) {
                    let (group, next) = math::take_group(tokens, i + 1);
                    // `next` is the token after the closing brace; the
                    // loop's own increment advances past it, so step back
                    // one to avoid skipping the following column letter.
                    i = next.saturating_sub(1);
                    Some(parse_length_tokens(&group))
                } else {
                    None
                };
                cols.push(ColumnSpec {
                    align: ColumnAlign::Left,
                    valign: match t.as_char() {
                        Some('m') => ColumnValign::Center,
                        Some('b') => ColumnValign::Bottom,
                        _ => ColumnValign::Top,
                    },
                    width,
                    left_border: border_left,
                    right_border: false,
                    left_guard: guard_left,
                    right_guard: false,
                });
                border_left = false;
            }
            Some('@') => {
                if tokens.get(i + 1).is_some_and(|t| t.is_begin_group()) {
                    let (_, next) = math::take_group(tokens, i + 1);
                    if cols.is_empty() {
                        guard_left = true;
                    } else if next >= tokens.len() {
                        if let Some(last) = cols.last_mut() {
                            last.right_guard = true;
                        }
                    }
                    i = next;
                    continue;
                }
            }
            Some('*') => {
                // *{n}{spec}: expand a repeated column specification.
                if i + 2 < tokens.len() {
                    if tokens[i + 1].is_begin_group() && tokens[i + 2].is_begin_group() {
                        let (count, _next) = math::take_group(tokens, i + 1);
                        let (spec, next2) = math::take_group(tokens, i + 2);
                        let n: usize = tokens_to_string(&count).trim().parse().unwrap_or(1);
                        for _ in 0..n {
                            cols.extend(parse_column_spec(&spec));
                        }
                        i = next2;
                        continue;
                    }
                }
            }
            Some(c) if custom.contains_key(&c) => {
                let (nargs, body) = custom.get(&c).cloned().unwrap_or((0, String::new()));
                let mut args = Vec::new();
                for _ in 0..nargs {
                    i += 1;
                    if tokens.get(i).is_some_and(|t| t.is_begin_group()) {
                        let (group, next) = math::take_group(tokens, i);
                        args.push(tokens_to_string(&group));
                        i = next.saturating_sub(1);
                    }
                }
                let width =
                    if body.contains("m{#1}") || body.contains("p{#1}") || body.contains("b{#1}") {
                        args.first()
                            .map(|a| parse_length_tokens(&crate::lexer::lex(a).0))
                    } else {
                        None
                    };
                let align = if body.contains("raggedright") || body.contains('l') {
                    ColumnAlign::Left
                } else if body.contains('r') {
                    ColumnAlign::Right
                } else {
                    ColumnAlign::Center
                };
                let valign = if body.contains("m{#1}") {
                    ColumnValign::Center
                } else if body.contains("b{#1}") {
                    ColumnValign::Bottom
                } else {
                    ColumnValign::Top
                };
                cols.push(ColumnSpec {
                    align,
                    valign,
                    width,
                    left_border: border_left,
                    right_border: false,
                    left_guard: guard_left,
                    right_guard: false,
                });
                border_left = false;
            }
            _ => {}
        }
        i += 1;
    }
    if cols.is_empty() {
        cols.push(ColumnSpec {
            align: ColumnAlign::Left,
            valign: ColumnValign::Top,
            width: None,
            left_border: false,
            right_border: false,
            left_guard: false,
            right_guard: false,
        });
    }
    cols
}

pub fn tokens_to_text(tokens: &[Token]) -> String {
    math::tokens_to_text(tokens)
}

pub fn parse_color(name: &str) -> Option<u32> {
    let name = name.trim();
    if let Some((base, rest)) = name.split_once('!') {
        let (pct, other) = match rest.split_once('!') {
            Some((p, o)) => (p, Some(o)),
            None => (rest, None),
        };
        let base = parse_color(base)?;
        let other = match other {
            Some(o) => parse_color(o)?,
            None => 0xffffff,
        };
        let pct: f64 = pct.trim().trim_end_matches('%').parse().ok()?;
        let t = (pct / 100.0).clamp(0.0, 1.0);
        let blend = |a: u32, b: u32| -> u32 {
            let mix = |sa: u32, sb: u32| (sa as f64 * t + sb as f64 * (1.0 - t)).round() as u32;
            (mix((a >> 16) & 0xff, (b >> 16) & 0xff) << 16)
                | (mix((a >> 8) & 0xff, (b >> 8) & 0xff) << 8)
                | mix(a & 0xff, b & 0xff)
        };
        return Some(blend(base, other));
    }
    let n = name.to_ascii_lowercase();
    Some(match n.as_str() {
        "black" => 0x000000,
        "white" => 0xffffff,
        "red" => 0xff0000,
        "green" => 0x00a000,
        "blue" => 0x0000ff,
        "cyan" => 0x00ffff,
        "magenta" => 0xff00ff,
        "yellow" => 0xffff00,
        "gray" | "grey" => 0x808080,
        "darkgray" | "darkgrey" => 0x404040,
        "lightgray" | "lightgrey" => 0xc0c0c0,
        "orange" => 0xff8000,
        "purple" => 0x800080,
        "brown" => 0x805020,
        "lime" => 0x80ff00,
        "olive" => 0x808000,
        "teal" => 0x008080,
        "violet" => 0x8000ff,
        "pink" => 0xff80c0,
        _ => {
            if let Some(hex) = n.strip_prefix('#') {
                if hex.len() == 6 {
                    return u32::from_str_radix(hex, 16).ok();
                }
            }
            return None;
        }
    })
}

fn alpha_number(mut n: i64, upper: bool) -> String {
    if n <= 0 {
        return String::new();
    }
    n = (n - 1) % 26 + 1;
    let c = if upper {
        (b'A' + (n - 1) as u8) as char
    } else {
        (b'a' + (n - 1) as u8) as char
    };
    c.to_string()
}

fn roman_number(mut n: i64) -> String {
    if n <= 0 {
        return n.to_string();
    }
    let table = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (v, s) in table {
        while n >= v {
            out.push_str(s);
            n -= v;
        }
    }
    out
}

#[cfg(test)]
mod column_spec_tests {
    use super::*;

    #[test]
    fn m_columns_keep_their_width_and_valign() {
        let (tokens, _) = crate::lexer::lex("m{3cm}m{3cm}m{3cm}m{0.1cm}m{3cm}");
        let cols = parse_column_spec(&tokens);
        assert_eq!(cols.len(), 5);
        assert_eq!(cols[0].width, Some(Length::Pt(85.35826771653544)));
        assert_eq!(cols[3].width, Some(Length::Pt(2.8452755905511813)));
        assert_eq!(cols[0].valign, ColumnValign::Center);
        assert_eq!(cols[3].valign, ColumnValign::Center);
    }

    #[test]
    fn p_and_b_columns_use_top_and_bottom_valign() {
        let (tokens, _) = crate::lexer::lex("p{1in}l b{2em}");
        let cols = parse_column_spec(&tokens);
        assert_eq!(cols.len(), 3);
        assert_eq!(cols[0].valign, ColumnValign::Top);
        assert_eq!(cols[1].valign, ColumnValign::Top);
        assert_eq!(cols[2].valign, ColumnValign::Bottom);
    }
}
