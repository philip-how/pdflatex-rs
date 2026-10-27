use std::fmt;
use std::rc::Rc;

/// TeX category codes.  We only materialise the categories that affect parsing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cat {
    BeginGroup,
    EndGroup,
    MathShift,
    Align,
    Parameter,
    Superscript,
    Subscript,
    Space,
    Letter,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TokenKind {
    Char(char, Cat),
    /// A control sequence, stored without the leading backslash.
    Control(Rc<str>),
    /// Raw text captured by `\begin{verbatim}` or `\verb`.
    Verbatim(Rc<str>),
}

/// A token together with the source line it originated from.  Equality and
/// hashing deliberately ignore the line so that `\ifx` behaves like TeX.
#[derive(Clone, Debug)]
pub struct Token {
    pub kind: TokenKind,
    pub line: u32,
}

impl PartialEq for Token {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}
impl Eq for Token {}
impl std::hash::Hash for Token {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.kind.hash(state);
    }
}

impl Token {
    pub fn char(ch: char, cat: Cat, line: u32) -> Self {
        Self {
            kind: TokenKind::Char(ch, cat),
            line,
        }
    }
    pub fn control(name: &str, line: u32) -> Self {
        Self {
            kind: TokenKind::Control(Rc::from(name)),
            line,
        }
    }
    pub fn control_rc(name: Rc<str>, line: u32) -> Self {
        Self {
            kind: TokenKind::Control(name),
            line,
        }
    }
    pub fn verbatim(text: Rc<str>, line: u32) -> Self {
        Self {
            kind: TokenKind::Verbatim(text),
            line,
        }
    }
    pub fn begin_group(line: u32) -> Self {
        Self::char('{', Cat::BeginGroup, line)
    }
    pub fn end_group(line: u32) -> Self {
        Self::char('}', Cat::EndGroup, line)
    }
    pub fn space(line: u32) -> Self {
        Self::char(' ', Cat::Space, line)
    }

    pub fn is_control(&self, name: &str) -> bool {
        matches!(&self.kind, TokenKind::Control(c) if &**c == name)
    }
    pub fn control_name(&self) -> Option<&str> {
        match &self.kind {
            TokenKind::Control(c) => Some(c),
            _ => None,
        }
    }
    pub fn is_space(&self) -> bool {
        matches!(self.kind, TokenKind::Char(' ', Cat::Space))
    }
    pub fn is_begin_group(&self) -> bool {
        matches!(self.kind, TokenKind::Char('{', Cat::BeginGroup))
    }
    pub fn is_end_group(&self) -> bool {
        matches!(self.kind, TokenKind::Char('}', Cat::EndGroup))
    }
    pub fn as_char(&self) -> Option<char> {
        match self.kind {
            TokenKind::Char(c, _) => Some(c),
            _ => None,
        }
    }
    pub fn cat(&self) -> Option<Cat> {
        match self.kind {
            TokenKind::Char(_, c) => Some(c),
            _ => None,
        }
    }
    pub fn is_char(&self, ch: char) -> bool {
        matches!(self.kind, TokenKind::Char(c, _) if c == ch)
    }

    /// Human-readable spelling, used in diagnostics and for `\string`.
    pub fn display(&self) -> String {
        match &self.kind {
            TokenKind::Char(_, Cat::Space) => " ".into(),
            TokenKind::Char(c, _) => c.to_string(),
            TokenKind::Control(c) => format!("\\{c}"),
            TokenKind::Verbatim(v) => v.to_string(),
        }
    }
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display())
    }
}

/// Render a token slice for debug output and diagnostics.
pub fn tokens_to_string(tokens: &[Token]) -> String {
    let mut out = String::new();
    for t in tokens {
        match &t.kind {
            TokenKind::Char(_, Cat::Space) => out.push(' '),
            TokenKind::Char(c, _) => out.push(*c),
            TokenKind::Control(c) => {
                out.push('\\');
                out.push_str(c);
            }
            TokenKind::Verbatim(v) => out.push_str(v),
        }
    }
    out
}
