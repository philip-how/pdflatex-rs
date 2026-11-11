use crate::ast::Length;
use crate::diag::Diagnostics;
use crate::symbols;
use crate::token::{Cat, Token, TokenKind, tokens_to_string};
use rustc_hash::FxHashMap as HashMap;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct MacroDef {
    pub params: u8,
    pub default: Option<Vec<Token>>,
    pub body: Vec<Token>,
    pub scope: usize,
    pub global: bool,
}

#[derive(Clone, Debug)]
pub struct EnvDef {
    pub begin: MacroDef,
    pub end: MacroDef,
}

#[derive(Clone, Debug)]
pub struct TheoremDef {
    pub title: Vec<Token>,
    pub counter: String,
    pub within: Option<String>,
    pub numbered: bool,
    pub style: crate::ast::TheoremStyle,
}

#[derive(Clone, Debug, Default)]
pub struct Counters {
    pub values: HashMap<String, i64>,
    /// counter -> counters reset when it is stepped
    pub resets: HashMap<String, Vec<String>>,
}

impl Counters {
    pub fn new() -> Self {
        let mut c = Counters::default();
        for name in [
            "part",
            "section",
            "subsection",
            "subsubsection",
            "paragraph",
            "subparagraph",
            "figure",
            "table",
            "equation",
            "footnote",
            "enumi",
            "enumii",
            "enumiii",
            "enumiv",
            "theorem",
            "lemma",
            "definition",
            "corollary",
            "proposition",
            "page",
        ] {
            c.values.insert(name.to_string(), 0);
        }
        c.resets.insert("part".into(), vec!["section".into()]);
        c.resets.insert(
            "section".into(),
            vec!["subsection".into(), "subsubsection".into()],
        );
        c.resets
            .insert("subsection".into(), vec!["subsubsection".into()]);
        c
    }
}

struct Frame {
    tokens: Vec<Token>,
    pos: usize,
}

pub struct Expander {
    base: Vec<Token>,
    base_pos: usize,
    frames: Vec<Frame>,
    pushback: Vec<Token>,
    pub macros: HashMap<Rc<str>, MacroDef>,
    pub environments: HashMap<Rc<str>, EnvDef>,
    pub theorems: HashMap<String, TheoremDef>,
    pub theorem_style: crate::ast::TheoremStyle,
    pub counters: Counters,
    pub lengths: HashMap<String, Length>,
    pub flags: HashMap<String, bool>,
    flag_setters: HashMap<String, (String, bool)>,
    user_env_stack: Vec<(String, Vec<Vec<Token>>, Vec<Token>)>,
    scope: usize,
    scope_macros: Vec<Vec<Rc<str>>>,
    scope_envs: Vec<Vec<Rc<str>>>,
    global_next: bool,
    diagnostics: Diagnostics,
    pub class_name: String,
    pub class_options: Vec<String>,
    pub packages: Vec<String>,
    pub base_font_size: f64,
    pub text_width: f64,
    pub text_height: f64,
    pub par_indent: f64,
    pub margin_left: f64,
    pub margin_top: f64,
}

impl Expander {
    pub fn new(tokens: Vec<Token>) -> Self {
        let mut ex = Self {
            base: tokens,
            base_pos: 0,
            frames: Vec::new(),
            pushback: Vec::new(),
            macros: HashMap::default(),
            environments: HashMap::default(),
            theorems: HashMap::default(),
            theorem_style: crate::ast::TheoremStyle::default(),
            counters: Counters::new(),
            lengths: HashMap::default(),
            flags: HashMap::default(),
            flag_setters: HashMap::default(),
            user_env_stack: Vec::new(),
            scope: 0,
            scope_macros: vec![Vec::new()],
            scope_envs: vec![Vec::new()],
            global_next: false,
            diagnostics: Diagnostics::new(),
            class_name: "article".into(),
            class_options: Vec::new(),
            packages: Vec::new(),
            base_font_size: 10.0,
            text_width: 345.0,
            text_height: 550.0,
            par_indent: 15.0,
            margin_left: 134.0,
            margin_top: 88.0,
        };
        ex.lengths.insert("parindent".into(), Length::Pt(15.0));
        ex.lengths.insert("parskip".into(), Length::Pt(0.0));
        ex.lengths.insert("baselineskip".into(), Length::Pt(12.0));
        ex.lengths
            .insert("textwidth".into(), Length::Named("textwidth".into()));
        ex.lengths
            .insert("textheight".into(), Length::Named("textheight".into()));
        ex.lengths
            .insert("columnwidth".into(), Length::Named("columnwidth".into()));
        ex.lengths
            .insert("linewidth".into(), Length::Named("linewidth".into()));
        ex.lengths.insert("oddsidemargin".into(), Length::Pt(62.0));
        ex.lengths.insert("topmargin".into(), Length::Pt(16.0));
        ex.install_counter_macros();
        ex
    }

    pub fn diagnostics(&self) -> &Diagnostics {
        &self.diagnostics
    }
    pub fn take_diagnostics(&mut self) -> Diagnostics {
        std::mem::take(&mut self.diagnostics)
    }
    pub fn diagnostics_mut(&mut self) -> &mut Diagnostics {
        &mut self.diagnostics
    }

    pub fn begin_scope(&mut self) {
        self.scope += 1;
        self.scope_macros.push(Vec::new());
        self.scope_envs.push(Vec::new());
    }

    pub fn end_scope(&mut self) {
        if self.scope == 0 {
            return;
        }
        if let Some(names) = self.scope_macros.pop() {
            for name in names {
                if self.macros.get(&name).is_some_and(|m| !m.global) {
                    self.macros.remove(&name);
                }
            }
        }
        if let Some(names) = self.scope_envs.pop() {
            for name in names {
                self.environments.remove(&name);
            }
        }
        self.scope -= 1;
    }

    pub fn unread(&mut self, token: Token) {
        self.pushback.push(token);
    }

    fn next_raw(&mut self) -> Option<Token> {
        if let Some(t) = self.pushback.pop() {
            return Some(t);
        }
        loop {
            if let Some(frame) = self.frames.last_mut() {
                if frame.pos < frame.tokens.len() {
                    let t = frame.tokens[frame.pos].clone();
                    frame.pos += 1;
                    return Some(t);
                }
                self.frames.pop();
                continue;
            }
            if self.base_pos < self.base.len() {
                let t = self.base[self.base_pos].clone();
                self.base_pos += 1;
                return Some(t);
            }
            return None;
        }
    }

    fn next_raw_non_space(&mut self) -> Option<Token> {
        loop {
            let t = self.next_raw()?;
            if !t.is_space() {
                return Some(t);
            }
        }
    }

    /// Return the next fully expanded token.
    pub fn next(&mut self) -> Option<Token> {
        loop {
            let tok = self.next_raw()?;
            match &tok.kind {
                TokenKind::Char(_, _) | TokenKind::Verbatim(_) => return Some(tok),
                TokenKind::Control(name) => {
                    let name = name.clone();
                    // User macros take precedence over primitives, as in TeX.
                    if self.macros.contains_key(&name) {
                        // Style declarations are switches, not ordinary
                        // macros: keep the token so the paragraph/math
                        // parser can apply it (\rm inside a math group,
                        // for example).
                        if crate::symbols::declaration_style(&name).is_some() {
                            return Some(tok);
                        }
                        self.expand_macro(&name);
                        continue;
                    }
                    if self.flag_setters.contains_key(&*name) {
                        let (flag, value) = self.flag_setters[&*name].clone();
                        self.flags.insert(flag, value);
                        continue;
                    }
                    if &*name == "noexpand" {
                        return self.next_raw();
                    }
                    if let Some(()) = self.primitive(&name, tok.line) {
                        continue;
                    }
                    return Some(tok);
                }
            }
        }
    }

    fn primitive(&mut self, name: &str, line: u32) -> Option<()> {
        match name {
            "global" => {
                self.global_next = true;
                return Some(());
            }
            "long" | "outer" | "protected" => return Some(()),
            "def" | "gdef" | "edef" | "xdef" => {
                self.define(false, line);
                return Some(());
            }
            "let" => {
                self.let_command(line);
                return Some(());
            }
            "newcommand" | "renewcommand" | "providecommand" | "DeclareRobustCommand" => {
                self.new_command(name, line);
                return Some(());
            }
            "newenvironment" | "renewenvironment" => {
                self.new_environment(name, line);
                return Some(());
            }
            "newtheorem" => {
                self.new_theorem(line);
                return Some(());
            }
            "DeclareMathOperator" => {
                self.declare_math_operator(line);
                return Some(());
            }
            "newif" => {
                self.new_if(line);
                return Some(());
            }
            "newtoggle" => {
                if let Some(name) = self.read_name_group(line) {
                    self.flags.insert(name, false);
                }
                return Some(());
            }
            "toggletrue" | "togglefalse" => {
                if let Some(name) = self.read_name_group(line) {
                    let value = name == "toggletrue";
                    self.flags.insert(name, value);
                }
                return Some(());
            }
            "iftoggle" => {
                let name = self.read_name_group(line);
                let yes = self.read_required_raw_group(line);
                let no = self.read_required_raw_group(line);
                let value = name
                    .as_ref()
                    .and_then(|n| self.flags.get(n).copied())
                    .unwrap_or(false);
                let chosen = if value { yes } else { no }.unwrap_or_default();
                self.frames.push(Frame {
                    tokens: chosen,
                    pos: 0,
                });
                return Some(());
            }
            "begingroup" => {
                self.begin_scope();
                return Some(());
            }
            "endgroup" => {
                self.end_scope();
                return Some(());
            }
            "newcounter" | "newcount" => {
                self.new_counter(line);
                return Some(());
            }
            "setcounter" => {
                self.set_counter_command(line, false);
                return Some(());
            }
            "addtocounter" => {
                self.set_counter_command(line, true);
                return Some(());
            }
            "stepcounter" | "refstepcounter" => {
                if let Some(t) = self.next_raw_non_space() {
                    if let Some(name) = self.group_string_from_token(t, line) {
                        self.step_counter(&name);
                    }
                }
                return Some(());
            }
            "newlength" => {
                if let Some(name) = self.read_name_group(line) {
                    self.lengths.insert(name, Length::Pt(0.0));
                }
                return Some(());
            }
            "setlength" | "addtolength" => {
                self.set_length_command(line, name == "addtolength");
                return Some(());
            }
            "arabic" | "roman" | "Roman" | "alph" | "Alph" | "fnsymbol" => {
                self.format_counter_command(name, line);
                return Some(());
            }
            "@arabic" | "@roman" | "@Roman" | "@alph" | "@Alph" | "@fnsymbol" => {
                // LaTeX 2.09 classes use \@arabic\c@table in \thetable.
                if let Some(t) = self.next_raw_non_space() {
                    if let Some(cname) = t.control_name() {
                        if let Some(counter) = cname.strip_prefix("c@") {
                            let v = *self.counters.values.get(counter).unwrap_or(&0);
                            let text = format_counter(
                                &name[1..],
                                v,
                                &self.counters.values,
                                counter,
                            );
                            self.push_text(&text, line);
                        }
                    }
                }
                return Some(());
            }
            "value" => {
                if let Some(name) = self.read_name_group(line) {
                    let v = *self.counters.values.get(&name).unwrap_or(&0);
                    self.push_text(&v.to_string(), line);
                }
                return Some(());
            }
            "the" => {
                let t = self.next_raw_non_space();
                if let Some(t) = t {
                    if let Some(cname) = t.control_name() {
                        let key: Rc<str> = Rc::from(format!("the{cname}"));
                        if let Some(body) = self.macros.get(&key).map(|m| m.body.clone()) {
                            let expanded = self.expand_all(body);
                            self.push_tokens(expanded);
                        } else {
                            return Some(());
                        }
                    } else {
                        self.unread(t);
                    }
                }
                return Some(());
            }
            "documentclass" => {
                if let Some(opts) = self.read_optional_bracket_raw() {
                    self.class_options = split_options(&tokens_to_string(&opts));
                }
                if let Some(class) = self.read_name_group(line) {
                    self.class_name = class;
                }
                return Some(());
            }
            "usepackage" | "RequirePackage" => {
                let _ = self.read_optional_bracket_raw();
                if let Some(pkg) = self.read_name_group(line) {
                    for p in pkg.split(',') {
                        let p = p.trim();
                        if !p.is_empty() {
                            self.packages.push(p.to_string());
                        }
                    }
                }
                return Some(());
            }
            "PassOptionsToPackage" | "PassOptionsToClass" => {
                let _ = self.read_optional_bracket_raw();
                let _ = self.read_name_group(line);
                // The package/file name is a second argument.
                let _ = self.ex_read_name_group_optional(line);
                return Some(());
            }
            "makeatletter" | "makeatother" | "ExplSyntaxOn" | "ExplSyntaxOff" | "protect"
            | "ignorespaces" | "unskip" | "relax" | "nobreak" | "allowbreak" | "raggedbottom"
            | "flushbottom" => {
                return Some(());
            }
            "today" => {
                let text = today_string();
                self.push_text(&text, line);
                return Some(());
            }
            "string" => {
                if let Some(t) = self.next_raw() {
                    match &t.kind {
                        TokenKind::Control(c) => self.push_text(c, line),
                        TokenKind::Char(c, _) => self.push_text(&c.to_string(), line),
                        TokenKind::Verbatim(v) => self.push_text(v, line),
                    }
                }
                return Some(());
            }
            "csname" => {
                let mut s = String::new();
                loop {
                    let Some(t) = self.next_raw() else { break };
                    if t.is_control("endcsname") {
                        break;
                    }
                    if let TokenKind::Char(c, _) = t.kind {
                        s.push(c);
                    } else if let TokenKind::Control(c) = &t.kind {
                        s.push_str(c);
                    }
                }
                self.unread(Token::control(&s, line));
                return Some(());
            }
            "expandafter" => {
                let Some(first) = self.next_raw() else {
                    return Some(());
                };
                let Some(second) = self.next_raw_non_space() else {
                    self.unread(first);
                    return Some(());
                };
                if let Some(c) = second.control_name() {
                    if self.macros.contains_key(c) {
                        let before = self.frames.len();
                        self.expand_macro(c);
                        // The expanded material must be consumed first, then
                        // `first`; frames are LIFO, so insert underneath.
                        if self.frames.len() > before {
                            self.frames.insert(
                                before,
                                Frame {
                                    tokens: vec![first],
                                    pos: 0,
                                },
                            );
                        } else {
                            self.frames.push(Frame {
                                tokens: vec![first],
                                pos: 0,
                            });
                        }
                        return Some(());
                    }
                }
                self.frames.push(Frame {
                    tokens: vec![second, first],
                    pos: 0,
                });
                return Some(());
            }
            "unless" => {
                let Some(t) = self.next_raw_non_space() else {
                    return Some(());
                };
                if let Some(c) = t.control_name() {
                    if self.is_conditional(c) {
                        self.eval_conditional(c, line, true);
                        return Some(());
                    }
                }
                self.unread(t);
                return Some(());
            }
            "else" | "fi" | "or" => {
                // Stray control sequence.  Let the parser diagnose it.
                return None;
            }
            "input" | "include" => {
                let _ = self.read_name_group(line);
                self.diagnostics.warning(
                    line,
                    1,
                    "\\input generated by a macro is not supported; include the file textually",
                );
                return Some(());
            }
            "begin" => {
                if self.expand_user_environment_begin(line) {
                    return Some(());
                }
                return None;
            }
            "end" => {
                if self.expand_user_environment_end(line) {
                    return Some(());
                }
                return None;
            }
            _ => {
                if self.is_conditional(name) {
                    self.eval_conditional(name, line, false);
                    return Some(());
                }
                None
            }
        }
    }

    fn eval_conditional(&mut self, name: &str, line: u32, invert: bool) {
        let mut value = match name {
            "iftrue" => true,
            "iffalse" => false,
            // The expander has no math-mode state; choose the text branch.
            // This is the branch used by unit macros such as \GeV in prose.
            "ifmmode" => false,
            "ifdefined" => {
                let t = self.next_raw_non_space();
                match t {
                    Some(t) => match &t.kind {
                        TokenKind::Control(c) => self.is_defined(c),
                        TokenKind::Char(c, _) => self.macros.contains_key(&Rc::from(c.to_string())),
                        _ => false,
                    },
                    None => false,
                }
            }
            "ifx" => {
                let a = self.next_raw_non_space();
                let b = self.next_raw_non_space();
                match (a, b) {
                    (Some(a), Some(b)) => compare_tokens(self, &a, &b),
                    _ => false,
                }
            }
            "ifnum" => match self.read_int_until_rel() {
                Some((a, Some(rel))) => {
                    let b = self.read_int_value();
                    match rel {
                        '<' => a < b,
                        '>' => a > b,
                        _ => a == b,
                    }
                }
                _ => {
                    self.diagnostics.warning(line, 1, "malformed \\ifnum");
                    false
                }
            },
            "ifdim" => match self.read_dim_until_rel() {
                Some((a, Some(rel))) => {
                    let b = self.read_dim_value();
                    match rel {
                        '<' => a < b,
                        '>' => a > b,
                        _ => (a - b).abs() < 0.0005,
                    }
                }
                _ => {
                    self.diagnostics.warning(line, 1, "malformed \\ifdim");
                    false
                }
            },
            "ifodd" => self.read_int_value() % 2 != 0,
            "if" => {
                let a = self.next_raw_non_space();
                let b = self.next_raw_non_space();
                match (a, b) {
                    (Some(a), Some(b)) => a == b,
                    _ => false,
                }
            }
            "ifcsname" => {
                let mut s = String::new();
                loop {
                    let Some(t) = self.next_raw() else { break };
                    if t.is_control("endcsname") {
                        break;
                    }
                    match t.kind {
                        TokenKind::Char(c, _) => s.push(c),
                        TokenKind::Control(c) => s.push_str(&c),
                        _ => {}
                    }
                }
                self.is_defined(&s)
            }
            "ifcase" => {
                let value = self.read_int_value();
                let branches = self.read_case_branches();
                let chosen = if value <= 0 {
                    Vec::new()
                } else {
                    branches
                        .get(value as usize - 1)
                        .cloned()
                        .unwrap_or_default()
                };
                if !chosen.is_empty() {
                    self.frames.push(Frame {
                        tokens: chosen,
                        pos: 0,
                    });
                }
                return;
            }
            other if other.starts_with("if") => {
                self.flags.get(&other[2..]).copied().unwrap_or_else(|| {
                    self.diagnostics
                        .warning(line, 1, format!("unknown conditional \\{other}"));
                    false
                })
            }
            _ => false,
        };
        if invert {
            value = !value;
        }
        let (yes, no) = self.read_branches();
        let chosen = if value { yes } else { no.unwrap_or_default() };
        if !chosen.is_empty() {
            self.frames.push(Frame {
                tokens: chosen,
                pos: 0,
            });
        }
    }

    fn read_branches(&mut self) -> (Vec<Token>, Option<Vec<Token>>) {
        let mut depth = 0usize;
        let mut yes = Vec::new();
        let mut no: Option<Vec<Token>> = None;
        loop {
            let Some(t) = self.next_raw() else { break };
            if let Some(n) = t.control_name() {
                if self.is_conditional(n) {
                    depth += 1;
                } else if n == "fi" {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                } else if n == "else" && depth == 0 {
                    if no.is_some() {
                        self.diagnostics.warning(t.line, 1, "extra \\else");
                    }
                    no = Some(Vec::new());
                    continue;
                }
            }
            if let Some(no) = &mut no {
                no.push(t);
            } else {
                yes.push(t);
            }
        }
        (yes, no)
    }

    fn read_case_branches(&mut self) -> Vec<Vec<Token>> {
        let mut depth = 0usize;
        let mut branches = vec![Vec::new()];
        let mut saw_else = false;
        loop {
            let Some(t) = self.next_raw() else { break };
            if let Some(n) = t.control_name() {
                if self.is_conditional(n) {
                    depth += 1;
                } else if n == "fi" {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                } else if depth == 0 && n == "or" {
                    branches.push(Vec::new());
                    continue;
                } else if depth == 0 && n == "else" {
                    saw_else = true;
                }
            }
            if saw_else {
                // The else branch is the last possible case.
                if branches.len() == 1 {
                    branches.push(Vec::new());
                }
                branches.last_mut().unwrap().push(t);
            } else {
                branches.last_mut().unwrap().push(t);
            }
        }
        branches
    }

    fn read_int_until_rel(&mut self) -> Option<(i64, Option<char>)> {
        let mut value = 0i64;
        let mut sign = 1i64;
        let mut started = false;
        loop {
            let t = self.next()?;
            if t.is_space() {
                if started {
                    // Keep looking for the relation.
                    continue;
                }
                continue;
            }
            match t.kind {
                TokenKind::Char(c, _) if c == '+' && !started => {
                    sign = 1;
                    started = true;
                }
                TokenKind::Char(c, _) if c == '-' && !started => {
                    sign = -1;
                    started = true;
                }
                TokenKind::Char(c, _) if c.is_ascii_digit() => {
                    value = value
                        .saturating_mul(10)
                        .saturating_add((c as u8 - b'0') as i64);
                    started = true;
                }
                TokenKind::Char(c, _) if c == '<' || c == '>' || c == '=' => {
                    return Some((sign * value, Some(c)));
                }
                TokenKind::Control(c) if &*c == "value" => {
                    if let Some(name) = self.read_name_group(0) {
                        value = *self.counters.values.get(&name).unwrap_or(&0);
                        started = true;
                    }
                }
                _ => {
                    self.unread(t);
                    return Some((sign * value, None));
                }
            }
        }
    }

    fn read_int_value(&mut self) -> i64 {
        let mut value = 0i64;
        let mut sign = 1i64;
        let mut started = false;
        loop {
            let Some(t) = self.next() else { break };
            if t.is_space() {
                if started {
                    break;
                }
                continue;
            }
            match t.kind {
                TokenKind::Char(c, _) if c == '+' && !started => sign = 1,
                TokenKind::Char(c, _) if c == '-' && !started => sign = -1,
                TokenKind::Char(c, _) if c.is_ascii_digit() => {
                    value = value
                        .saturating_mul(10)
                        .saturating_add((c as u8 - b'0') as i64);
                    started = true;
                }
                TokenKind::Control(c) if &*c == "value" => {
                    if let Some(name) = self.read_name_group(0) {
                        value = *self.counters.values.get(&name).unwrap_or(&0);
                        started = true;
                    }
                }
                _ => {
                    self.unread(t);
                    break;
                }
            }
        }
        sign * value
    }

    fn read_dim_until_rel(&mut self) -> Option<(f64, Option<char>)> {
        let mut value = 0.0;
        loop {
            let t = self.next()?;
            if t.is_space() {
                continue;
            }
            if let TokenKind::Char(c, _) = t.kind {
                if c == '<' || c == '>' || c == '=' {
                    return Some((value, Some(c)));
                }
                if c.is_ascii_digit() || c == '.' || c == '+' || c == '-' {
                    self.unread(t);
                    value = self.read_dim_value();
                    continue;
                }
            }
            self.unread(t);
            return Some((value, None));
        }
    }

    fn read_dim_value(&mut self) -> f64 {
        let start = self.frames.len();
        let _ = start;
        match self.read_length(0) {
            Some(Length::Pt(v)) => v,
            Some(Length::Em(v)) => v * self.base_font_size,
            Some(Length::Ex(v)) => v * self.base_font_size * 0.43,
            Some(Length::Named(n)) => match &*n {
                "textwidth" => self.text_width,
                "textheight" => self.text_height,
                "parindent" => self.par_indent,
                _ => 0.0,
            },
            Some(Length::Factor(v, n)) => {
                v * match &*n {
                    "textwidth" => self.text_width,
                    "textheight" => self.text_height,
                    "parindent" => self.par_indent,
                    _ => 0.0,
                }
            }
            None => 0.0,
        }
    }

    fn is_defined(&self, name: &str) -> bool {
        self.macros.contains_key(name)
            || self.environments.contains_key(name)
            || self.flags.contains_key(name)
            || self.flag_setters.contains_key(name)
            || self.counters.values.contains_key(name)
            || self.lengths.contains_key(name)
            || self.theorems.contains_key(name)
            || is_known_primitive(name)
    }

    fn is_conditional(&self, name: &str) -> bool {
        if name == "if"
            || name == "ifx"
            || name == "ifnum"
            || name == "ifdim"
            || name == "ifodd"
            || name == "ifdefined"
            || name == "ifcsname"
            || name == "ifcase"
            || name == "iftrue"
            || name == "iffalse"
            || name == "ifmmode"
        {
            return true;
        }
        name.starts_with("if") && self.flags.contains_key(&name[2..])
    }

    fn expand_macro(&mut self, name: &str) {
        let Some(def) = self.macros.get(name).cloned() else {
            return;
        };
        let args = self.read_macro_args(&def);
        let mut out = Vec::with_capacity(def.body.len() + 8);
        let mut i = 0;
        while i < def.body.len() {
            let tok = &def.body[i];
            if let TokenKind::Char('#', Cat::Parameter) = tok.kind {
                if i + 1 < def.body.len() {
                    if let TokenKind::Char('#', Cat::Parameter) = def.body[i + 1].kind {
                        out.push(Token::char('#', Cat::Other, tok.line));
                        i += 2;
                        continue;
                    }
                    if let TokenKind::Char(d, _) = def.body[i + 1].kind {
                        if let Some(n) = d.to_digit(10) {
                            if n > 0 {
                                if let Some(arg) = args.get(n as usize - 1) {
                                    out.extend(arg.iter().cloned());
                                }
                                i += 2;
                                continue;
                            }
                        }
                    }
                }
            }
            out.push(tok.clone());
            i += 1;
        }
        self.frames.push(Frame {
            tokens: out,
            pos: 0,
        });
    }

    fn read_macro_args(&mut self, def: &MacroDef) -> Vec<Vec<Token>> {
        let mut args = Vec::with_capacity(def.params as usize);
        for idx in 0..def.params {
            if idx == 0 && def.default.is_some() {
                if let Some(t) = self.peek_raw_non_space_optional() {
                    if t.is_char('[') {
                        self.next_raw(); // consume [
                        args.push(self.read_raw_delimited(']'));
                        continue;
                    }
                }
                args.push(def.default.clone().unwrap_or_default());
                continue;
            }
            // Mandatory argument: a balanced group or a single token.
            match self.next_raw_non_space() {
                Some(t) if t.is_begin_group() => args.push(self.read_raw_until_end_group()),
                Some(t) => args.push(vec![t]),
                None => {
                    self.diagnostics.warning(
                        0,
                        1,
                        format!("missing argument {} for macro", idx + 1),
                    );
                    args.push(Vec::new());
                }
            }
        }
        args
    }

    /// Peek one raw token without removing it.  Only works for the pushback /
    /// top frame path; used for optional arguments.
    fn peek_raw_non_space_optional(&mut self) -> Option<Token> {
        loop {
            let t = self.next_raw()?;
            if t.is_space() {
                continue;
            }
            self.unread(t.clone());
            return Some(t);
        }
    }

    fn read_raw_delimited(&mut self, close: char) -> Vec<Token> {
        let mut depth = 0usize;
        let mut out = Vec::new();
        while let Some(t) = self.next_raw() {
            if t.is_begin_group() {
                depth += 1;
            } else if t.is_end_group() {
                depth = depth.saturating_sub(1);
            }
            if t.is_char(close) && depth == 0 {
                break;
            }
            out.push(t);
        }
        out
    }

    fn read_raw_until_end_group(&mut self) -> Vec<Token> {
        let mut depth = 1usize;
        let mut out = Vec::new();
        while let Some(t) = self.next_raw() {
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
        out
    }

    // ------------------------------------------------------------------
    // Definitions
    // ------------------------------------------------------------------

    fn define(&mut self, is_edef: bool, line: u32) {
        let _ = is_edef;
        let Some(target) = self.next_raw_non_space() else {
            return;
        };
        let name = match &target.kind {
            TokenKind::Control(c) => c.clone(),
            TokenKind::Char(c, _) => Rc::from(c.to_string()),
            _ => {
                self.diagnostics
                    .warning(line, 1, "\\def needs a control sequence");
                return;
            }
        };
        let mut params: u8 = 0;
        let mut param_text = Vec::new();
        loop {
            let Some(t) = self.next_raw() else { return };
            if t.is_begin_group() {
                break;
            }
            if let TokenKind::Char('#', Cat::Parameter) = t.kind {
                if let Some(n) = self.next_raw() {
                    if let TokenKind::Char(c, _) = n.kind {
                        if let Some(d) = c.to_digit(10) {
                            params = params.max(d as u8);
                        }
                    }
                }
                param_text.push(t);
                continue;
            }
            param_text.push(t);
        }
        let mut body = self.read_raw_until_end_group();
        let mut scope = self.scope;
        let mut global = false;
        if self.global_next {
            scope = 0;
            global = true;
            self.global_next = false;
        }
        if is_edef {
            body = self.expand_all(body);
        }
        if !param_text.is_empty() {
            self.diagnostics.warning(
                line,
                1,
                "delimited macro parameters are not supported; treating them as undelimited",
            );
        }
        let def = MacroDef {
            params,
            default: None,
            body,
            scope,
            global,
        };
        self.insert_macro(name, def);
    }

    fn insert_macro(&mut self, name: Rc<str>, def: MacroDef) {
        if !def.global && def.scope > 0 {
            // The scope stack is indexed by depth; initialise missing frames.
            while self.scope_macros.len() <= def.scope {
                self.scope_macros.push(Vec::new());
                self.scope_envs.push(Vec::new());
            }
            self.scope_macros[def.scope].push(name.clone());
        }
        self.macros.insert(name, def);
    }

    fn let_command(&mut self, line: u32) {
        let Some(target) = self.next_raw_non_space() else {
            return;
        };
        let target_name = match &target.kind {
            TokenKind::Control(c) => c.clone(),
            TokenKind::Char(c, _) => Rc::from(c.to_string()),
            _ => return,
        };
        let Some(mut source) = self.next_raw_non_space() else {
            return;
        };
        if source.is_char('=') {
            source = match self.next_raw_non_space() {
                Some(t) => t,
                None => return,
            };
        }
        let scope = self.scope;
        let def = if let TokenKind::Control(c) = &source.kind {
            if let Some(m) = self.macros.get(c).cloned() {
                m
            } else {
                MacroDef {
                    params: 0,
                    default: None,
                    body: vec![source],
                    scope,
                    global: false,
                }
            }
        } else {
            MacroDef {
                params: 0,
                default: None,
                body: vec![source],
                scope,
                global: false,
            }
        };
        if self.macros.contains_key(&target_name) {
            self.diagnostics
                .warning(line, 1, format!("\\(\\let\\) redefines \\{target_name}"));
        }
        self.insert_macro(target_name, def);
    }

    fn new_command(&mut self, kind: &str, line: u32) {
        // Optional star.
        if let Some(t) = self.peek_raw_non_space_optional() {
            if t.is_char('*') {
                self.next_raw();
            }
        }
        let Some(target) = self.next_raw_non_space() else {
            return;
        };
        let name = if target.is_begin_group() {
            let group = self.read_raw_until_end_group();
            group
                .iter()
                .find_map(|t| t.control_name().map(Rc::from))
                .unwrap_or_else(|| Rc::from(""))
        } else {
            match &target.kind {
                TokenKind::Control(c) => c.clone(),
                _ => return,
            }
        };
        if name.is_empty() {
            return;
        }
        let mut params = 0u8;
        let mut default = None;
        if let Some(t) = self.peek_raw_non_space_optional() {
            if t.is_char('[') {
                self.next_raw();
                let num = tokens_to_string(&self.read_raw_delimited(']'));
                params = num.trim().parse().unwrap_or(0);
                if let Some(t2) = self.peek_raw_non_space_optional() {
                    if t2.is_char('[') {
                        self.next_raw();
                        default = Some(self.read_raw_delimited(']'));
                    }
                }
            }
        }
        while let Some(t) = self.next_raw() {
            if t.is_begin_group() {
                let body = self.read_raw_until_end_group();
                let exists = self.macros.contains_key(&name);
                match kind {
                    "renewcommand" => {
                        if !exists {
                            self.diagnostics.warning(
                                line,
                                1,
                                format!("\\renewcommand used for undefined \\{name}"),
                            );
                        }
                    }
                    "providecommand" if exists => return,
                    "DeclareRobustCommand" => {}
                    _ => {}
                }
                // Counter formatting macros (	hesection, 	heequation, ...)
                // are global in LaTeX; keeping them scoped makes equation
                // numbering disappear when a preamble group closes.
                let counter_macro = name.starts_with("the");
                let scope = if counter_macro { 0 } else { self.scope };
                let def = MacroDef {
                    params,
                    default,
                    body,
                    scope,
                    global: counter_macro,
                };
                self.insert_macro(name, def);
                return;
            }
            if !t.is_space() {
                self.diagnostics.warning(
                    line,
                    1,
                    format!("\\{kind} for \\{name} is missing a body"),
                );
                return;
            }
        }
    }

    fn new_environment(&mut self, kind: &str, line: u32) {
        let Some(name) = self.read_name_group(line) else {
            return;
        };
        let mut params = 0u8;
        let mut default = None;
        if let Some(t) = self.peek_raw_non_space_optional() {
            if t.is_char('[') {
                self.next_raw();
                params = tokens_to_string(&self.read_raw_delimited(']'))
                    .trim()
                    .parse()
                    .unwrap_or(0);
                if let Some(t2) = self.peek_raw_non_space_optional() {
                    if t2.is_char('[') {
                        self.next_raw();
                        default = Some(self.read_raw_delimited(']'));
                    }
                }
            }
        }
        let Some(begin_body) = self.read_required_raw_group(line) else {
            return;
        };
        let Some(end_body) = self.read_required_raw_group(line) else {
            return;
        };
        if kind == "renewenvironment" && !self.environments.contains_key(name.as_str()) {
            self.diagnostics.warning(
                line,
                1,
                format!("\\renewenvironment used for undefined environment {name}"),
            );
        }
        let scope = self.scope;
        let begin = MacroDef {
            params,
            default: default.clone(),
            body: begin_body,
            scope,
            global: false,
        };
        let end = MacroDef {
            params,
            default,
            body: end_body,
            scope,
            global: false,
        };
        let name_rc: Rc<str> = Rc::from(name);
        self.environments
            .insert(name_rc.clone(), EnvDef { begin, end });
        while self.scope_envs.len() <= self.scope {
            self.scope_envs.push(Vec::new());
            self.scope_macros.push(Vec::new());
        }
        self.scope_envs[self.scope].push(name_rc);
    }

    pub fn set_theorem_style(&mut self, name: &str) {
        self.theorem_style = match name.trim() {
            "definition" => crate::ast::TheoremStyle::Definition,
            "remark" => crate::ast::TheoremStyle::Remark,
            _ => crate::ast::TheoremStyle::Plain,
        };
    }

    fn new_theorem(&mut self, line: u32) {
        let mut expected = false;
        let mut numbered = true;
        let mut shared: Option<String> = None;
        if let Some(t) = self.peek_raw_non_space_optional() {
            if t.is_char('*') {
                self.next_raw();
                numbered = false;
                expected = true;
            }
        }
        let _ = expected;
        let Some(env) = self.read_name_group(line) else {
            return;
        };
        if let Some(t) = self.peek_raw_non_space_optional() {
            if t.is_char('[') {
                self.next_raw();
                shared = Some(tokens_to_string(&self.read_raw_delimited(']')));
            }
        }
        let Some(title) = self.read_required_raw_group(line) else {
            return;
        };
        let mut within = None;
        if let Some(t) = self.peek_raw_non_space_optional() {
            if t.is_char('[') {
                self.next_raw();
                within = Some(tokens_to_string(&self.read_raw_delimited(']')));
            }
        }
        let counter = if let Some(s) = shared {
            s
        } else {
            if !self.counters.values.contains_key(&env) {
                self.counters.values.insert(env.clone(), 0);
            }
            env.clone()
        };
        if let Some(w) = &within {
            self.counters
                .resets
                .entry(w.clone())
                .or_default()
                .push(counter.clone());
        }
        // A \newtheorem inside a TeX group keeps its environment name but
        // loses the local \the<env> number macro, so LaTeX prints the head
        // without a number.  The amsthm idiom
        // `{\swapnumbers \newtheorem{...}}` relies on this.
        let numbered = numbered && self.scope == 0;
        self.theorems.insert(
            env,
            TheoremDef {
                title,
                counter,
                within,
                numbered,
                style: self.theorem_style,
            },
        );
    }

    fn declare_math_operator(&mut self, line: u32) {
        let mut limits = false;
        if let Some(t) = self.peek_raw_non_space_optional() {
            if t.is_char('*') {
                self.next_raw();
                limits = true;
            }
        }
        let Some(target) = self.next_raw_non_space() else {
            return;
        };
        let name = if target.is_begin_group() {
            self.read_raw_until_end_group()
                .iter()
                .find_map(|t| t.control_name().map(Rc::from))
                .unwrap_or_else(|| Rc::from(""))
        } else {
            match &target.kind {
                TokenKind::Control(c) => c.clone(),
                _ => return,
            }
        };
        let Some(text) = self.read_required_raw_group(line) else {
            return;
        };
        let mut body = vec![Token::control("operatorname", line)];
        if limits {
            let mut star = vec![Token::char('*', Cat::Other, line)];
            star.extend(text);
            body.push(Token::begin_group(line));
            body.extend(star);
            body.push(Token::end_group(line));
        } else {
            body.push(Token::begin_group(line));
            body.extend(text);
            body.push(Token::end_group(line));
        }
        let scope = self.scope;
        self.insert_macro(
            name,
            MacroDef {
                params: 0,
                default: None,
                body,
                scope,
                global: false,
            },
        );
    }

    fn new_if(&mut self, line: u32) {
        let Some(t) = self.next_raw_non_space() else {
            return;
        };
        let Some(name) = t.control_name() else {
            self.diagnostics
                .warning(line, 1, "\\newif expects a control sequence");
            return;
        };
        let flag = name.strip_prefix("if").unwrap_or(name).to_string();
        self.flags.insert(flag.clone(), false);
        self.flag_setters
            .insert(format!("{flag}true"), (flag.clone(), true));
        self.flag_setters
            .insert(format!("{flag}false"), (flag, false));
    }

    fn new_counter(&mut self, line: u32) {
        let Some(name) = self.read_name_group(line) else {
            return;
        };
        self.counters.values.entry(name.clone()).or_insert(0);
        if let Some(t) = self.peek_raw_non_space_optional() {
            if t.is_char('[') {
                self.next_raw();
                let within = tokens_to_string(&self.read_raw_delimited(']'));
                self.counters.resets.entry(within).or_default().push(name);
            }
        }
    }

    fn set_counter_command(&mut self, line: u32, add: bool) {
        let Some(name) = self.read_name_group(line) else {
            return;
        };
        let Some(t) = self.next() else { return };
        let value = if t.is_begin_group() {
            self.unread(t);
            let group = self.read_group().unwrap_or_default();
            parse_integer(&tokens_to_string(&group)).unwrap_or(0)
        } else if t.is_char('-') {
            -self.read_int_value()
        } else if let Some(c) = t.as_char() {
            if c.is_ascii_digit() {
                self.unread(t);
                self.read_int_value()
            } else {
                0
            }
        } else if let Some(c) = t.control_name() {
            if c == "value" {
                let Some(n) = self.read_name_group(line) else {
                    return;
                };
                *self.counters.values.get(&n).unwrap_or(&0)
            } else {
                0
            }
        } else {
            0
        };
        if add {
            *self.counters.values.entry(name).or_insert(0) += value;
        } else {
            self.counters.values.insert(name, value);
        }
    }

    fn set_length_command(&mut self, line: u32, add: bool) {
        let Some(name) = self.read_name_group(line) else {
            return;
        };
        if std::env::var("LRS_DEBUG_PICTURE").is_ok() {
            eprintln!("expander setlength name={name:?}");
        }
        let Some(value) = self.read_length(line) else {
            return;
        };
        if add {
            let old = self.lengths.get(&name).cloned().unwrap_or(Length::Pt(0.0));
            let sum = add_lengths(&old, &value, self.base_font_size);
            self.lengths.insert(name, sum);
        } else {
            self.lengths.insert(name, value);
        }
    }

    fn format_counter_command(&mut self, kind: &str, line: u32) {
        let Some(name) = self.read_name_group(line) else {
            return;
        };
        let v = *self.counters.values.get(&name).unwrap_or(&0);
        let text = format_counter(kind, v, &self.counters.values, &name);
        self.push_text(&text, line);
    }

    fn push_text(&mut self, text: &str, line: u32) {
        let tokens: Vec<Token> = text
            .chars()
            .map(|c| Token::char(c, Cat::Other, line))
            .collect();
        self.push_tokens(tokens);
    }

    /// Replay raw tokens ahead of the current input stream.
    pub fn replay_tokens(&mut self, tokens: Vec<Token>) {
        self.push_tokens(tokens)
    }

    fn push_tokens(&mut self, tokens: Vec<Token>) {
        if !tokens.is_empty() {
            self.frames.push(Frame { tokens, pos: 0 });
        }
    }

    fn install_counter_macros(&mut self) {
        let def = |body: &str| {
            let (tokens, _) = crate::lexer::lex(body);
            (0, tokens)
        };
        let mut add = |name: &str, body: &str| {
            let (params, tokens) = def(body);
            self.macros.insert(
                Rc::from(name),
                MacroDef {
                    params,
                    default: None,
                    body: tokens,
                    scope: 0,
                    global: true,
                },
            );
        };
        add("thepart", "\\Roman{part}");
        add("thesection", "\\arabic{section}");
        add("thesubsection", "\\thesection.\\arabic{subsection}");
        add(
            "thesubsubsection",
            "\\thesubsection.\\arabic{subsubsection}",
        );
        add("theparagraph", "\\thesubsubsection.\\arabic{paragraph}");
        add("thesubparagraph", "\\theparagraph.\\arabic{subparagraph}");
        add("thefigure", "\\arabic{figure}");
        add("thetable", "\\arabic{table}");
        add("theequation", "\\arabic{equation}");
        add("thefootnote", "\\arabic{footnote}");
        add("theenumi", "\\alph{enumi}");
        add("theenumii", "\\arabic{enumii}");
        add("theenumiii", "\\roman{enumiii}");
        add("theenumiv", "\\Alph{enumiv}");
        add("thetheorem", "\\arabic{theorem}");
    }

    pub fn define_simple_macro(&mut self, name: &str, body: &str) {
        let (tokens, _) = crate::lexer::lex(body);
        self.macros.insert(
            Rc::from(name),
            MacroDef {
                params: 0,
                default: None,
                body: tokens,
                scope: 0,
                global: true,
            },
        );
    }

    pub fn counter(&self, name: &str) -> i64 {
        *self.counters.values.get(name).unwrap_or(&0)
    }
    pub fn set_counter(&mut self, name: &str, value: i64) {
        self.counters.values.insert(name.into(), value);
    }
    /// Register that `counter` resets when `within` is stepped
    /// (`\@addtoreset{counter}{within}`).
    pub fn add_to_reset(&mut self, counter: &str, within: &str) {
        self.counters
            .resets
            .entry(within.into())
            .or_default()
            .push(counter.into());
    }

    /// Implements `\numberwithin{counter}{within}`: reset the counter when
    /// the parent steps and number it as `<parent>.<counter>`.
    pub fn number_within(&mut self, counter: &str, within: &str) {
        self.counters
            .resets
            .entry(within.into())
            .or_default()
            .push(counter.into());
        let (tokens, _) = crate::lexer::lex(&format!("\\the{within}.\\arabic{{{counter}}}"));
        self.macros.insert(
            Rc::from(format!("the{counter}")),
            MacroDef {
                params: 0,
                default: None,
                body: tokens,
                scope: 0,
                global: true,
            },
        );
    }

    pub fn step_counter(&mut self, name: &str) -> i64 {
        let value = self.counters.values.entry(name.into()).or_insert(0);
        *value += 1;
        let v = *value;
        if let Some(children) = self.counters.resets.get(name).cloned() {
            for child in children {
                self.set_counter_deep(&child, 0);
            }
        }
        v
    }
    fn set_counter_deep(&mut self, name: &str, value: i64) {
        self.counters.values.insert(name.into(), value);
        if let Some(children) = self.counters.resets.get(name).cloned() {
            for c in children {
                self.set_counter_deep(&c, 0);
            }
        }
    }

    /// Expand the counter's `\the...` macro (or fall back to arabic).
    ///
    /// This expands the macro body directly instead of pushing it through the
    /// document stream: `\arabic{...}` and friends are self-contained, and a
    /// stream-based expansion can leak a following `\label` into the number
    /// (LaTeX's theorem counter is stepped before its body is read).
    pub fn counter_text(&mut self, name: &str) -> String {
        self.expand_the(name, 0)
    }

    fn expand_the(&self, name: &str, depth: usize) -> String {
        if depth > 8 {
            return self.counter(name).to_string();
        }
        let key = format!("the{name}");
        if let Some(body) = self.macros.get(key.as_str()).map(|m| m.body.clone()) {
            self.expand_counter_body(&body, depth + 1)
        } else {
            self.counter(name).to_string()
        }
    }

    fn expand_counter_body(&self, tokens: &[Token], depth: usize) -> String {
        if depth > 8 {
            return String::new();
        }
        let mut out = String::new();
        let mut i = 0;
        while i < tokens.len() {
            let t = &tokens[i];
            if let Some(cmd) = t.control_name() {
                if matches!(cmd, "arabic" | "roman" | "Roman" | "alph" | "Alph" | "fnsymbol") {
                    if let Some((group, next)) = token_group(tokens, i + 1) {
                        let counter = tokens_to_string(&group).trim().to_string();
                        let v = *self.counters.values.get(&counter).unwrap_or(&0);
                        out.push_str(&format_counter(
                            cmd,
                            v,
                            &self.counters.values,
                            &counter,
                        ));
                        i = next;
                        continue;
                    }
                }
                if let Some(kind) = cmd.strip_prefix('@') {
                    if matches!(kind, "arabic" | "roman" | "Roman" | "alph" | "Alph" | "fnsymbol") {
                        if let Some(cname) = tokens.get(i + 1).and_then(|t| t.control_name()) {
                            if let Some(counter) = cname.strip_prefix("c@") {
                                let v = *self.counters.values.get(counter).unwrap_or(&0);
                                out.push_str(&format_counter(
                                    kind,
                                    v,
                                    &self.counters.values,
                                    counter,
                                ));
                                i += 2;
                                continue;
                            }
                        }
                    }
                }
                if cmd == "the" {
                    if let Some(next) = tokens.get(i + 1) {
                        if let Some(cname) = next.control_name() {
                            if let Some(counter) = cname.strip_prefix("c@") {
                                out.push_str(&self.expand_the(counter, depth + 1));
                                i += 2;
                                continue;
                            }
                        }
                        if let Some((group, next)) = token_group(tokens, i + 1) {
                            let counter = tokens_to_string(&group).trim().to_string();
                            out.push_str(&self.expand_the(&counter, depth + 1));
                            i = next;
                            continue;
                        }
                    }
                }
                if let Some(counter) = cmd.strip_prefix("the").filter(|s| !s.is_empty()) {
                    out.push_str(&self.expand_the(counter, depth + 1));
                    i += 1;
                    continue;
                }
                out.push_str(tokens_to_string(&tokens[i..i + 1]).trim_start_matches('\\'));
                i += 1;
                continue;
            }
            out.push_str(&tokens_to_string(&tokens[i..i + 1]));
            i += 1;
        }
        out
    }

    pub fn expand_all(&mut self, tokens: Vec<Token>) -> Vec<Token> {
        if tokens.is_empty() {
            return tokens;
        }
        let sentinel = Token::control("lrs@end@expand", 0);
        let outer_frames = self.frames.len();
        let outer_pushback = self.pushback.len();
        self.frames.push(Frame {
            tokens: vec![sentinel.clone()],
            pos: 0,
        });
        self.frames.push(Frame { tokens, pos: 0 });
        let mut out = Vec::new();
        loop {
            let Some(t) = self.next() else { break };
            if t.is_control("lrs@end@expand") {
                break;
            }
            out.push(t);
        }
        self.frames.truncate(outer_frames);
        self.pushback.truncate(outer_pushback);
        out
    }

    pub fn expand_theorem_title(&mut self, tokens: &[Token]) -> Vec<Token> {
        self.expand_all(tokens.to_vec())
    }

    // ------------------------------------------------------------------
    // Environments
    // ------------------------------------------------------------------

    fn expand_user_environment_begin(&mut self, line: u32) -> bool {
        let save_pushback = self.pushback.len();
        let save_frames: Vec<(usize, usize)> = self.frames.iter().map(|f| (0, f.pos)).collect();
        // Read the environment name as raw tokens, preserving them for the
        // built-in path.
        let Some(t) = self.next_raw_non_space() else {
            return false;
        };
        if !t.is_begin_group() {
            self.unread(t);
            return false;
        }
        let name_tokens = self.read_raw_until_end_group();
        let name = tokens_to_string(&name_tokens);
        let Some(env) = self.environments.get(name.as_str()).cloned() else {
            // Replay the tokens for the parser.
            if save_pushback == self.pushback.len() {
                // No pushback was used; restore frames positions as best we can
                // by pushing the tokens back in order.
            }
            let mut replay = Vec::new();
            replay.push(Token::begin_group(line));
            replay.extend(name_tokens);
            replay.push(Token::end_group(line));
            self.frames.push(Frame {
                tokens: replay,
                pos: 0,
            });
            let _ = save_frames;
            return false;
        };
        let begin_args = self.read_macro_args(&env.begin);
        let end_args = if env.end.params == env.begin.params {
            begin_args.clone()
        } else {
            begin_args.clone()
        };
        let begin_body = substitute(&env.begin.body, &begin_args);
        let end_body = substitute(&env.end.body, &end_args);
        self.user_env_stack.push((name, end_args, end_body));
        let mut all = Vec::with_capacity(begin_body.len() + 1);
        all.push(Token::begin_group(line));
        all.extend(begin_body);
        self.push_tokens(all);
        true
    }

    fn expand_user_environment_end(&mut self, line: u32) -> bool {
        let Some(t) = self.next_raw_non_space() else {
            return false;
        };
        if !t.is_begin_group() {
            self.unread(t);
            return false;
        }
        let name_tokens = self.read_raw_until_end_group();
        let name = tokens_to_string(&name_tokens);
        if self
            .user_env_stack
            .last()
            .is_some_and(|(n, _, _)| n == &name)
        {
            let (_, _, end_body) = self.user_env_stack.pop().unwrap();
            let mut all = end_body;
            all.push(Token::end_group(line));
            self.push_tokens(all);
            return true;
        }
        let mut replay = vec![Token::begin_group(line)];
        replay.extend(name_tokens);
        replay.push(Token::end_group(line));
        self.frames.push(Frame {
            tokens: replay,
            pos: 0,
        });
        false
    }

    pub fn finish_environment_check(&mut self) {
        if let Some((name, _, _)) = self.user_env_stack.last() {
            let name = name.clone();
            self.diagnostics
                .warning(0, 1, format!("unterminated environment {name}"));
        }
    }

    // ------------------------------------------------------------------
    // Macro helpers
    // ------------------------------------------------------------------

    pub fn read_group(&mut self) -> Option<Vec<Token>> {
        let Some(t) = self.next() else { return None };
        if !t.is_begin_group() {
            self.diagnostics
                .warning(t.line, 1, "expected a brace-delimited argument");
            return Some(vec![t]);
        }
        let mut depth = 1usize;
        let mut out = Vec::new();
        while let Some(t) = self.next() {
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

    pub fn read_optional_group(&mut self) -> Option<Vec<Token>> {
        let Some(t) = self.peek_raw_non_space_optional() else {
            return None;
        };
        if !t.is_char('[') {
            return None;
        }
        self.next_raw();
        Some(self.read_raw_delimited(']'))
    }

    pub fn read_optional_group_expanded(&mut self) -> Option<Vec<Token>> {
        let raw = self.read_optional_group()?;
        Some(self.expand_all(raw))
    }

    fn read_name_group(&mut self, line: u32) -> Option<String> {
        let t = self.next_non_space()?;
        let s = self.group_string_from_token(t, line)?;
        Some(s)
    }

    fn group_string_from_token(&mut self, t: Token, line: u32) -> Option<String> {
        if t.is_begin_group() {
            let group = self.read_raw_until_end_group();
            Some(tokens_to_string(&group).trim().to_string())
        } else if let Some(c) = t.control_name() {
            Some(c.to_string())
        } else if let TokenKind::Char(c, _) = t.kind {
            Some(c.to_string())
        } else {
            self.diagnostics.warning(line, 1, "expected a name");
            None
        }
    }

    fn ex_read_name_group_optional(&mut self, line: u32) -> Option<String> {
        let t = self.peek_raw_non_space_optional()?;
        if t.is_begin_group() {
            self.read_name_group(line)
        } else {
            None
        }
    }

    fn read_required_raw_group(&mut self, line: u32) -> Option<Vec<Token>> {
        let t = self.next_raw_non_space()?;
        if !t.is_begin_group() {
            self.diagnostics
                .warning(line, 1, "expected a brace-delimited argument");
            return Some(vec![t]);
        }
        Some(self.read_raw_until_end_group())
    }

    fn read_optional_bracket_raw(&mut self) -> Option<Vec<Token>> {
        let t = self.peek_raw_non_space_optional()?;
        if !t.is_char('[') {
            return None;
        }
        self.next_raw();
        Some(self.read_raw_delimited(']'))
    }

    pub fn next_non_space(&mut self) -> Option<Token> {
        loop {
            let t = self.next()?;
            if !t.is_space() {
                return Some(t);
            }
        }
    }

    pub fn peek_non_space(&mut self) -> Option<Token> {
        let t = self.next_non_space()?;
        self.unread(t.clone());
        Some(t)
    }

    pub fn read_length(&mut self, line: u32) -> Option<Length> {
        let mut sign = 1.0;
        let mut total = 0.0;
        let mut named: Option<Length> = None;
        let mut first = true;
        loop {
            let t = self.next()?;
            if t.is_space() {
                continue;
            }
            if t.is_begin_group() {
                let group = self.read_raw_until_end_group();
                if group.is_empty() {
                    return Some(Length::Pt(0.0));
                }
                self.frames.push(Frame {
                    tokens: group,
                    pos: 0,
                });
                return self.read_length(line);
            }
            if t.is_char('+') && !first {
                sign = 1.0;
                continue;
            }
            if t.is_char('-') && !first {
                sign = -1.0;
                continue;
            }
            let value: f64;
            let unit: String;
            if let TokenKind::Char(c, _) = t.kind {
                if c == '+' || c == '-' {
                    sign = if c == '-' { -1.0 } else { 1.0 };
                    let Some(next) = self.next() else { break };
                    let (v, u) = self.read_number_unit(next, line)?;
                    value = v;
                    unit = u;
                } else if c.is_ascii_digit() || c == '.' {
                    let (v, u) = self.read_number_unit_after_first(c)?;
                    value = v;
                    unit = u;
                } else {
                    self.unread(t);
                    break;
                }
            } else if let Some(c) = t.control_name() {
                if let Some(len) = self.lengths.get(c).cloned() {
                    named = Some(len);
                    break;
                }
                if c == "textwidth"
                    || c == "textheight"
                    || c == "linewidth"
                    || c == "columnwidth"
                    || c == "parindent"
                    || c == "baselineskip"
                {
                    named = Some(Length::Named(Rc::from(c)));
                    break;
                }
                self.diagnostics
                    .warning(line, 1, format!("unknown dimension \\{c}"));
                break;
            } else {
                self.unread(t);
                break;
            }
            let scale = match unit.as_str() {
                "pt" => 1.0,
                "bp" => 72.27 / 72.0,
                "in" => 72.27,
                "cm" => 72.27 / 2.54,
                "mm" => 72.27 / 25.4,
                "pc" => 12.0,
                "sp" => 1.0 / 65536.0,
                "em" => self.base_font_size,
                "ex" => self.base_font_size * 0.43,
                "" => 1.0,
                _ => {
                    self.diagnostics
                        .warning(line, 1, format!("unknown unit {unit}"));
                    1.0
                }
            };
            total += sign * value * scale;
            sign = 1.0;
            first = false;
            // Continue only if a plus/minus follows.
            match self.peek_raw_non_space_optional() {
                Some(t) if t.is_char('+') || t.is_char('-') => continue,
                _ => break,
            }
        }
        if let Some(named) = named {
            Some(named)
        } else {
            Some(Length::Pt(total))
        }
    }

    fn read_number_unit(&mut self, first: Token, line: u32) -> Option<(f64, String)> {
        if let TokenKind::Char(c, _) = first.kind {
            if c.is_ascii_digit() || c == '.' {
                return self.read_number_unit_after_first(c);
            }
        }
        self.unread(first);
        self.diagnostics.warning(line, 1, "expected a number");
        None
    }

    fn read_number_unit_after_first(&mut self, first: char) -> Option<(f64, String)> {
        let mut s = String::new();
        s.push(first);
        while let Some(t) = self.next() {
            if let TokenKind::Char(c, _) = t.kind {
                if c.is_ascii_digit() || c == '.' {
                    s.push(c);
                    continue;
                }
                if c.is_ascii_alphabetic() {
                    let mut unit = String::new();
                    unit.push(c);
                    while let Some(t2) = self.next() {
                        match t2.kind {
                            TokenKind::Char(c2, _) if c2.is_ascii_alphabetic() => unit.push(c2),
                            _ => {
                                self.unread(t2);
                                break;
                            }
                        }
                    }
                    let value: f64 = s.parse().unwrap_or(0.0);
                    return Some((value, unit));
                }
                self.unread(t);
                break;
            }
            self.unread(t);
            break;
        }
        Some((s.parse().unwrap_or(0.0), String::new()))
    }
}

fn compare_tokens(ex: &Expander, a: &Token, b: &Token) -> bool {
    match (&a.kind, &b.kind) {
        (TokenKind::Char(ca, _), TokenKind::Char(cb, _)) => ca == cb,
        (TokenKind::Control(ca), TokenKind::Control(cb)) => {
            if ca == cb {
                return true;
            }
            match (ex.macros.get(&**ca), ex.macros.get(&**cb)) {
                (Some(ma), Some(mb)) => {
                    ma.params == mb.params && ma.body == mb.body && ma.default == mb.default
                }
                _ => false,
            }
        }
        _ => a == b,
    }
}

fn parse_integer(s: &str) -> Option<i64> {
    let s = s.trim();
    let mut value = 0i64;
    let mut sign = 1;
    let mut started = false;
    for c in s.chars() {
        match c {
            '-' if !started => sign = -1,
            '+' if !started => {}
            '0'..='9' => {
                value = value
                    .saturating_mul(10)
                    .saturating_add((c as u8 - b'0') as i64);
                started = true;
            }
            _ if c.is_whitespace() => {}
            _ => return if started { Some(sign * value) } else { None },
        }
    }
    if started { Some(sign * value) } else { None }
}

fn substitute(body: &[Token], args: &[Vec<Token>]) -> Vec<Token> {
    let mut out = Vec::with_capacity(body.len());
    let mut i = 0;
    while i < body.len() {
        if let TokenKind::Char('#', Cat::Parameter) = body[i].kind {
            if i + 1 < body.len() {
                if let TokenKind::Char('#', Cat::Parameter) = body[i + 1].kind {
                    out.push(Token::char('#', Cat::Other, body[i].line));
                    i += 2;
                    continue;
                }
                if let TokenKind::Char(d, _) = body[i + 1].kind {
                    if let Some(n) = d.to_digit(10) {
                        if n > 0 {
                            if let Some(arg) = args.get(n as usize - 1) {
                                out.extend(arg.iter().cloned());
                            }
                            i += 2;
                            continue;
                        }
                    }
                }
            }
        }
        out.push(body[i].clone());
        i += 1;
    }
    out
}

fn add_lengths(a: &Length, b: &Length, base: f64) -> Length {
    let av = resolve_static(a, base);
    let bv = resolve_static(b, base);
    match (a, b) {
        (Length::Pt(x), Length::Pt(y)) => Length::Pt(x + y),
        (Length::Em(x), Length::Em(y)) => Length::Em(x + y),
        _ => Length::Pt(av + bv),
    }
}

fn resolve_static(l: &Length, base: f64) -> f64 {
    match l {
        Length::Pt(v) => *v,
        Length::Em(v) => *v * base,
        Length::Ex(v) => *v * base * 0.43,
        Length::Named(_) => 0.0,
        Length::Factor(v, name) => v * resolve_static(&Length::Named(name.clone()), base),
    }
}

fn split_options(s: &str) -> Vec<String> {
    s.split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

fn token_group(tokens: &[Token], start: usize) -> Option<(Vec<Token>, usize)> {
    if !tokens.get(start)?.is_begin_group() {
        return None;
    }
    let mut depth = 1usize;
    let mut i = start + 1;
    while i < tokens.len() {
        if tokens[i].is_begin_group() {
            depth += 1;
        } else if tokens[i].is_end_group() {
            depth -= 1;
            if depth == 0 {
                return Some((tokens[start + 1..i].to_vec(), i + 1));
            }
        }
        i += 1;
    }
    None
}

fn format_counter(kind: &str, value: i64, values: &HashMap<String, i64>, name: &str) -> String {
    match kind {
        "roman" => to_roman(value).to_lowercase(),
        "Roman" => to_roman(value),
        "alph" => alpha_counter(value, false),
        "Alph" => alpha_counter(value, true),
        "fnsymbol" => fn_symbol(value),
        _ => {
            // \arabic{subsection} is often used directly; for section-like
            // counters the package expects the composed form only through
            // \thesubsection, which is a macro.
            let _ = (values, name);
            value.to_string()
        }
    }
}

fn alpha_counter(mut n: i64, upper: bool) -> String {
    if n <= 0 {
        return String::new();
    }
    let mut s = String::new();
    n = (n - 1) % 26 + 1;
    let c = if upper {
        (b'A' + (n - 1) as u8) as char
    } else {
        (b'a' + (n - 1) as u8) as char
    };
    s.push(c);
    s
}

fn fn_symbol(n: i64) -> String {
    match n {
        1 => "*".into(),
        2 => "†".into(),
        3 => "‡".into(),
        4 => "§".into(),
        5 => "¶".into(),
        6 => "‖".into(),
        7 => "**".into(),
        8 => "††".into(),
        9 => "‡‡".into(),
        _ => n.to_string(),
    }
}

fn to_roman(mut n: i64) -> String {
    if n <= 0 || n > 3999 {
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

fn today_string() -> String {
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
    let (y, m, d) = civil_from_days(days);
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

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Is the command known to the front end?  Used by `\ifdefined`.
pub fn is_known_primitive(name: &str) -> bool {
    matches!(
        name,
        "documentclass"
            | "usepackage"
            | "begin"
            | "end"
            | "section"
            | "subsection"
            | "subsubsection"
            | "paragraph"
            | "subparagraph"
            | "chapter"
            | "part"
            | "textbf"
            | "textit"
            | "emph"
            | "texttt"
            | "textsf"
            | "textrm"
            | "textsc"
            | "underline"
            | "footnote"
            | "label"
            | "ref"
            | "eqref"
            | "pageref"
            | "cite"
            | "frac"
            | "sqrt"
            | "left"
            | "right"
            | "mathrm"
            | "mathbf"
            | "mathit"
            | "mathbb"
            | "mathcal"
            | "mathfrak"
            | "text"
            | "operatorname"
            | "item"
            | "newline"
            | "par"
            | "noindent"
            | "indent"
            | "hspace"
            | "vspace"
            | "rule"
            | "includegraphics"
            | "caption"
            | "maketitle"
            | "tableofcontents"
            | "today"
            | "LaTeX"
            | "TeX"
    ) || symbols::text_symbol(name).is_some()
        || symbols::math_symbol(name).is_some()
        || symbols::named_operator(name).is_some()
        || symbols::text_accent(name).is_some()
        || symbols::accent_from_name(name).is_some()
        || symbols::math_env(name)
        || symbols::matrix_env(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    fn expanded(src: &str) -> String {
        let (tokens, _) = lex(src);
        let mut ex = Expander::new(tokens);
        let mut out = Vec::new();
        while let Some(t) = ex.next() {
            out.push(t);
        }
        tokens_to_string(&out)
    }

    #[test]
    fn macros_expand() {
        assert_eq!(expanded("\\def\\x#1{[#1]}\\x{hi}"), "[hi]");
        assert_eq!(
            expanded("\\newcommand{\\x}[2][d]{#1-#2}\\x{a}\\x[b]{c}"),
            "d-ab-c"
        );
    }

    #[test]
    fn conditionals() {
        assert_eq!(expanded("\\iftrue yes\\else no\\fi"), "yes");
        assert_eq!(expanded("\\iffalse yes\\else no\\fi"), "no");
        assert_eq!(
            expanded("\\newif\\ifdraft\\drafttrue\\ifdraft y\\else n\\fi"),
            "y"
        );
    }

    #[test]
    fn counters_and_the() {
        assert_eq!(expanded("\\setcounter{section}{2}\\thesection"), "2");
        assert_eq!(
            expanded("\\setcounter{section}{2}\\setcounter{subsection}{3}\\thesubsection"),
            "2.3"
        );
    }

    #[test]
    fn user_environment() {
        assert_eq!(
            expanded("\\newenvironment{box}[1]{<#1>}{</#1>}\\begin{box}{x}hi\\end{box}"),
            "{<x>hi</x>}"
        );
    }
}
