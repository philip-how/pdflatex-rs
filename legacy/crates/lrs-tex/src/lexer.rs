use crate::diag::Diagnostics;
use crate::token::{Cat, Token};
use rustc_hash::FxHashMap as HashMap;
use std::rc::Rc;

const MAX_VERBATIM_ENV: usize = 64 * 1024 * 1024;

/// Convert LaTeX source into TeX tokens.
///
/// The lexer is deliberately close to TeX's behaviour for the parts that
/// matter to real documents: comments, control words swallowing a following
/// space, collapsed runs of whitespace, blank lines becoming `\par`, and
/// verbatim material being captured without interpretation.
///
/// It returns tokens plus diagnostics (an unterminated verbatim environment is
/// a warning, not a fatal error).
pub fn lex(source: &str) -> (Vec<Token>, Diagnostics) {
    let mut lx = Lexer {
        src: source,
        pos: 0,
        line: 1,
        out: Vec::with_capacity(source.len() / 5),
        pending_space: false,
        diags: Diagnostics::new(),
        interner: HashMap::default(),
    };
    lx.run();
    (lx.out, lx.diags)
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    line: u32,
    out: Vec<Token>,
    pending_space: bool,
    diags: Diagnostics,
    interner: HashMap<String, Rc<str>>,
}

impl<'a> Lexer<'a> {
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }
    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }
    fn run(&mut self) {
        while let Some(c) = self.peek() {
            match c {
                '%' => {
                    // A comment removes the newline as well as the text.
                    while let Some(ch) = self.peek() {
                        self.bump();
                        if ch == '\n' {
                            break;
                        }
                    }
                    // The removed newline still counts when the next line is
                    // blank: `text\n% comment\n\n next` is a paragraph break.
                    let mut blank_line = false;
                    while let Some(ch) = self.peek() {
                        match ch {
                            ' ' | '\t' | '\r' => {
                                self.bump();
                            }
                            '\n' => {
                                self.bump();
                                blank_line = true;
                                break;
                            }
                            _ => break,
                        }
                    }
                    if blank_line {
                        self.pending_space = false;
                        self.push_par();
                    } else {
                        self.pending_space = true;
                    }
                }
                '\n' | ' ' | '\t' | '\r' => {
                    let mut newlines = 0;
                    let mut had_space = false;
                    while let Some(ch) = self.peek() {
                        match ch {
                            ' ' | '\t' => {
                                had_space = true;
                                self.bump();
                            }
                            '\r' => {
                                self.bump();
                                if self.peek() == Some('\n') {
                                    self.bump();
                                    newlines += 1;
                                }
                            }
                            '\n' => {
                                self.bump();
                                newlines += 1;
                            }
                            _ => break,
                        }
                    }
                    if newlines >= 2 {
                        self.pending_space = false;
                        self.push_par();
                    } else if had_space || newlines == 1 {
                        self.pending_space = true;
                    }
                }
                '\\' => {
                    self.flush_space();
                    self.bump();
                    self.lex_control();
                }
                '{' => {
                    self.flush_space();
                    let line = self.line;
                    self.bump();
                    self.out.push(Token::begin_group(line));
                }
                '}' => {
                    self.flush_space();
                    let line = self.line;
                    self.bump();
                    self.out.push(Token::end_group(line));
                }
                '$' => {
                    self.flush_space();
                    let line = self.line;
                    self.bump();
                    self.out.push(Token::char('$', Cat::MathShift, line));
                }
                '&' => {
                    self.flush_space();
                    let line = self.line;
                    self.bump();
                    self.out.push(Token::char('&', Cat::Align, line));
                }
                '#' => {
                    self.flush_space();
                    let line = self.line;
                    self.bump();
                    self.out.push(Token::char('#', Cat::Parameter, line));
                }
                '^' => {
                    self.flush_space();
                    self.lex_caret();
                }
                '_' => {
                    self.flush_space();
                    let line = self.line;
                    self.bump();
                    self.out.push(Token::char('_', Cat::Subscript, line));
                }
                '~' => {
                    self.flush_space();
                    let line = self.line;
                    self.bump();
                    // A non-breaking space.  Keeping it as a character lets the
                    // shaper use the font's space glyph while preventing breaks.
                    self.out.push(Token::char('\u{a0}', Cat::Other, line));
                }
                '\u{feff}' => {
                    self.bump();
                }
                _ => {
                    self.flush_space();
                    let line = self.line;
                    self.bump();
                    let cat = if c.is_alphabetic() {
                        Cat::Letter
                    } else {
                        Cat::Other
                    };
                    self.out.push(Token::char(c, cat, line));
                }
            }
        }
        // Trailing whitespace does not create a paragraph.
        self.pending_space = false;
    }

    fn flush_space(&mut self) {
        if self.pending_space {
            self.pending_space = false;
            let line = self.line;
            // Don't add a space at the very beginning or after a paragraph
            // break.
            let allowed = self
                .out
                .last()
                .map(|t| !t.is_space() && !t.is_control("par"))
                .unwrap_or(false);
            if allowed {
                self.out.push(Token::space(line));
            }
        }
    }

    fn push_par(&mut self) {
        if self.out.is_empty() {
            return;
        }
        if self.out.last().is_some_and(|t| t.is_control("par")) {
            return;
        }
        let line = self.line;
        let name = self.intern("par");
        self.out.push(Token::control_rc(name, line));
    }

    fn intern(&mut self, name: &str) -> Rc<str> {
        if let Some(v) = self.interner.get(name) {
            return v.clone();
        }
        let v: Rc<str> = Rc::from(name);
        self.interner.insert(name.to_string(), v.clone());
        v
    }

    fn lex_caret(&mut self) {
        // ^^c notation: ^^M is a newline, ^^xx is a hex character.
        let line = self.line;
        self.bump(); // first ^
        if self.peek() != Some('^') {
            self.out.push(Token::char('^', Cat::Superscript, line));
            return;
        }
        self.bump(); // second ^
        match self.peek() {
            Some('\n') => {
                self.bump();
            }
            Some('\r') => {
                self.bump();
                if self.peek() == Some('\n') {
                    self.bump();
                }
            }
            Some(c) => {
                self.bump();
                if let Some(hex) = c.to_digit(16) {
                    if let Some(c2) = self.peek() {
                        if let Some(hex2) = c2.to_digit(16) {
                            self.bump();
                            if let Some(ch) = char::from_u32(hex * 16 + hex2) {
                                self.out.push(Token::char(ch, Cat::Other, line));
                            }
                            return;
                        }
                    }
                }
                self.out.push(Token::char(c, Cat::Other, line));
            }
            None => {}
        }
    }

    fn lex_control(&mut self) {
        let line = self.line;
        let Some(c) = self.peek() else {
            return;
        };
        if c.is_ascii_alphabetic() || c == '@' {
            let start = self.pos;
            while let Some(ch) = self.peek() {
                if ch.is_ascii_alphabetic() || ch == '@' {
                    self.bump();
                } else {
                    break;
                }
            }
            let name = &self.src[start..self.pos];
            // Verbatim environments are captured raw before ordinary token
            // processing would mangle their contents.
            if name == "begin" && self.try_verbatim_env() {
                return;
            }
            if name == "verb" {
                if self.try_verb() {
                    return;
                }
            }
            let interned = self.intern(name);
            self.out.push(Token::control_rc(interned, line));
            if name == "begin" {
                // Let the parser see the environment name normally.
            }
            // A control word swallows the following run of whitespace.  A blank
            // line still denotes a paragraph break.
            let mut newlines = 0;
            while let Some(ch) = self.peek() {
                match ch {
                    ' ' | '\t' => {
                        self.bump();
                    }
                    '\r' => {
                        self.bump();
                        if self.peek() == Some('\n') {
                            self.bump();
                            newlines += 1;
                        }
                    }
                    '\n' => {
                        self.bump();
                        newlines += 1;
                    }
                    _ => break,
                }
            }
            if newlines >= 2 {
                self.push_par();
            }
        } else {
            self.bump();
            let name = c.to_string();
            let interned = self.intern(&name);
            self.out.push(Token::control_rc(interned, line));
        }
    }

    /// Skip whitespace without consuming it, returning a byte offset.
    fn lookahead_past_space(&self, mut pos: usize) -> usize {
        while pos < self.src.len() {
            let c = self.src[pos..].chars().next().unwrap();
            if c == ' ' || c == '\t' || c == '\r' || c == '\n' {
                pos += c.len_utf8();
            } else {
                break;
            }
        }
        pos
    }

    fn try_verbatim_env(&mut self) -> bool {
        let save = self.pos;
        let p = self.lookahead_past_space(self.pos);
        let Some(rest) = self.src.get(p..) else {
            return false;
        };
        let (name, open_len) = if rest.starts_with("{verbatim*}") {
            ("verbatim*", "{verbatim*}".len())
        } else if rest.starts_with("{verbatim}") {
            ("verbatim", "{verbatim}".len())
        } else if rest.starts_with("{lstlisting}") {
            ("lstlisting", "{lstlisting}".len())
        } else {
            return false;
        };
        // Advance past the opening declaration.
        let mut end = p + open_len;
        // Consume an optional newline directly after the declaration.
        if let Some(ch) = self.src[end..].chars().next() {
            if ch == '\r' {
                end += 1;
                if self.src[end..].starts_with('\n') {
                    end += 1;
                }
            } else if ch == '\n' {
                end += 1;
            }
        }
        let terminator = format!("\\end{{{name}}}");
        let Some(rel) = self.src[end..].find(&terminator) else {
            self.diags.warning(
                self.line,
                1,
                format!(
                    "unterminated {name} environment; treating the rest of the file as verbatim"
                ),
            );
            let content = &self.src[end..];
            self.line += content.matches('\n').count() as u32;
            self.pos = self.src.len();
            self.out.push(Token::verbatim(Rc::from(content), self.line));
            return true;
        };
        let content = &self.src[end..end + rel];
        self.line += self.src[save..end + rel + terminator.len()]
            .matches('\n')
            .count() as u32;
        self.pos = end + rel + terminator.len();
        self.out.push(Token::verbatim(Rc::from(content), self.line));
        true
    }

    fn try_verb(&mut self) -> bool {
        let save = self.pos;
        while self.peek() == Some('*') {
            self.bump();
        }
        // \verb must have a delimiter on the same line.
        let Some(delim) = self.peek() else {
            self.pos = save;
            return false;
        };
        if delim == '\n' || delim == '\r' || delim == ' ' {
            self.pos = save;
            return false;
        }
        self.bump();
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch == delim {
                let content = &self.src[start..self.pos];
                self.bump();
                self.out.push(Token::verbatim(Rc::from(content), self.line));
                return true;
            }
            if ch == '\n' {
                self.diags.warning(
                    self.line,
                    1,
                    "unterminated \\verb; verbatim text runs to end of line",
                );
                let content = &self.src[start..self.pos];
                self.out.push(Token::verbatim(Rc::from(content), self.line));
                return true;
            }
            if ch == '\r' {
                let content = &self.src[start..self.pos];
                self.out.push(Token::verbatim(Rc::from(content), self.line));
                return true;
            }
            self.bump();
        }
        let content = &self.src[start..self.pos];
        self.out.push(Token::verbatim(Rc::from(content), self.line));
        if self.pos - start > MAX_VERBATIM_ENV {
            self.diags
                .warning(self.line, 1, "verbatim block is very large");
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::token::tokens_to_string;

    #[test]
    fn comments_and_spaces() {
        let (tokens, d) = lex("Hello % comment\nworld\n\nnext");
        assert!(!d.has_errors());
        let s = tokens_to_string(&tokens);
        assert_eq!(s, "Hello world\\parnext");
    }

    #[test]
    fn control_word_eats_space() {
        let (tokens, _) = lex("\\LaTeX is  fun");
        assert_eq!(tokens_to_string(&tokens), "\\LaTeXis fun");
    }

    #[test]
    fn verbatim_is_raw() {
        let (tokens, _) = lex("\\begin{verbatim}\n{a} % $x$\n\\end{verbatim}after");
        assert!(matches!(
            tokens[0].kind,
            crate::token::TokenKind::Verbatim(_)
        ));
        assert_eq!(tokens_to_string(&tokens), "{a} % $x$\nafter");
    }

    #[test]
    fn verb_inline() {
        let (tokens, _) = lex("Use \\verb|{x}| now");
        assert_eq!(tokens_to_string(&tokens), "Use {x} now");
    }

    #[test]
    fn math_catcodes() {
        let (tokens, _) = lex("$x^2_1&y$");
        assert!(tokens.iter().any(|t| t.is_char('^')));
        assert!(tokens.iter().any(|t| t.is_char('&')));
    }
}
