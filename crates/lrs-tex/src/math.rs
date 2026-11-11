//! A recursive-descent parser for LaTeX mathematics.
//!
//! Token collection is handled by the document parser; this module works on a
//! self-contained token slice.  That makes it cheap to reparse a single
//! display equation or an inline formula when its source changes.

use crate::ast::*;
use crate::diag::Diagnostics;
use crate::symbols;
use crate::token::{Cat, Token, TokenKind, tokens_to_string};
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Debug, Default)]
pub struct RowAnnotations {
    pub tag: Option<String>,
    pub no_number: bool,
    pub labels: Vec<String>,
}

/// Split a math token sequence at top-level `\\`.
pub fn split_rows(tokens: &[Token]) -> Vec<Vec<Token>> {
    let mut rows = vec![Vec::new()];
    let mut brace = 0i32;
    let mut env = 0i32;
    let mut i = 0;
    while i < tokens.len() {
        let t = &tokens[i];
        if t.is_begin_group() {
            brace += 1;
        } else if t.is_end_group() {
            brace -= 1;
        } else if t.is_control("begin") {
            env += 1;
        } else if t.is_control("end") {
            env = (env - 1).max(0);
        }
        let split = brace == 0 && env == 0 && t.is_control("\\");
        if split {
            rows.push(Vec::new());
            i += 1;
            // \\*[len] and \\[len] both carry an optional vertical skip.
            while i < tokens.len() && tokens[i].is_space() {
                i += 1;
            }
            if i < tokens.len() && tokens[i].is_char('*') {
                i += 1;
                while i < tokens.len() && tokens[i].is_space() {
                    i += 1;
                }
            }
            if i < tokens.len() && tokens[i].is_char('[') {
                let mut depth = 0;
                while i < tokens.len() {
                    if tokens[i].is_char('[') {
                        depth += 1;
                    } else if tokens[i].is_char(']') {
                        depth -= 1;
                        if depth == 0 {
                            i += 1;
                            break;
                        }
                    }
                    i += 1;
                }
            }
            continue;
        }
        rows.last_mut().unwrap().push(t.clone());
        i += 1;
    }
    if rows.last().is_some_and(|r| r.is_empty()) {
        rows.pop();
    }
    rows
}

/// Split a row at top-level `&`.
pub fn split_cells(tokens: &[Token]) -> Vec<Vec<Token>> {
    let mut cells = vec![Vec::new()];
    let mut brace = 0i32;
    let mut env = 0i32;
    for t in tokens {
        if t.is_begin_group() {
            brace += 1;
        } else if t.is_end_group() {
            brace -= 1;
        } else if t.is_control("begin") {
            env += 1;
        } else if t.is_control("end") {
            env = (env - 1).max(0);
        }
        if brace == 0 && env == 0 && matches!(t.kind, TokenKind::Char('&', Cat::Align)) {
            cells.push(Vec::new());
        } else {
            cells.last_mut().unwrap().push(t.clone());
        }
    }
    cells
}

/// Remove display-math annotations (`\tag`, `\notag`, `\label`) from a row.
pub fn extract_annotations(row: &[Token], diags: &mut Diagnostics) -> (Vec<Token>, RowAnnotations) {
    let mut out = Vec::with_capacity(row.len());
    let mut ann = RowAnnotations::default();
    let mut brace = 0i32;
    let mut env = 0i32;
    let mut i = 0;
    while i < row.len() {
        let t = &row[i];
        if t.is_begin_group() {
            brace += 1;
        } else if t.is_end_group() {
            brace -= 1;
        } else if t.is_control("begin") {
            env += 1;
        } else if t.is_control("end") {
            env = (env - 1).max(0);
        }
        if brace == 0 && env == 0 {
            if let Some(name) = t.control_name() {
                match name {
                    "tag" => {
                        i += 1;
                        if i < row.len() && row[i].is_char('*') {
                            i += 1;
                        }
                        if i < row.len() && row[i].is_begin_group() {
                            let (group, next) = take_group(row, i);
                            ann.tag = Some(tokens_to_text(&group));
                            i = next;
                            continue;
                        }
                    }
                    "notag" | "nonumber" => {
                        ann.no_number = true;
                        i += 1;
                        continue;
                    }
                    "label" => {
                        i += 1;
                        if i < row.len() && row[i].is_begin_group() {
                            let (group, next) = take_group(row, i);
                            ann.labels.push(tokens_to_string(&group).trim().to_string());
                            i = next;
                            continue;
                        }
                    }
                    "intertext" => {
                        diags.note(
                            t.line,
                            1,
                            "\\intertext is ignored in display math".to_string(),
                        );
                        i += 1;
                        if i < row.len() && row[i].is_begin_group() {
                            let (_, next) = take_group(row, i);
                            i = next;
                            continue;
                        }
                    }
                    _ => {}
                }
            }
        }
        out.push(t.clone());
        i += 1;
    }
    (out, ann)
}

pub fn take_group(tokens: &[Token], start: usize) -> (Vec<Token>, usize) {
    debug_assert!(tokens[start].is_begin_group());
    let mut depth = 0;
    let mut out = Vec::new();
    let mut i = start;
    while i < tokens.len() {
        let t = &tokens[i];
        if t.is_begin_group() {
            depth += 1;
            if depth == 1 {
                // Skip the outer opening brace.
                i += 1;
                continue;
            }
        } else if t.is_end_group() {
            depth -= 1;
            if depth == 0 {
                return (out, i + 1);
            }
        }
        out.push(t.clone());
        i += 1;
    }
    (out, i)
}

fn declaration_alphabet(name: &str) -> Option<MathAlphabet> {
    Some(match name {
        "rm" | "rmfamily" | "normalfont" | "mdseries" | "upshape" => MathAlphabet::Normal,
        "bf" | "bfseries" => MathAlphabet::Bold,
        "it" | "itshape" | "em" | "sl" | "slshape" => MathAlphabet::Italic,
        "sf" | "sffamily" => MathAlphabet::Sans,
        "tt" | "ttfamily" => MathAlphabet::Mono,
        _ => return None,
    })
}

pub fn parse_expr(tokens: &[Token], display: bool, diags: &mut Diagnostics) -> MathExpr {
    let mut p = MathParser::new(tokens, display, diags);
    p.parse_list(Stop::Top).0
}

pub fn parse_row(tokens: &[Token], display: bool, diags: &mut Diagnostics) -> Vec<MathExpr> {
    split_cells(tokens)
        .iter()
        .map(|cell| parse_expr(cell, display, diags))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    Top,
    Group,
    Right,
    Bracket,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum StopReason {
    End,
    Group,
    Amp,
    Row,
    Right,
    EndEnv(String),
    Bracket,
}

struct MathParser<'a> {
    tokens: &'a [Token],
    pos: usize,
    #[allow(dead_code)]
    display: bool,
    /// Extra skip captured from the most recent `\\[len]`.
    pending_row_skip: Option<Length>,
    diags: &'a mut Diagnostics,
}

impl<'a> MathParser<'a> {
    fn new(tokens: &'a [Token], display: bool, diags: &'a mut Diagnostics) -> Self {
        Self {
            tokens,
            pos: 0,
            display,
            pending_row_skip: None,
            diags,
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }
    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn skip_spaces(&mut self) {
        while self.peek().is_some_and(|t| t.is_space()) {
            self.pos += 1;
        }
    }

    fn parse_list(&mut self, stop: Stop) -> (Vec<MathNode>, StopReason) {
        let mut nodes = Vec::new();
        loop {
            self.skip_spaces();
            let Some(t) = self.peek().cloned() else {
                return (nodes, StopReason::End);
            };
            match &t.kind {
                TokenKind::Char('}', Cat::EndGroup) => {
                    self.pos += 1;
                    if stop == Stop::Group {
                        return (nodes, StopReason::Group);
                    }
                    self.diags.warning(t.line, 1, "unmatched '}' in math");
                    continue;
                }
                TokenKind::Char('&', Cat::Align) => {
                    self.pos += 1;
                    return (nodes, StopReason::Amp);
                }
                TokenKind::Control(name) if &**name == "\\" => {
                    self.pos += 1;
                    // \\*[len] and \\[len] carry an optional vertical skip.
                    self.skip_spaces();
                    if self.peek().is_some_and(|t| t.is_char('*')) {
                        self.pos += 1;
                        self.skip_spaces();
                    }
                    if self.peek().is_some_and(|t| t.is_char('[')) {
                        if let Some(group) = self.take_bracket() {
                            self.pending_row_skip = Some(parse_length_tokens(&group, false));
                        }
                    }
                    return (nodes, StopReason::Row);
                }
                TokenKind::Control(name) if &**name == "right" => {
                    self.pos += 1;
                    if stop == Stop::Right {
                        return (nodes, StopReason::Right);
                    }
                    let _ = self.read_delimiter();
                    continue;
                }
                TokenKind::Control(name) if &**name == "end" => {
                    self.pos += 1;
                    let name = self.read_env_name().unwrap_or_default();
                    return (nodes, StopReason::EndEnv(name));
                }
                TokenKind::Control(name) if name.as_ref() == "]" && stop == Stop::Bracket => {
                    self.pos += 1;
                    return (nodes, StopReason::Bracket);
                }
                TokenKind::Char(']', _) if stop == Stop::Bracket => {
                    self.pos += 1;
                    return (nodes, StopReason::Bracket);
                }
                TokenKind::Control(name)
                    if &**name == "over" || &**name == "atop" || &**name == "choose" =>
                {
                    let name = name.clone();
                    self.pos += 1;
                    let (rhs, reason) = self.parse_list(stop);
                    let bar = &*name != "atop";
                    let mut frac = MathNode::Frac {
                        num: Box::new(MathNode::Row(nodes)),
                        den: Box::new(MathNode::Row(rhs)),
                        bar,
                        style: FracStyle::Normal,
                    };
                    if &*name == "choose" {
                        frac = MathNode::Delim {
                            left: Delimiter::Char('('),
                            right: Delimiter::Char(')'),
                            body: Box::new(frac),
                        };
                    }
                    return (vec![frac], reason);
                }
                TokenKind::Control(name) if &**name == "limits" || &**name == "nolimits" => {
                    let yes = &**name == "limits";
                    self.pos += 1;
                    if let Some(last) = nodes.last_mut() {
                        set_limits(last, if yes { Limits::Yes } else { Limits::No });
                    }
                    continue;
                }
                TokenKind::Control(name)
                    if matches!(
                        &**name,
                        "displaystyle" | "textstyle" | "scriptstyle" | "scriptscriptstyle"
                    ) =>
                {
                    let style = match &**name {
                        "displaystyle" => MathStyle::Display,
                        "textstyle" => MathStyle::Text,
                        "scriptstyle" => MathStyle::Script,
                        _ => MathStyle::ScriptScript,
                    };
                    self.pos += 1;
                    let (body, reason) = self.parse_list(stop);
                    nodes.push(MathNode::Style {
                        style,
                        body: Box::new(MathNode::Row(body)),
                    });
                    return (nodes, reason);
                }
                TokenKind::Control(name) if &**name == "hline" || &**name == "hdashline" => {
                    self.pos += 1;
                    continue;
                }
                TokenKind::Control(name) if &**name == "cline" => {
                    self.pos += 1;
                    self.read_group_tokens();
                    continue;
                }
                _ => {}
            }
            let empty_base = self.peek().is_some_and(|t| {
                matches!(
                    &t.kind,
                    TokenKind::Char('^', Cat::Superscript) | TokenKind::Char('_', Cat::Subscript)
                )
            });
            let mut atom = if empty_base {
                MathNode::Row(Vec::new())
            } else {
                let before = self.pos;
                let Some(atom) = self.parse_atom() else {
                    // Ensure progress even if the atom parser rejected a token
                    // without consuming it.
                    if self.pos == before && self.pos < self.tokens.len() {
                        self.pos += 1;
                    }
                    continue;
                };
                atom
            };
            atom = self.parse_scripts(atom);
            nodes.push(atom);
        }
    }

    fn take_bracket(&mut self) -> Option<Vec<Token>> {
        let mut depth = 0i32;
        let start = self.pos;
        let mut end = None;
        while let Some(t) = self.next() {
            if t.is_char('[') {
                depth += 1;
            } else if t.is_char(']') {
                depth -= 1;
                if depth == 0 {
                    end = Some(self.pos - 1);
                    break;
                }
            }
        }
        end.map(|e| self.tokens[start + 1..e].to_vec())
    }

    fn skip_bracket(&mut self) {
        let mut depth = 0i32;
        while let Some(t) = self.next() {
            if t.is_char('[') {
                depth += 1;
            } else if t.is_char(']') {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
        }
    }

    fn parse_scripts(&mut self, mut base: MathNode) -> MathNode {
        let mut sup: Option<MathNode> = None;
        let mut sub: Option<MathNode> = None;
        let mut primes = 0u8;
        loop {
            self.skip_spaces();
            let Some(t) = self.peek().cloned() else { break };
            match &t.kind {
                TokenKind::Char('\'', _) => {
                    self.pos += 1;
                    primes = primes.saturating_add(1);
                }
                TokenKind::Char('^', Cat::Superscript) => {
                    self.pos += 1;
                    let node = self.parse_script_operand();
                    sup = merge_script(sup, node);
                }
                TokenKind::Char('_', Cat::Subscript) => {
                    self.pos += 1;
                    let node = self.parse_script_operand();
                    sub = merge_script(sub, node);
                }
                TokenKind::Control(name) if &**name == "limits" => {
                    self.pos += 1;
                    set_limits(&mut base, Limits::Yes);
                }
                TokenKind::Control(name) if &**name == "nolimits" => {
                    self.pos += 1;
                    set_limits(&mut base, Limits::No);
                }
                _ => break,
            }
        }
        if sup.is_none() && sub.is_none() && primes == 0 {
            return base;
        }
        if primes > 0 {
            let prime_ch = if primes == 1 {
                '′'
            } else if primes == 2 {
                '″'
            } else {
                '‴'
            };
            let prime = MathNode::Symbol(MathSymbol {
                ch: prime_ch,
                class: AtomClass::Ord,
                alphabet: MathAlphabet::Normal,
                fallback: None,
            });
            sup = Some(match sup {
                Some(s) => MathNode::Row(vec![prime, s]),
                None => prime,
            });
        }
        // TeX's make_math_accent swaps sub/superscripts into a single
        // character nucleus, so \widehat v_t accents v_t as one box.
        if let MathNode::Accent { kind, body } = &base {
            if matches!(**body, MathNode::Symbol(_)) {
                let inner = MathNode::Script {
                    base: body.clone(),
                    sup: sup.map(Box::new),
                    sub: sub.map(Box::new),
                    primes,
                };
                return MathNode::Accent {
                    kind: *kind,
                    body: Box::new(inner),
                };
            }
        }
        MathNode::Script {
            base: Box::new(base),
            sup: sup.map(Box::new),
            sub: sub.map(Box::new),
            primes,
        }
    }

    fn parse_script_operand(&mut self) -> MathNode {
        self.skip_spaces();
        if self.peek().is_some_and(|t| t.is_begin_group()) {
            self.pos += 1;
            let mut alphabet = None;
            loop {
                self.skip_spaces();
                let Some(Token {
                    kind: TokenKind::Control(name),
                    ..
                }) = self.peek()
                else {
                    break;
                };
                let Some(a) = declaration_alphabet(name) else {
                    break;
                };
                alphabet = Some(a);
                self.pos += 1;
            }
            let (nodes, _) = self.parse_list(Stop::Group);
            let row = MathNode::Row(nodes);
            if let Some(alphabet) = alphabet {
                MathNode::Styled {
                    alphabet,
                    body: Box::new(row),
                }
            } else {
                row
            }
        } else {
            self.parse_atom().unwrap_or_else(|| MathNode::Row(vec![]))
        }
    }

    fn parse_atom(&mut self) -> Option<MathNode> {
        let t = self.next()?;
        match t.kind {
            TokenKind::Verbatim(v) => Some(MathNode::Text(v.to_string())),
            TokenKind::Char(c, cat) => {
                if cat == Cat::BeginGroup {
                    let mut alphabet = None;
                    loop {
                        self.skip_spaces();
                        let Some(Token {
                            kind: TokenKind::Control(name),
                            ..
                        }) = self.peek()
                        else {
                            break;
                        };
                        let Some(a) = declaration_alphabet(name) else {
                            break;
                        };
                        alphabet = Some(a);
                        self.pos += 1;
                    }
                    let (nodes, _) = self.parse_list(Stop::Group);
                    let row = MathNode::Row(nodes);
                    return Some(if let Some(alphabet) = alphabet {
                        MathNode::Styled {
                            alphabet,
                            body: Box::new(row),
                        }
                    } else {
                        row
                    });
                }
                if cat == Cat::Superscript || cat == Cat::Subscript {
                    // Script without a base: attach to an empty ord.
                    return Some(MathNode::Symbol(MathSymbol {
                        ch: c,
                        class: AtomClass::Ord,
                        alphabet: MathAlphabet::Normal,
                        fallback: None,
                    }));
                }
                Some(char_symbol(c))
            }
            TokenKind::Control(name) => self.parse_command(&name, t.line),
        }
    }

    fn parse_command(&mut self, name: &str, line: u32) -> Option<MathNode> {
        match name {
            "frac" | "dfrac" | "tfrac" | "cfrac" | "binom" => {
                let num = self.parse_group_expr();
                let den = self.parse_group_expr();
                let (bar, style, delims) = match name {
                    "dfrac" => (true, FracStyle::Display, None),
                    "tfrac" => (true, FracStyle::Text, None),
                    "binom" => (
                        false,
                        FracStyle::NoBar,
                        Some((Delimiter::Char('('), Delimiter::Char(')'))),
                    ),
                    _ => (true, FracStyle::Normal, None),
                };
                let mut node = MathNode::Frac {
                    num: Box::new(num),
                    den: Box::new(den),
                    bar,
                    style,
                };
                if let Some((l, r)) = delims {
                    node = MathNode::Delim {
                        left: l,
                        right: r,
                        body: Box::new(node),
                    };
                }
                Some(node)
            }
            "genfrac" => {
                let left = self.read_group_tokens();
                let right = self.read_group_tokens();
                let thickness = self.read_group_tokens();
                let style_tokens = self.read_group_tokens();
                let num = self.parse_group_expr();
                let den = self.parse_group_expr();
                let left =
                    delimiter_from_text(&tokens_to_string(&left)).unwrap_or(Delimiter::Empty);
                let right =
                    delimiter_from_text(&tokens_to_string(&right)).unwrap_or(Delimiter::Empty);
                let style = match tokens_to_string(&style_tokens).trim() {
                    "0" => FracStyle::Display,
                    "1" => FracStyle::Text,
                    "2" => FracStyle::Script,
                    "3" => FracStyle::ScriptScript,
                    _ => FracStyle::Normal,
                };
                let bar = !thickness.is_empty();
                let mut node = MathNode::Frac {
                    num: Box::new(num),
                    den: Box::new(den),
                    bar,
                    style,
                };
                if !matches!(left, Delimiter::Empty) || !matches!(right, Delimiter::Empty) {
                    node = MathNode::Delim {
                        left,
                        right,
                        body: Box::new(node),
                    };
                }
                Some(node)
            }
            "sqrt" => {
                self.skip_spaces();
                let index = if self.peek().is_some_and(|t| t.is_char('[')) {
                    self.pos += 1;
                    let (nodes, _) = self.parse_list(Stop::Bracket);
                    Some(Box::new(MathNode::Row(nodes)))
                } else {
                    None
                };
                let body = self.parse_group_expr();
                Some(MathNode::Sqrt {
                    index,
                    body: Box::new(body),
                })
            }
            "left" => {
                let left = self.read_delimiter();
                let (nodes, reason) = self.parse_list(Stop::Right);
                if reason != StopReason::Right {
                    self.diags
                        .warning(line, 1, "\\left without matching \\right");
                }
                let right = self.read_delimiter();
                Some(MathNode::Delim {
                    left,
                    right,
                    body: Box::new(MathNode::Row(nodes)),
                })
            }
            "right" => None,
            "middle" => {
                let d = self.read_delimiter();
                Some(MathNode::Symbol(MathSymbol {
                    ch: symbols::math_delimiter_char(&d).unwrap_or('|'),
                    class: AtomClass::Rel,
                    alphabet: MathAlphabet::Normal,
                    fallback: None,
                }))
            }
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "Bigl" | "biggl" | "Biggl" | "bigr"
            | "Bigr" | "biggr" | "Biggr" | "bigm" | "Bigm" | "biggm" | "Biggm" => {
                let size = match name
                    .trim_start_matches("big")
                    .trim_end_matches(['l', 'r', 'm'])
                {
                    "" => 1,
                    "g" => 2,
                    _ => 1,
                };
                let size = if name.contains("Bigg") {
                    4
                } else if name.contains("bigg") {
                    3
                } else if name.contains("Big") {
                    2
                } else {
                    size
                };
                let delim = self.read_delimiter();
                Some(MathNode::ScaledDelim { delim, size })
            }
            "text" | "mbox" | "textrm" | "textnormal" | "textup" => {
                let group = self.read_group_tokens();
                Some(MathNode::Text(tokens_to_text(&group)))
            }
            "textbf" => {
                let group = self.read_group_tokens();
                Some(MathNode::TextStyled {
                    text: tokens_to_text(&group),
                    family: 0,
                    bold: true,
                    smallcaps: false,
                })
            }
            "textsc" | "sc" => {
                let group = self.read_group_tokens();
                Some(MathNode::TextStyled {
                    text: tokens_to_text(&group),
                    family: 0,
                    bold: false,
                    smallcaps: true,
                })
            }
            "textsf" => {
                let group = self.read_group_tokens();
                Some(MathNode::TextStyled {
                    text: tokens_to_text(&group),
                    family: 1,
                    bold: false,
                    smallcaps: false,
                })
            }
            "texttt" => {
                let group = self.read_group_tokens();
                Some(MathNode::TextStyled {
                    text: tokens_to_text(&group),
                    family: 2,
                    bold: false,
                    smallcaps: false,
                })
            }
            "operatorname" => {
                let group = self.read_group_tokens();
                let text = tokens_to_text(&group);
                Some(MathNode::Op {
                    text,
                    limits: Limits::Auto,
                    class: AtomClass::Op,
                })
            }
            "mathop" | "mathbin" | "mathrel" | "mathord" | "mathopen" | "mathclose"
            | "mathpunct" | "mathinner" => {
                let body = self.parse_group_expr();
                let class = match name {
                    "mathop" => AtomClass::Op,
                    "mathbin" => AtomClass::Bin,
                    "mathrel" => AtomClass::Rel,
                    "mathopen" => AtomClass::Open,
                    "mathclose" => AtomClass::Close,
                    "mathpunct" => AtomClass::Punct,
                    "mathinner" => AtomClass::Inner,
                    _ => AtomClass::Ord,
                };
                Some(MathNode::Class {
                    class,
                    body: Box::new(body),
                })
            }
            "mathrm" | "mathup" | "mathnormal" | "textrm" | "textnormal" => {
                Some(MathNode::Styled {
                    alphabet: MathAlphabet::Normal,
                    body: Box::new(self.parse_group_expr()),
                })
            }
            "mathbf" | "mathbold" => Some(MathNode::Styled {
                alphabet: MathAlphabet::Bold,
                body: Box::new(self.parse_group_expr()),
            }),
            "mathit" => Some(MathNode::Styled {
                alphabet: MathAlphabet::Italic,
                body: Box::new(self.parse_group_expr()),
            }),
            "mathsf" | "mathsfit" => Some(MathNode::Styled {
                alphabet: MathAlphabet::Sans,
                body: Box::new(self.parse_group_expr()),
            }),
            "mathtt" => Some(MathNode::Styled {
                alphabet: MathAlphabet::Mono,
                body: Box::new(self.parse_group_expr()),
            }),
            "mathcal" | "mathscr" => Some(MathNode::Styled {
                alphabet: MathAlphabet::Script,
                body: Box::new(self.parse_group_expr()),
            }),
            "mathfrak" => Some(MathNode::Styled {
                alphabet: MathAlphabet::Fraktur,
                body: Box::new(self.parse_group_expr()),
            }),
            "mathbb" => Some(MathNode::Styled {
                alphabet: MathAlphabet::DoubleStruck,
                body: Box::new(self.parse_group_expr()),
            }),
            "boldsymbol" | "bm" | "mathbi" => Some(MathNode::Styled {
                alphabet: MathAlphabet::BoldItalic,
                body: Box::new(self.parse_group_expr()),
            }),
            "overline" => Some(MathNode::Accent {
                kind: AccentKind::Overline,
                body: Box::new(self.parse_group_expr()),
            }),
            "underline" => Some(MathNode::Accent {
                kind: AccentKind::Underline,
                body: Box::new(self.parse_group_expr()),
            }),
            "overbrace" => Some(MathNode::Accent {
                kind: AccentKind::Overbrace,
                body: Box::new(self.parse_group_expr()),
            }),
            "underbrace" => Some(MathNode::Accent {
                kind: AccentKind::Underbrace,
                body: Box::new(self.parse_group_expr()),
            }),
            "overset" | "stackrel" => {
                let over = self.parse_group_expr();
                let body = self.parse_group_expr();
                Some(MathNode::UnderOver {
                    kind: AccentKind::Overline,
                    body: Box::new(body),
                    under: None,
                    over: Some(Box::new(over)),
                })
            }
            "underset" => {
                let under = self.parse_group_expr();
                let body = self.parse_group_expr();
                Some(MathNode::UnderOver {
                    kind: AccentKind::Underline,
                    body: Box::new(body),
                    under: Some(Box::new(under)),
                    over: None,
                })
            }
            "multicolumn" => {
                let _span = self.read_group_tokens();
                let _align = self.read_group_tokens();
                let body = self.read_group_tokens();
                let nodes = parse_expr(&body, self.display, self.diags);
                Some(MathNode::Row(nodes))
            }
            "phantom" | "hphantom" | "vphantom" => {
                let kind = match name {
                    "hphantom" => PhantomKind::Horizontal,
                    "vphantom" => PhantomKind::Vertical,
                    _ => PhantomKind::Full,
                };
                Some(MathNode::Phantom {
                    kind,
                    body: Box::new(self.parse_group_expr()),
                })
            }
            "smash" => Some(self.parse_group_expr()),
            "not" => {
                let body = self
                    .parse_atom()
                    .unwrap_or_else(|| MathNode::Row(Vec::new()));
                Some(MathNode::Not(Box::new(body)))
            }
            "boxed" | "fbox" => Some(MathNode::Boxed(Box::new(self.parse_group_expr()))),
            "substack" => {
                let group = self.read_group_tokens();
                let mut rows = Vec::new();
                for row in split_rows(&group) {
                    rows.push(vec![MathNode::Row(parse_expr(&row, false, self.diags))]);
                }
                Some(MathNode::Matrix {
                    kind: MatrixKind::Substack,
                    rows,
                    cols: vec![ColumnAlign::Center],
                    row_skips: Vec::new(),
                })
            }
            "pmod" => {
                let body = self.parse_group_expr();
                let op = MathNode::Op {
                    text: "mod".into(),
                    limits: Limits::No,
                    class: AtomClass::Op,
                };
                let n = MathNode::Delim {
                    left: Delimiter::Char('('),
                    right: Delimiter::Char(')'),
                    body: Box::new(MathNode::Row(vec![
                        op,
                        MathNode::Space(MathSpace::Medium),
                        body,
                    ])),
                };
                Some(MathNode::Row(vec![MathNode::Space(MathSpace::Quad), n]))
            }
            "bmod" => Some(MathNode::Op {
                text: "mod".into(),
                limits: Limits::No,
                class: AtomClass::Op,
            }),
            "mod" => Some(MathNode::Op {
                text: "mod".into(),
                limits: Limits::No,
                class: AtomClass::Op,
            }),
            "quad" => Some(MathNode::Space(MathSpace::Quad)),
            "qquad" => Some(MathNode::Space(MathSpace::QQuad)),
            "," | "thinspace" => Some(MathNode::Space(MathSpace::Thin)),
            ":" | ">" | "medspace" => Some(MathNode::Space(MathSpace::Medium)),
            ";" | "thickspace" => Some(MathNode::Space(MathSpace::Thick)),
            "!" | "negthinspace" => Some(MathNode::Space(MathSpace::NegativeThin)),
            "negmedspace" => Some(MathNode::Space(MathSpace::NegativeMedium)),
            "negthickspace" => Some(MathNode::Space(MathSpace::NegativeThick)),
            " " => Some(MathNode::Space(MathSpace::Custom(333))),
            "enspace" => Some(MathNode::Space(MathSpace::Custom(500))),
            "hspace" | "hspace*" | "kern" | "mkern" | "mskip" | "hskip" => {
                let group = if self.peek().is_some_and(|t| t.is_begin_group()) {
                    self.read_group_tokens()
                } else {
                    let mut v = Vec::new();
                    while let Some(t) = self.peek().cloned() {
                        if t.is_space() || t.is_char('}') || t.is_char('&') || t.is_control("\\") {
                            break;
                        }
                        self.pos += 1;
                        v.push(t);
                    }
                    v
                };
                let len = parse_length_tokens(
                    &group,
                    name.ends_with("mu") || name.contains("mkern") || name.contains("mskip"),
                );
                Some(MathNode::Rule {
                    width: len,
                    height: Length::ZERO,
                    depth: Length::ZERO,
                })
            }
            "rule" => {
                let w = self.read_group_tokens();
                let h = self.read_group_tokens();
                let w = parse_length_tokens(&w, false);
                let h = parse_length_tokens(&h, false);
                Some(MathNode::Rule {
                    width: w,
                    height: h,
                    depth: Length::ZERO,
                })
            }
            "mathstrut" | "strut" => Some(MathNode::Rule {
                width: Length::ZERO,
                height: Length::Em(0.7),
                depth: Length::Em(0.2),
            }),
            "displaystyle" | "textstyle" | "scriptstyle" | "scriptscriptstyle" => None,
            "label" | "tag" | "notag" | "nonumber" | "color" => {
                if self.peek().is_some_and(|t| t.is_begin_group()) {
                    let _ = self.read_group_tokens();
                }
                None
            }
            "begin" => self.parse_matrix(),
            "char" => {
                let group = self.read_group_tokens();
                let s = tokens_to_string(&group);
                let code = parse_integer(&s)?;
                char::from_u32(code as u32).map(char_symbol)
            }
            "{" | "lbrace" => Some(char_symbol('{')),
            "}" | "rbrace" => Some(char_symbol('}')),
            "|" | "Vert" | "lVert" | "rVert" => Some(MathNode::Symbol(MathSymbol {
                ch: '‖',
                class: AtomClass::Ord,
                alphabet: MathAlphabet::Normal,
                fallback: None,
            })),
            "\\" => Some(MathNode::Space(MathSpace::Medium)),
            "prime" => Some(char_symbol('′')),
            "cdots" | "dotsb" | "dotsc" | "dotsm" | "dotsi" | "dotso" => {
                let dot = || {
                    MathNode::Symbol(MathSymbol {
                        ch: '·',
                        class: AtomClass::Punct,
                        alphabet: MathAlphabet::Normal,
                        fallback: None,
                    })
                };
                Some(MathNode::Class {
                    class: AtomClass::Inner,
                    body: Box::new(MathNode::Row(vec![dot(), dot(), dot()])),
                })
            }
            "dots" | "ldots" => {
                let dot = || {
                    MathNode::Symbol(MathSymbol {
                        ch: '.',
                        class: AtomClass::Punct,
                        alphabet: MathAlphabet::Normal,
                        fallback: None,
                    })
                };
                Some(MathNode::Class {
                    class: AtomClass::Inner,
                    body: Box::new(MathNode::Row(vec![dot(), dot(), dot()])),
                })
            }
            "colon" => Some(MathNode::Symbol(MathSymbol {
                ch: ':',
                class: AtomClass::Punct,
                alphabet: MathAlphabet::Normal,
                fallback: None,
            })),
            "ensuremath" => Some(self.parse_group_expr()),
            _ => {
                if let Some(op) = symbols::named_operator(name) {
                    return Some(MathNode::Op {
                        text: op.0.into(),
                        limits: if op.1 { Limits::Auto } else { Limits::No },
                        class: AtomClass::Op,
                    });
                }
                if let Some(node) = symbols::math_symbol(name) {
                    return Some(node);
                }
                if let Some(acc) = symbols::accent_from_name(name) {
                    return Some(MathNode::Accent {
                        kind: acc,
                        body: Box::new(self.parse_group_expr()),
                    });
                }
                if let Some(d) = symbols::delimiter(name) {
                    return Some(MathNode::Symbol(MathSymbol {
                        ch: symbols::math_delimiter_char(&d).unwrap_or('|'),
                        class: AtomClass::Ord,
                        alphabet: MathAlphabet::Normal,
                        fallback: None,
                    }));
                }
                if let Some(t) = symbols::text_symbol(name) {
                    return Some(MathNode::Text(t.to_string()));
                }
                if symbols::declaration_style(name).is_some()
                    || symbols::font_size_factor(name).is_some()
                {
                    return None;
                }
                self.diags
                    .warning(line, 1, format!("unknown math command \\{name}"));
                if self.peek().is_some_and(|t| t.is_begin_group()) {
                    let group = self.read_group_tokens();
                    return Some(MathNode::Row(parse_expr(&group, false, self.diags)));
                }
                None
            }
        }
    }

    fn parse_group_expr(&mut self) -> MathNode {
        self.skip_spaces();
        if self.peek().is_some_and(|t| t.is_begin_group()) {
            self.pos += 1;
            let (nodes, _) = self.parse_list(Stop::Group);
            MathNode::Row(nodes)
        } else {
            self.parse_atom()
                .unwrap_or_else(|| MathNode::Row(Vec::new()))
        }
    }

    fn read_group_tokens(&mut self) -> Vec<Token> {
        self.skip_spaces();
        if !self.peek().is_some_and(|t| t.is_begin_group()) {
            return Vec::new();
        }
        let (group, next) = take_group(self.tokens, self.pos);
        self.pos = next;
        group
    }

    fn read_env_name(&mut self) -> Option<String> {
        self.skip_spaces();
        if !self.peek().is_some_and(|t| t.is_begin_group()) {
            return None;
        }
        let group = self.read_group_tokens();
        Some(tokens_to_string(&group).trim().to_string())
    }

    fn read_delimiter(&mut self) -> Delimiter {
        self.skip_spaces();
        let Some(t) = self.next() else {
            return Delimiter::Empty;
        };
        match t.kind {
            TokenKind::Char(c, _) => {
                if c == '.' {
                    Delimiter::Empty
                } else {
                    symbols::delimiter(&c.to_string()).unwrap_or(Delimiter::Char(c))
                }
            }
            TokenKind::Control(name) => {
                if &*name == "|" {
                    Delimiter::Char('‖')
                } else {
                    symbols::delimiter(&name).unwrap_or_else(|| {
                        self.diags
                            .warning(t.line, 1, format!("unknown delimiter \\{name}"));
                        Delimiter::Empty
                    })
                }
            }
            _ => {
                self.diags.warning(t.line, 1, "expected a delimiter");
                Delimiter::Empty
            }
        }
    }

    fn parse_matrix(&mut self) -> Option<MathNode> {
        let name = self.read_env_name().unwrap_or_default();
        let Some((kind, default_cols)) = symbols::matrix_env(&name) else {
            self.diags
                .warning(0, 1, format!("unknown math environment {name}"));
            return None;
        };
        let mut cols = default_cols;
        if name == "array" {
            let spec = self.read_group_tokens();
            cols = parse_array_spec(&spec);
        } else if name == "alignedat" {
            let _ = self.read_group_tokens();
        }
        let mut rows: Vec<Vec<MathNode>> = Vec::new();
        let mut row_skips: Vec<Length> = Vec::new();
        let mut row: Vec<MathNode> = Vec::new();
        loop {
            let (nodes, reason) = self.parse_list(Stop::Top);
            match reason {
                StopReason::Amp => {
                    row.push(MathNode::Row(nodes));
                }
                StopReason::Row => {
                    row.push(MathNode::Row(nodes));
                    rows.push(std::mem::take(&mut row));
                    row_skips.push(self.pending_row_skip.take().unwrap_or(Length::ZERO));
                }
                StopReason::EndEnv(end) => {
                    if end != name {
                        self.diags.warning(
                            0,
                            1,
                            format!("\\begin{{{name}}} ended by \\end{{{end}}}"),
                        );
                    }
                    if !nodes.is_empty() || !row.is_empty() {
                        row.push(MathNode::Row(nodes));
                        rows.push(row);
                        row_skips.push(Length::ZERO);
                    }
                    break;
                }
                StopReason::End => {
                    if !nodes.is_empty() || !row.is_empty() {
                        row.push(MathNode::Row(nodes));
                        rows.push(row);
                    }
                    self.diags
                        .warning(0, 1, format!("unterminated environment {name}"));
                    break;
                }
                _ => {
                    row.push(MathNode::Row(nodes));
                    rows.push(row);
                    break;
                }
            }
        }
        if cols.is_empty() {
            let n = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
            cols = (0..n)
                .map(|i| {
                    if matches!(kind, MatrixKind::Aligned) {
                        if i % 2 == 0 {
                            ColumnAlign::Right
                        } else {
                            ColumnAlign::Left
                        }
                    } else {
                        ColumnAlign::Center
                    }
                })
                .collect();
        }
        Some(MathNode::Matrix {
            kind,
            rows,
            cols,
            row_skips,
        })
    }
}

fn merge_script(existing: Option<MathNode>, new: MathNode) -> Option<MathNode> {
    Some(match existing {
        Some(old) => MathNode::Row(vec![old, new]),
        None => new,
    })
}

fn set_limits(node: &mut MathNode, limits: Limits) {
    match node {
        MathNode::BigOp { limits: l, .. } | MathNode::Op { limits: l, .. } => *l = limits,
        _ => {}
    }
}

fn char_symbol(c: char) -> MathNode {
    let (ch, class) = match c {
        '-' => ('−', AtomClass::Bin),
        '*' => ('∗', AtomClass::Bin),
        '+' => ('+', AtomClass::Bin),
        '=' => ('=', AtomClass::Rel),
        '<' => ('<', AtomClass::Rel),
        '>' => ('>', AtomClass::Rel),
        ':' => (':', AtomClass::Rel),
        ',' => (',', AtomClass::Punct),
        ';' => (';', AtomClass::Punct),
        '!' => ('!', AtomClass::Close),
        '?' => ('?', AtomClass::Close),
        '(' => ('(', AtomClass::Open),
        ')' => (')', AtomClass::Close),
        '[' => ('[', AtomClass::Open),
        ']' => (']', AtomClass::Close),
        '{' => ('{', AtomClass::Open),
        '}' => ('}', AtomClass::Close),
        '|' => ('|', AtomClass::Ord),
        '/' => ('/', AtomClass::Ord),
        '0'..='9' => (c, AtomClass::Ord),
        _ if c.is_alphabetic() => (c, AtomClass::Ord),
        _ => (c, AtomClass::Ord),
    };
    MathNode::Symbol(MathSymbol {
        ch,
        class,
        alphabet: if c.is_ascii_alphabetic() || c.is_alphabetic() {
            MathAlphabet::Italic
        } else {
            MathAlphabet::Normal
        },
        fallback: None,
    })
}

fn delimiter_from_text(s: &str) -> Option<Delimiter> {
    let s = s.trim();
    symbols::delimiter(s)
}

fn parse_integer(s: &str) -> Option<i64> {
    s.trim().parse().ok()
}

fn parse_array_spec(tokens: &[Token]) -> Vec<ColumnAlign> {
    let mut cols = Vec::new();
    for t in tokens {
        match t.as_char() {
            Some('l') => cols.push(ColumnAlign::Left),
            Some('c') => cols.push(ColumnAlign::Center),
            Some('r') => cols.push(ColumnAlign::Right),
            Some('p') | Some('m') | Some('b') => cols.push(ColumnAlign::Left),
            _ => {}
        }
    }
    if cols.is_empty() {
        cols.push(ColumnAlign::Center);
    }
    cols
}

fn parse_length_tokens(tokens: &[Token], mu: bool) -> Length {
    let s = tokens_to_string(tokens).replace(' ', "");
    let mut num = String::new();
    let mut unit = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' || c == '-' || c == '+' {
            if unit.is_empty() {
                num.push(c);
            }
        } else {
            unit.push(c);
        }
    }
    let value: f64 = num.parse().unwrap_or(0.0);
    if mu || unit == "mu" {
        return Length::Em(value / 18.0);
    }
    match unit.as_str() {
        "pt" => Length::Pt(value),
        "em" => Length::Em(value),
        "ex" => Length::Ex(value),
        "cm" => Length::Pt(value * 72.27 / 2.54),
        "mm" => Length::Pt(value * 72.27 / 25.4),
        "in" => Length::Pt(value * 72.27),
        "bp" => Length::Pt(value * 72.27 / 72.0),
        _ => Length::Pt(value),
    }
}

/// Convert tokens inside `\text{...}` to a plain Unicode string.
pub fn tokens_to_text(tokens: &[Token]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < tokens.len() {
        let t = &tokens[i];
        match &t.kind {
            TokenKind::Char(_, Cat::Space) => out.push(' '),
            TokenKind::Char(c, _) => out.push(*c),
            TokenKind::Verbatim(v) => out.push_str(v),
            TokenKind::Control(name) => {
                if let Some(sym) = symbols::text_symbol(name) {
                    out.push_str(sym);
                    i += 1;
                    continue;
                }
                if let Some(acc) = symbols::text_accent(name) {
                    if i + 1 < tokens.len() {
                        let (base, next) = if tokens[i + 1].is_begin_group() {
                            let (g, n) = take_group(tokens, i + 1);
                            (tokens_to_text(&g), n)
                        } else {
                            (tokens_to_text(&tokens[i + 1..i + 2]), i + 2)
                        };
                        for ch in base.chars() {
                            out.push(ch);
                            out.push(acc);
                        }
                        i = next;
                        continue;
                    }
                }
                match &**name {
                    "\\" => out.push(' '),
                    " " => out.push(' '),
                    "," => out.push('\u{2009}'),
                    ";" => out.push('\u{2005}'),
                    "!" => {}
                    "quad" => out.push_str("  "),
                    "qquad" => out.push_str("    "),
                    "kern" | "mkern" | "hskip" | "mskip" | "hspace" | "hspace*" => {
                        i += 1;
                        while i < tokens.len() && tokens[i].is_space() {
                            i += 1;
                        }
                        if i < tokens.len() && tokens[i].is_begin_group() {
                            let (_g, n) = take_group(tokens, i);
                            i = n;
                        } else {
                            while i < tokens.len() && !tokens[i].is_space() {
                                i += 1;
                            }
                        }
                        if i < tokens.len() && tokens[i].is_space() {
                            i += 1;
                        }
                        continue;
                    }
                    "and" => out.push_str(", "),
                    "ldots" | "dots" => out.push('…'),
                    "textbackslash" => out.push('\\'),
                    _ => {
                        // Keep the text of a construct such as \emph{word}.
                        if i + 1 < tokens.len() && tokens[i + 1].is_begin_group() {
                            let (g, n) = take_group(tokens, i + 1);
                            out.push_str(&tokens_to_text(&g));
                            i = n;
                            continue;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    out.nfc().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    fn parse(src: &str) -> MathExpr {
        let (tokens, _) = lex(src);
        let mut d = Diagnostics::new();
        let e = parse_expr(&tokens, false, &mut d);
        assert!(!d.has_errors());
        e
    }

    #[test]
    fn fractions_and_scripts() {
        let e = parse("\\frac{a^2}{b_1}");
        assert!(matches!(e[0], MathNode::Frac { .. }));
    }

    #[test]
    fn sqrt_optional() {
        let e = parse("\\sqrt[3]{x+1}");
        assert!(matches!(e[0], MathNode::Sqrt { index: Some(_), .. }));
    }

    #[test]
    fn matrices() {
        let e = parse("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}");
        match &e[0] {
            MathNode::Matrix { rows, kind, .. } => {
                assert_eq!(rows.len(), 2);
                assert_eq!(*kind, MatrixKind::Paren);
            }
            other => panic!("expected matrix, got {other:?}"),
        }
    }

    #[test]
    fn text_mode() {
        let (tokens, _) = lex("hello \\textbf{world}");
        assert_eq!(tokens_to_text(&tokens), "hello world");
    }
}
