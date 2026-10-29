//! Symbol tables shared by the text and math parsers.
//!
//! The tables intentionally cover the standard LaTeX/AMS vocabulary that
//! appears in papers and reports.  Unknown commands are diagnosed rather than
//! silently dropped.

use crate::ast::{
    AccentKind, AtomClass, ColumnAlign, Delimiter, MathAlphabet, MathNode, MathSymbol, MatrixKind,
};

/// Unicode replacement for a text-mode control word, if it is a simple symbol.
pub fn text_symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "ss" => "ß",
        "ae" => "æ",
        "AE" => "Æ",
        "oe" => "œ",
        "OE" => "Œ",
        "o" => "ø",
        "O" => "Ø",
        "l" => "ł",
        "L" => "Ł",
        "aa" => "å",
        "AA" => "Å",
        "i" => "ı",
        "j" => "ȷ",
        "dh" => "ð",
        "DH" => "Ð",
        "dj" => "đ",
        "DJ" => "Đ",
        "th" => "þ",
        "TH" => "Þ",
        "ng" => "ŋ",
        "NG" => "Ŋ",
        "ldots" | "dots" | "textellipsis" | "dotsc" | "dotsb" | "dotsm" | "dotsi" | "dotso" => "…",
        "textendash" => "–",
        "textemdash" => "—",
        "textquoteleft" => "‘",
        "textquoteright" => "’",
        "textquotedblleft" => "“",
        "textquotedblright" => "”",
        "quotedblbase" => "„",
        "quotesinglbase" => "‚",
        "guillemotleft" => "«",
        "guillemotright" => "»",
        "guilsinglleft" => "‹",
        "guilsinglright" => "›",
        "textbackslash" => "\\",
        "textasciitilde" => "~",
        "textasciicircum" => "^",
        "textunderscore" => "_",
        "textbar" => "|",
        "textless" => "<",
        "textgreater" => ">",
        "textbraceleft" => "{",
        "textbraceright" => "}",
        "textbullet" => "•",
        "textperiodcentered" => "·",
        "textdagger" => "†",
        "textdaggerdbl" => "‡",
        "dag" => "†",
        "ddag" => "‡",
        "S" => "§",
        "P" => "¶",
        "textsection" => "§",
        "textparagraph" => "¶",
        "copyright" => "©",
        "textcopyright" => "©",
        "textregistered" => "®",
        "texttrademark" => "™",
        "pounds" => "£",
        "textsterling" => "£",
        "euro" => "€",
        "texteuro" => "€",
        "textyen" => "¥",
        "textcent" => "¢",
        "textcurrency" => "¤",
        "textdegree" => "°",
        "degree" => "°",
        "textmu" => "µ",
        "textpm" => "±",
        "texttimes" => "×",
        "textdiv" => "÷",
        "textexclamdown" => "¡",
        "textquestiondown" => "¿",
        "textvisiblespace" => "␣",
        "TeX" => "TeX",
        "LaTeX" => "LaTeX",
        "LaTeXe" => "LaTeX2ε",
        "XeTeX" => "XeTeX",
        "LuaTeX" => "LuaTeX",
        "BibTeX" => "BibTeX",
        "AmS" => "AMS",
        "textcircled" => "○",
        "checkmark" => "✓",
        "textmarried" => "⚭",
        "textdivorced" => "⚮",
        "natural" => "♮",
        "flat" => "♭",
        "sharp" => "♯",
        "textnumero" => "№",
        "textordfeminine" => "ª",
        "textordmasculine" => "º",
        "textonehalf" => "½",
        "textonequarter" => "¼",
        "textthreequarters" => "¾",
        "textperthousand" => "‰",
        "textpertenthousand" => "‱",
        "textlquill" => "⁅",
        "%" => "%",
        "$" => "$",
        "&" => "&",
        "#" => "#",
        "_" => "_",
        "{" => "{",
        "}" => "}",
        "textrquill" => "⁆",
        _ => return None,
    })
}

/// Combining mark for a text accent command such as `\'` or `\c`.
pub fn text_accent(name: &str) -> Option<char> {
    Some(match name {
        "'" => '\u{0301}',
        "`" => '\u{0300}',
        "^" => '\u{0302}',
        "\"" => '\u{0308}',
        "~" => '\u{0303}',
        "=" => '\u{0304}',
        "." => '\u{0307}',
        "u" => '\u{0306}',
        "v" => '\u{030c}',
        "H" => '\u{030b}',
        "c" => '\u{0327}',
        "k" => '\u{0328}',
        "r" => '\u{030a}',
        "d" => '\u{0323}',
        "b" => '\u{0331}',
        "t" => '\u{0361}',
        _ => return None,
    })
}

/// A delimiter command or character.  `None` means the token is not a valid
/// delimiter in math mode.
pub fn delimiter(name_or_char: &str) -> Option<Delimiter> {
    Some(match name_or_char {
        "." => Delimiter::Empty,
        "(" | "lparen" => Delimiter::Char('('),
        ")" | "rparen" => Delimiter::Char(')'),
        "[" | "lbrack" => Delimiter::Char('['),
        "]" | "rbrack" => Delimiter::Char(']'),
        "{" | "lbrace" => Delimiter::Char('{'),
        "}" | "rbrace" => Delimiter::Char('}'),
        "|" | "vert" => Delimiter::Char('|'),
        "Vert" => Delimiter::Char('‖'),
        "lvert" => Delimiter::Char('|'),
        "rvert" => Delimiter::Char('|'),
        "lVert" => Delimiter::Char('‖'),
        "rVert" => Delimiter::Char('‖'),
        "langle" => Delimiter::Char('⟨'),
        "rangle" => Delimiter::Char('⟩'),
        "lfloor" => Delimiter::Char('⌊'),
        "rfloor" => Delimiter::Char('⌋'),
        "lceil" => Delimiter::Char('⌈'),
        "rceil" => Delimiter::Char('⌉'),
        "backslash" => Delimiter::Char('\\'),
        "uparrow" => Delimiter::Char('↑'),
        "downarrow" => Delimiter::Char('↓'),
        "updownarrow" => Delimiter::Char('↕'),
        "Uparrow" => Delimiter::Char('⇑'),
        "Downarrow" => Delimiter::Char('⇓'),
        "Updownarrow" => Delimiter::Char('⇕'),
        "slash" => Delimiter::Char('/'),
        "lgroup" => Delimiter::Char('⟮'),
        "rgroup" => Delimiter::Char('⟯'),
        "lmoustache" => Delimiter::Char('⎰'),
        "rmoustache" => Delimiter::Char('⎱'),
        _ => return None,
    })
}

pub fn math_delimiter_char(d: &Delimiter) -> Option<char> {
    match d {
        Delimiter::Empty => None,
        Delimiter::Char(c) => Some(*c),
        Delimiter::Named(n) => match *n {
            "lvert" | "rvert" => Some('|'),
            "lVert" | "rVert" => Some('‖'),
            _ => None,
        },
    }
}

fn sym(ch: char, class: AtomClass) -> MathSymbol {
    MathSymbol {
        ch,
        class,
        alphabet: MathAlphabet::Normal,
        fallback: None,
    }
}

fn ord(ch: char) -> MathNode {
    MathNode::Symbol(MathSymbol {
        ch,
        class: AtomClass::Ord,
        alphabet: MathAlphabet::Normal,
        fallback: None,
    })
}

/// Math symbol referenced by a control word.
pub fn math_symbol(name: &str) -> Option<MathNode> {
    let s = |ch: char, class: AtomClass| Some(MathNode::Symbol(sym(ch, class)));
    // Greek, both alphabets.  Variant glyphs are separate entries.
    let greek = match name {
        "alpha" => 'α',
        "beta" => 'β',
        "gamma" => 'γ',
        "delta" => 'δ',
        "epsilon" => 'ϵ',
        "varepsilon" => 'ε',
        "zeta" => 'ζ',
        "eta" => 'η',
        "theta" => 'θ',
        "vartheta" => 'ϑ',
        "iota" => 'ι',
        "kappa" => 'κ',
        "varkappa" => 'ϰ',
        "lambda" => 'λ',
        "mu" => 'μ',
        "nu" => 'ν',
        "xi" => 'ξ',
        "omicron" => 'ο',
        "pi" => 'π',
        "varpi" => 'ϖ',
        "rho" => 'ρ',
        "varrho" => 'ϱ',
        "sigma" => 'σ',
        "varsigma" => 'ς',
        "tau" => 'τ',
        "upsilon" => 'υ',
        "phi" => 'ϕ',
        "varphi" => 'φ',
        "chi" => 'χ',
        "psi" => 'ψ',
        "omega" => 'ω',
        "Gamma" => 'Γ',
        "Delta" => 'Δ',
        "Theta" => 'Θ',
        "Lambda" => 'Λ',
        "Xi" => 'Ξ',
        "Pi" => 'Π',
        "Sigma" => 'Σ',
        "Upsilon" => 'Υ',
        "Phi" => 'Φ',
        "Psi" => 'Ψ',
        "Omega" => 'Ω',
        "varGamma" => 'Γ',
        "varDelta" => 'Δ',
        "varTheta" => 'Θ',
        "varLambda" => 'Λ',
        "varXi" => 'Ξ',
        "varPi" => 'Π',
        "varSigma" => 'Σ',
        "varUpsilon" => 'Υ',
        "varPhi" => 'Φ',
        "varPsi" => 'Ψ',
        "varOmega" => 'Ω',
        _ => '\0',
    };
    if greek != '\0' {
        return Some(MathNode::Symbol(MathSymbol {
            ch: greek,
            class: AtomClass::Ord,
            alphabet: MathAlphabet::Italic,
            fallback: None,
        }));
    }

    use AtomClass::*;
    match name {
        // Ordinary symbols
        "infty" => s('∞', Ord),
        "partial" => s('∂', Ord),
        "nabla" => s('∇', Ord),
        "forall" => s('∀', Ord),
        "exists" => s('∃', Ord),
        "nexists" => s('∄', Ord),
        "emptyset" => s('∅', Ord),
        "varnothing" => s('∅', Ord),
        "neg" | "lnot" => s('¬', Ord),
        "top" => s('⊤', Ord),
        "bot" => s('⊥', Ord),
        "angle" => s('∠', Ord),
        "triangle" => s('△', Ord),
        "square" => s('□', Ord),
        "blacksquare" => s('■', Ord),
        "lozenge" => s('◊', Ord),
        "clubsuit" => s('♣', Ord),
        "diamondsuit" => s('♢', Ord),
        "heartsuit" => s('♡', Ord),
        "spadesuit" => s('♠', Ord),
        "surd" => s('√', Ord),
        "aleph" => s('ℵ', Ord),
        "beth" => s('ℶ', Ord),
        "gimel" => s('ℷ', Ord),
        "daleth" => s('ℸ', Ord),
        "hbar" => s('ℏ', Ord),
        "ell" => s('ℓ', Ord),
        "wp" => s('℘', Ord),
        "Re" => s('ℜ', Ord),
        "Im" => s('ℑ', Ord),
        "prime" => s('′', Ord),
        "backprime" => s('‵', Ord),
        "mho" => s('℧', Ord),
        "eth" => s('ð', Ord),
        "P" => s('¶', Ord),
        "S" => s('§', Ord),
        "copyright" => s('©', Ord),
        "pounds" => s('£', Ord),
        "euro" => s('€', Ord),
        "checkmark" => s('✓', Ord),
        "degree" => s('°', Ord),
        "colon" => s(':', Punct),
        "cdotp" => s('·', Punct),
        "ldotp" => s('.', Punct),
        "dots" | "ldots" | "cdots" | "dotsb" | "dotsc" | "dotsm" | "dotsi" | "dotso" => {
            s('…', Inner)
        }
        "ddots" => s('⋱', Ord),
        "iddots" => s('⋰', Ord),
        "vdots" => s('⋮', Ord),

        // Binary operators
        "pm" => s('±', Bin),
        "mp" => s('∓', Bin),
        "times" => s('×', Bin),
        "div" => s('÷', Bin),
        "cdot" => s('·', Bin),
        "ast" => s('∗', Bin),
        "star" => s('⋆', Bin),
        "circ" => s('∘', Bin),
        "bullet" => s('•', Bin),
        "oplus" => s('⊕', Bin),
        "ominus" => s('⊖', Bin),
        "otimes" => s('⊗', Bin),
        "oslash" => s('⊘', Bin),
        "odot" => s('⊙', Bin),
        "cap" => s('∩', Bin),
        "cup" => s('∪', Bin),
        "uplus" => s('⊎', Bin),
        "sqcap" => s('⊓', Bin),
        "sqcup" => s('⊔', Bin),
        "vee" => s('∨', Bin),
        "wedge" => s('∧', Bin),
        "land" => s('∧', Bin),
        "lor" => s('∨', Bin),
        "setminus" | "smallsetminus" => s('\\', Bin),
        "wr" => s('≀', Bin),
        "diamond" => s('⋄', Bin),
        "triangleleft" => s('◁', Bin),
        "triangleright" => s('▷', Bin),
        "bigtriangleup" => s('△', Bin),
        "bigtriangledown" => s('▽', Bin),
        "dagger" => s('†', Bin),
        "ddagger" => s('‡', Bin),
        "amalg" => s('⨿', Bin),
        "lhd" => s('⊲', Bin),
        "rhd" => s('⊳', Bin),
        "unlhd" => s('⊴', Bin),
        "unrhd" => s('⊵', Bin),
        "boxplus" => s('⊞', Bin),
        "boxminus" => s('⊟', Bin),
        "boxtimes" => s('⊠', Bin),
        "boxdot" => s('⊡', Bin),
        "ltimes" => s('⋉', Bin),
        "rtimes" => s('⋊', Bin),
        "curlyvee" => s('⋎', Bin),
        "curlywedge" => s('⋏', Bin),
        "intercal" => s('⊺', Bin),

        // Relations
        "leq" | "le" => s('≤', Rel),
        "geq" | "ge" => s('≥', Rel),
        "neq" | "ne" => s('≠', Rel),
        "sim" => s('∼', Rel),
        "simeq" => s('≃', Rel),
        "approx" => s('≈', Rel),
        "cong" => s('≅', Rel),
        "equiv" => s('≡', Rel),
        "propto" => s('∝', Rel),
        "subset" => s('⊂', Rel),
        "supset" => s('⊃', Rel),
        "subseteq" => s('⊆', Rel),
        "supseteq" => s('⊇', Rel),
        "in" => s('∈', Rel),
        "ni" | "owns" => s('∋', Rel),
        "notin" => s('∉', Rel),
        "perp" => s('⊥', Rel),
        "parallel" => s('∥', Rel),
        "mid" => s('|', Rel),
        "nmid" => s('∤', Rel),
        "prec" => s('≺', Rel),
        "succ" => s('≻', Rel),
        "preceq" => s('≼', Rel),
        "succeq" => s('≽', Rel),
        "ll" => s('≪', Rel),
        "gg" => s('≫', Rel),
        "asymp" => s('≍', Rel),
        "bowtie" => s('⋈', Rel),
        "doteq" => s('≐', Rel),
        "models" => s('⊨', Rel),
        "vdash" => s('⊢', Rel),
        "dashv" => s('⊣', Rel),
        "smile" => s('⌣', Rel),
        "frown" => s('⌢', Rel),
        "sqsubset" => s('⊏', Rel),
        "sqsupset" => s('⊐', Rel),
        "sqsubseteq" => s('⊑', Rel),
        "sqsupseteq" => s('⊒', Rel),
        "lesssim" => s('≲', Rel),
        "gtrsim" => s('≳', Rel),
        "lessapprox" => s('⪅', Rel),
        "gtrapprox" => s('⪆', Rel),
        "triangleq" => s('≜', Rel),
        "coloneqq" | "coloneq" => s('≔', Rel),
        "therefore" => s('∴', Rel),
        "because" => s('∵', Rel),
        "leqslant" => s('⩽', Rel),
        "geqslant" => s('⩾', Rel),
        "nleq" => s('≰', Rel),
        "ngeq" => s('≱', Rel),
        "nless" => s('≮', Rel),
        "ngtr" => s('≯', Rel),
        "nsim" => s('≁', Rel),
        "ncong" => s('≇', Rel),
        "nparallel" => s('∦', Rel),
        "subsetneq" => s('⊊', Rel),
        "supsetneq" => s('⊋', Rel),
        "varsubsetneq" => s('⊊', Rel),
        "varsupsetneq" => s('⊋', Rel),
        "Vdash" => s('⊩', Rel),
        "vDash" => s('⊨', Rel),
        "Vvdash" => s('⊪', Rel),
        "between" => s('≬', Rel),
        "pitchfork" => s('⋔', Rel),

        // Arrows
        "leftarrow" | "gets" => s('←', Rel),
        "rightarrow" | "to" => s('→', Rel),
        "leftrightarrow" => s('↔', Rel),
        "Leftarrow" => s('⇐', Rel),
        "Rightarrow" => s('⇒', Rel),
        "Leftrightarrow" => s('⇔', Rel),
        "mapsto" => s('↦', Rel),
        "longmapsto" => s('⟼', Rel),
        "hookrightarrow" => s('↪', Rel),
        "hookleftarrow" => s('↩', Rel),
        "uparrow" => s('↑', Rel),
        "downarrow" => s('↓', Rel),
        "updownarrow" => s('↕', Rel),
        "Uparrow" => s('⇑', Rel),
        "Downarrow" => s('⇓', Rel),
        "Updownarrow" => s('⇕', Rel),
        "nearrow" => s('↗', Rel),
        "searrow" => s('↘', Rel),
        "swarrow" => s('↙', Rel),
        "nwarrow" => s('↖', Rel),
        "longleftarrow" => s('⟵', Rel),
        "longrightarrow" => s('⟶', Rel),
        "longleftrightarrow" => s('⟷', Rel),
        "Longleftarrow" => s('⟸', Rel),
        "Longrightarrow" => s('⟹', Rel),
        "Longleftrightarrow" => s('⟺', Rel),
        "rightsquigarrow" => s('⇝', Rel),
        "leadsto" => s('⇝', Rel),
        "rightharpoonup" => s('⇀', Rel),
        "rightharpoondown" => s('⇁', Rel),
        "leftharpoonup" => s('↼', Rel),
        "leftharpoondown" => s('↽', Rel),
        "rightleftharpoons" => s('⇌', Rel),
        "leftrightharpoons" => s('⇋', Rel),
        "twoheadrightarrow" => s('↠', Rel),
        "twoheadleftarrow" => s('↞', Rel),
        "rightarrowtail" => s('↣', Rel),
        "leftarrowtail" => s('↢', Rel),
        "curvearrowright" => s('↷', Rel),
        "curvearrowleft" => s('↶', Rel),
        "circlearrowright" => s('↻', Rel),
        "circlearrowleft" => s('↺', Rel),

        // Big operators
        "sum" => big('∑'),
        "prod" => big('∏'),
        "coprod" => big('∐'),
        "int" => big_nolimits('∫'),
        "iint" => big_nolimits('∬'),
        "iiint" => big_nolimits('∭'),
        "iiiint" => big_nolimits('⨌'),
        "oint" => big_nolimits('∮'),
        "oiint" => big_nolimits('∯'),
        "oiiint" => big_nolimits('∰'),
        "bigcup" => big('⋃'),
        "bigcap" => big('⋂'),
        "bigvee" => big('⋁'),
        "bigwedge" => big('⋀'),
        "bigoplus" => big('⨁'),
        "bigotimes" => big('⨂'),
        "bigodot" => big('⨀'),
        "biguplus" => big('⨄'),
        "bigsqcup" => big('⨆'),

        // Delimiters used as ordinary symbols
        "langle" => s('⟨', Open),
        "rangle" => s('⟩', Close),
        "lfloor" => s('⌊', Open),
        "rfloor" => s('⌋', Close),
        "lceil" => s('⌈', Open),
        "rceil" => s('⌉', Close),
        "lbrace" => s('{', Open),
        "rbrace" => s('}', Close),
        "vert" => s('|', Ord),
        "Vert" => s('‖', Ord),
        "lvert" => s('|', Open),
        "rvert" => s('|', Close),
        "lVert" => s('‖', Open),
        "rVert" => s('‖', Close),
        "backslash" => s('\\', Ord),

        _ => return None,
    }
}

fn big(ch: char) -> Option<MathNode> {
    Some(MathNode::BigOp {
        ch,
        limits: Default::default(),
    })
}

fn big_nolimits(ch: char) -> Option<MathNode> {
    Some(MathNode::BigOp {
        ch,
        limits: crate::ast::Limits::No,
    })
}

impl Default for crate::ast::Limits {
    fn default() -> Self {
        crate::ast::Limits::Auto
    }
}

/// Operator names with automatic limits in display style.
pub fn named_operator(name: &str) -> Option<(&'static str, bool)> {
    Some(match name {
        "arccos" => ("arccos", false),
        "arcsin" => ("arcsin", false),
        "arctan" => ("arctan", false),
        "arg" => ("arg", false),
        "cos" => ("cos", false),
        "cosh" => ("cosh", false),
        "cot" => ("cot", false),
        "coth" => ("coth", false),
        "csc" => ("csc", false),
        "deg" => ("deg", false),
        "det" => ("det", true),
        "dim" => ("dim", false),
        "exp" => ("exp", false),
        "gcd" => ("gcd", true),
        "hom" => ("hom", false),
        "inf" => ("inf", true),
        "ker" => ("ker", false),
        "lg" => ("lg", false),
        "lim" => ("lim", true),
        "liminf" => ("lim inf", true),
        "limsup" => ("lim sup", true),
        "ln" => ("ln", false),
        "log" => ("log", false),
        "max" => ("max", true),
        "min" => ("min", true),
        "Pr" => ("Pr", true),
        "sec" => ("sec", false),
        "sin" => ("sin", false),
        "sinh" => ("sinh", false),
        "sup" => ("sup", true),
        "tan" => ("tan", false),
        "tanh" => ("tanh", false),
        "mod" => ("mod", false),
        "bmod" => ("mod", false),
        _ => return None,
    })
}

pub fn accent_from_name(name: &str) -> Option<AccentKind> {
    Some(match name {
        "hat" => AccentKind::Hat,
        "widehat" => AccentKind::WideHat,
        "bar" => AccentKind::Bar,
        "overline" => AccentKind::Overline,
        "underline" => AccentKind::Underline,
        "tilde" => AccentKind::Tilde,
        "widetilde" => AccentKind::WideTilde,
        "dot" => AccentKind::Dot,
        "ddot" => AccentKind::Ddot,
        "dddot" => AccentKind::Dddot,
        "vec" => AccentKind::Vec,
        "check" => AccentKind::Check,
        "breve" => AccentKind::Breve,
        "acute" => AccentKind::Acute,
        "grave" => AccentKind::Grave,
        _ => return None,
    })
}

/// Text commands that only change the current style.  Returns
/// (family, bold, italic, smallcaps, underline) or None if not a declarative
/// style command.
pub fn declaration_style(name: &str) -> Option<(u8, bool, bool, bool, bool)> {
    Some(match name {
        "bfseries" | "bf" => (0, true, false, false, false),
        "mdseries" => (0, false, false, false, false),
        "itshape" | "em" | "it" | "sl" => (0, false, true, false, false),
        "slshape" => (0, false, true, false, false),
        "upshape" => (0, false, false, false, false),
        "scshape" | "sc" => (0, false, false, true, false),
        "ttfamily" | "tt" => (2, false, false, false, false),
        "sffamily" | "sf" => (1, false, false, false, false),
        "rmfamily" | "rm" => (0, false, false, false, false),
        "normalfont" => (0, false, false, false, false),
        _ => return None,
    })
}

/// Absolute point sizes from LaTeX's size10/size11/size12 class options.
pub fn latex_size(name: &str, class_pt: f64) -> Option<f64> {
    let class = if class_pt >= 11.5 {
        12
    } else if class_pt >= 10.5 {
        11
    } else {
        10
    };
    Some(match (class, name) {
        (_, "normalsize") => match class {
            12 => 12.0,
            11 => 10.95,
            _ => 10.0,
        },
        (10, "tiny") => 5.0,
        (10, "scriptsize") => 7.0,
        (10, "footnotesize") => 8.0,
        (10, "small") => 9.0,
        (11, "tiny") => 6.0,
        (11, "scriptsize") => 8.0,
        (11, "footnotesize") => 9.0,
        (11, "small") => 10.0,
        (12, "tiny") => 6.0,
        (12, "scriptsize") => 8.0,
        (12, "footnotesize") => 10.0,
        (12, "small") => 10.95,
        (10, "large") | (11, "large") => 12.0,
        (12, "large") => 14.4,
        (10, "Large") | (11, "Large") => 14.4,
        (12, "Large") => 17.28,
        (10, "LARGE") | (11, "LARGE") => 17.28,
        (12, "LARGE") => 20.74,
        (10, "huge") | (11, "huge") => 20.74,
        (12, "huge") => 24.88,
        (10, "Huge") | (11, "Huge") => 24.88,
        (12, "Huge") => 29.86,
        _ => return None,
    })
}

pub fn font_size_factor(name: &str) -> Option<f64> {
    Some(match name {
        "tiny" => 0.5,
        "scriptsize" => 0.7,
        "footnotesize" => 0.8,
        "small" => 0.9,
        "normalsize" => 1.0,
        "large" => 1.2,
        "Large" => 1.44,
        "LARGE" => 1.728,
        "huge" => 2.074,
        "Huge" => 2.488,
        _ => return None,
    })
}

/// Commands that terminate a paragraph and begin a block-level construct.
pub fn is_block_command(name: &str) -> bool {
    matches!(
        name,
        "part"
            | "chapter"
            | "section"
            | "subsection"
            | "subsubsection"
            | "paragraph"
            | "subparagraph"
            | "begin"
            | "end"
            | "par"
            | "newpage"
            | "clearpage"
            | "cleardoublepage"
            | "pagebreak"
            | "nopagebreak"
            | "maketitle"
            | "tableofcontents"
            | "listoffigures"
            | "listoftables"
            | "appendix"
            | "vspace"
            | "vspace*"
            | "smallskip"
            | "medskip"
            | "bigskip"
            | "hrule"
            | "rule"
            | "item"
            | "bibliography"
            | "bibliographystyle"
            | "printbibliography"
    ) || name.starts_with("thebibliography")
}

pub fn math_env(name: &str) -> bool {
    matches!(
        name,
        "equation"
            | "equation*"
            | "align"
            | "align*"
            | "gather"
            | "gather*"
            | "multline"
            | "multline*"
            | "eqnarray"
            | "eqnarray*"
            | "displaymath"
            | "math"
    )
}

pub fn matrix_env(name: &str) -> Option<(MatrixKind, Vec<ColumnAlign>)> {
    use MatrixKind::*;
    Some(match name {
        "matrix" => (Plain, vec![]),
        "pmatrix" => (Paren, vec![]),
        "bmatrix" => (Bracket, vec![]),
        "Bmatrix" => (Brace, vec![]),
        "vmatrix" => (VBar, vec![]),
        "Vmatrix" => (DoubleVBar, vec![]),
        "cases" => (Cases, vec![ColumnAlign::Left, ColumnAlign::Left]),
        "aligned" => (Aligned, vec![]),
        "gathered" => (Gathered, vec![]),
        "split" => (Aligned, vec![]),
        "alignedat" => (Aligned, vec![]),
        "smallmatrix" => (Small, vec![]),
        "subarray" => (Plain, vec![ColumnAlign::Center]),
        "array" => (Plain, vec![]),
        _ => return None,
    })
}

pub fn delimiter_pair(kind: MatrixKind) -> (Delimiter, Delimiter) {
    match kind {
        MatrixKind::Paren => (Delimiter::Char('('), Delimiter::Char(')')),
        MatrixKind::Bracket => (Delimiter::Char('['), Delimiter::Char(']')),
        MatrixKind::Brace => (Delimiter::Char('{'), Delimiter::Char('}')),
        MatrixKind::VBar => (Delimiter::Char('|'), Delimiter::Char('|')),
        MatrixKind::DoubleVBar => (Delimiter::Char('‖'), Delimiter::Char('‖')),
        MatrixKind::Cases => (Delimiter::Char('{'), Delimiter::Empty),
        _ => (Delimiter::Empty, Delimiter::Empty),
    }
}

/// Map a character to its Unicode mathematical-alphanumeric equivalent.
pub fn math_alphabet_char(c: char, alphabet: MathAlphabet) -> char {
    use MathAlphabet::*;
    match alphabet {
        Normal => c,
        Italic => match c {
            'A'..='Z' => char::from_u32(0x1D434 + (c as u32 - 'A' as u32)).unwrap_or(c),
            'a'..='z' => char::from_u32(0x1D44E + (c as u32 - 'a' as u32)).unwrap_or(c),
            'α'..='ω' => {
                if c == 'ς' {
                    c
                } else {
                    char::from_u32(0x1D6FC + (c as u32 - 'α' as u32)).unwrap_or(c)
                }
            }
            'Γ'..='Ω' => char::from_u32(0x1D6E2 + (c as u32 - 'Γ' as u32)).unwrap_or(c),
            'ϑ' => 'ϑ',
            'ϕ' => 'ϕ',
            'ϵ' => 'ϵ',
            'ϖ' => 'ϖ',
            'ϱ' => 'ϱ',
            'ϰ' => 'ϰ',
            _ => c,
        },
        Bold => match c {
            'A'..='Z' => char::from_u32(0x1D400 + (c as u32 - 'A' as u32)).unwrap_or(c),
            'a'..='z' => char::from_u32(0x1D41A + (c as u32 - 'a' as u32)).unwrap_or(c),
            '0'..='9' => char::from_u32(0x1D7CE + (c as u32 - '0' as u32)).unwrap_or(c),
            'α'..='ω' => char::from_u32(0x1D6C2 + (c as u32 - 'α' as u32)).unwrap_or(c),
            'Γ'..='Ω' => char::from_u32(0x1D6A8 + (c as u32 - 'Γ' as u32)).unwrap_or(c),
            '∇' => '𝛁',
            _ => c,
        },
        BoldItalic => match c {
            'A'..='Z' => char::from_u32(0x1D468 + (c as u32 - 'A' as u32)).unwrap_or(c),
            'a'..='z' => char::from_u32(0x1D482 + (c as u32 - 'a' as u32)).unwrap_or(c),
            'α'..='ω' => char::from_u32(0x1D736 + (c as u32 - 'α' as u32)).unwrap_or(c),
            'Γ'..='Ω' => char::from_u32(0x1D71C + (c as u32 - 'Γ' as u32)).unwrap_or(c),
            _ => c,
        },
        Sans => match c {
            'A'..='Z' => char::from_u32(0x1D5A0 + (c as u32 - 'A' as u32)).unwrap_or(c),
            'a'..='z' => char::from_u32(0x1D5BA + (c as u32 - 'a' as u32)).unwrap_or(c),
            '0'..='9' => char::from_u32(0x1D7E2 + (c as u32 - '0' as u32)).unwrap_or(c),
            _ => c,
        },
        Mono => match c {
            'A'..='Z' => char::from_u32(0x1D670 + (c as u32 - 'A' as u32)).unwrap_or(c),
            'a'..='z' => char::from_u32(0x1D68A + (c as u32 - 'a' as u32)).unwrap_or(c),
            '0'..='9' => char::from_u32(0x1D7F6 + (c as u32 - '0' as u32)).unwrap_or(c),
            _ => c,
        },
        Script => match c {
            'A' => '𝒜',
            'B' => 'ℬ',
            'C' => '𝒞',
            'D' => '𝒟',
            'E' => 'ℰ',
            'F' => 'ℱ',
            'G' => '𝒢',
            'H' => 'ℋ',
            'I' => 'ℐ',
            'J' => '𝒥',
            'K' => '𝒦',
            'L' => 'ℒ',
            'M' => 'ℳ',
            'N' => '𝒩',
            'O' => '𝒪',
            'P' => '𝒫',
            'Q' => '𝒬',
            'R' => 'ℛ',
            'S' => '𝒮',
            'T' => '𝒯',
            'U' => '𝒰',
            'V' => '𝒱',
            'W' => '𝒲',
            'X' => '𝒳',
            'Y' => '𝒴',
            'Z' => '𝒵',
            'a' => '𝒶',
            'b' => '𝒷',
            'c' => '𝒸',
            'd' => '𝒹',
            'e' => 'ℯ',
            'f' => '𝒻',
            'g' => 'ℊ',
            'h' => '𝒽',
            'i' => '𝒾',
            'j' => '𝒿',
            'k' => '𝓀',
            'l' => '𝓁',
            'm' => '𝓂',
            'n' => '𝓃',
            'o' => 'ℴ',
            'p' => '𝓅',
            'q' => '𝓆',
            'r' => '𝓇',
            's' => '𝓈',
            't' => '𝓉',
            'u' => '𝓊',
            'v' => '𝓋',
            'w' => '𝓌',
            'x' => '𝓍',
            'y' => '𝓎',
            'z' => '𝓏',
            _ => c,
        },
        Fraktur => match c {
            'A' => '𝔄',
            'B' => '𝔅',
            'C' => 'ℭ',
            'D' => '𝔇',
            'E' => '𝔈',
            'F' => '𝔉',
            'G' => '𝔊',
            'H' => 'ℌ',
            'I' => 'ℑ',
            'J' => '𝔍',
            'K' => '𝔎',
            'L' => '𝔏',
            'M' => '𝔐',
            'N' => '𝔑',
            'O' => '𝔒',
            'P' => '𝔓',
            'Q' => '𝔔',
            'R' => 'ℜ',
            'S' => '𝔖',
            'T' => '𝔗',
            'U' => '𝔘',
            'V' => '𝔙',
            'W' => '𝔚',
            'X' => '𝔛',
            'Y' => '𝔜',
            'Z' => 'ℨ',
            'a'..='z' => char::from_u32(0x1D51E + (c as u32 - 'a' as u32)).unwrap_or(c),
            _ => c,
        },
        DoubleStruck => match c {
            'A' => '𝔸',
            'B' => '𝔹',
            'C' => 'ℂ',
            'D' => '𝔻',
            'E' => '𝔼',
            'F' => '𝔽',
            'G' => '𝔾',
            'H' => 'ℍ',
            'I' => '𝕀',
            'J' => '𝕁',
            'K' => '𝕂',
            'L' => '𝕃',
            'M' => '𝕄',
            'N' => 'ℕ',
            'O' => '𝕆',
            'P' => 'ℙ',
            'Q' => 'ℚ',
            'R' => 'ℝ',
            'S' => '𝕊',
            'T' => '𝕋',
            'U' => '𝕌',
            'V' => '𝕍',
            'W' => '𝕎',
            'X' => '𝕏',
            'Y' => '𝕐',
            'Z' => 'ℤ',
            'a'..='z' => char::from_u32(0x1D552 + (c as u32 - 'a' as u32)).unwrap_or(c),
            '0'..='9' => char::from_u32(0x1D7D8 + (c as u32 - '0' as u32)).unwrap_or(c),
            _ => c,
        },
    }
}

#[allow(dead_code)]
fn _keep_ord() -> MathNode {
    ord('?')
}
