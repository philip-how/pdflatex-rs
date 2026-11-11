# latex-rs code survey (branch `tex-engine-trial`)

> **Historical survey note:** paths in this report describe the tree before the
> 2026-11-11 native-first reorganization.  Legacy crates and assets now live under
> `legacy/`; native `lrs-vm`/`lrs-kpse` remain under `crates/`.

Base commit `73345a0`. All paths relative to repository root; `file:line` references are to that commit.
No code was changed for this survey.

## 1. Crate graph

`lrs-cli -> lrs-engine -> {lrs-tex, lrs-layout, lrs-pdf}`; `lrs-layout -> lrs-tex`; `lrs-pdf -> {lrs-layout, lrs-tex}`; `lrs-tex` depends only on `unicode-normalization` and `rustc-hash`.

| Crate | src LOC | Files | Purpose |
|---|---:|---:|---|
| `lrs-tex` | 12,782 | 11 | Lexer, macro expander, LaTeX document parser, math parser, AST, `\input`/`.bbl`/`.bib` handling |
| `lrs-layout` | 24,645 | 15 | Fonts/shaping, paragraph line breaking, math layout, page building, floats, display list, layout caches |
| `lrs-pdf` | 4,092 | 4 | Direct PDF 1.7 writer, TrueType subsetting, Type1 embedding, images, links, bookmarks |
| `lrs-engine` | 3,508 | 1 | Compile pipeline, class/package text scanning, layout configuration, cross-compile caches |
| `lrs-cli` | 322 | 1 | `lrs build`, `lrs watch`, `lrs bench` binary |

Key modules:

| File | Role |
|---|---|
| `crates/lrs-tex/src/lib.rs:1-26` | Public re-exports: `lex`, `parse`, `Document`, AST, `Diagnostics` |
| `crates/lrs-tex/src/lexer.rs:17` | `lex(&str) -> (Vec<Token>, Diagnostics)` |
| `crates/lrs-tex/src/token.rs:6,20,31` | `Cat`, `TokenKind`, `Token` |
| `crates/lrs-tex/src/expander.rs:82` | `Expander`: macro frames, primitive emulation, counters/lengths/flags |
| `crates/lrs-tex/src/parser.rs:132` | `parse(&str, ParseOptions) -> (Document, Diagnostics)`; hardcoded LaTeX semantics |
| `crates/lrs-tex/src/ast.rs:568` | `Document` and the entire document/math model |
| `crates/lrs-tex/src/math.rs:208` | `parse_expr` / `parse_row`: LaTeX math tokens -> `MathNode` |
| `crates/lrs-tex/src/symbols.rs:12,215,558,622,639,696` | Hardcoded text symbols, math symbols, operators, accents, size declarations, block commands |
| `crates/lrs-tex/src/input.rs:18` | Textual `\input`/`\include`/`\bibliography` expansion before lexing |
| `crates/lrs-tex/src/bib.rs:29` | `.bbl` preference and `.bib` -> `thebibliography` fallback |
| `crates/lrs-layout/src/layout.rs:639` | `DocumentLayouter::layout(&Document) -> LayoutResult`; page builder at `:4560` |
| `crates/lrs-layout/src/paragraph.rs:180` | `ParagraphLayouter::layout(&[Inline], &ParagraphConfig) -> ParagraphLayout` |
| `crates/lrs-layout/src/mathlayout.rs:94` | `layout_expr(&FontBook, &[MathNode], MathEnv) -> HB` |
| `crates/lrs-layout/src/font.rs:886` | `FontBook`: bundled OpenType/Type1 faces, TFM binding, shaping |
| `crates/lrs-layout/src/tfm.rs:12,52` | TFM data and parser |
| `crates/lrs-layout/src/hyphen.rs:24,33` | Liang trie hyphenator, bundled `hyphen-en-us.tex` |
| `crates/lrs-layout/src/cache.rs:12` | `LayoutCache` (paragraph/math/material/page memo) |
| `crates/lrs-layout/src/display.rs:14,210` | `Item` display primitives and `HB` horizontal box |
| `crates/lrs-layout/src/image.rs:92` | `ImageStore` (PNG/JPEG/PDF) |
| `crates/lrs-pdf/src/writer.rs:109,120` | `write_pdf`, `write_pdf_cached` |
| `crates/lrs-pdf/src/type1.rs:429` | Type1 PFB/AFM parser and subsetter |
| `crates/lrs-engine/src/lib.rs:32,69` | `Engine`, `compile_source` |

Public entry points: `lrs_tex::parse`, `lrs_tex::lex`, `lrs_tex::Expander::{new,next}`, `lrs_tex::input::expand_inputs_with_job`,
`lrs_tex::bib::resolve_bibliographies_with_job`, `lrs_layout::font::FontBook::load_builtin`, `lrs_layout::paragraph::ParagraphLayouter::{new,layout}`,
`lrs_layout::layout::DocumentLayouter::{new,layout}`, `lrs_layout::mathlayout::layout_expr`, `lrs_pdf::{write_pdf,write_pdf_cached}`,
`lrs_engine::Engine::{new,compile_file,compile_source,reset_cache}`.

## 2. lrs-tex front end

### 2.1 Pipeline

`Engine::compile_source` (`crates/lrs-engine/src/lib.rs:69-480`):
strip comments -> `scan_documentclass` -> `expand_inputs_with_job` (textual) -> `resolve_bibliographies_with_job` ->
`inject_local_definitions` -> `lrs_tex::parse`. Inside `parse` (`parser.rs:132-249`): raw-source class scan -> `lex` -> `Expander` ->
recursive-descent parser pulling expanded tokens -> `Document`.

### 2.2 Lexing and catcodes

- `Cat` has exactly 10 variants: `BeginGroup, EndGroup, MathShift, Align, Parameter, Superscript, Subscript, Space, Letter, Other` (`token.rs:6-17`). No comment/escape/active/ignored/end-of-line/invalid categories.
- Categories are assigned once by `Lexer::run` (`lexer.rs:53-188`): `{ } $ & # ^ _` fixed; whitespace -> `Cat::Space`; `c.is_alphabetic()` -> `Cat::Letter`; everything else `Cat::Other`. `~` becomes U+00A0 `Cat::Other` (`lexer.rs:162-169`). `%` always starts a comment (`lexer.rs:56`). `^^` notation is decoded (`lexer.rs:228-264`).
- `@` is always a control-word letter (`lexer.rs:271-275`); therefore `\makeatletter`/`\makeatother` cannot change tokenization and are no-ops (`expander.rs:443-447`).
- Catcodes are per-token data (`TokenKind::Char(char, Cat)`), not a mutable table. There is no `\catcode` primitive anywhere in `crates/lrs-tex`; macro bodies retain the catcodes captured at lex time.
- Control words swallow trailing whitespace; blank lines become `\par` (`lexer.rs:87-116,207-217,296-320`).
- `verbatim`, `verbatim*`, `lstlisting` and `\verb` are captured raw by the lexer (`lexer.rs:283-290,342-441`), producing `TokenKind::Verbatim`.
- `TokenKind` has only `Char(char, Cat)`, `Control(Rc<str>)` (no leading backslash), `Verbatim(Rc<str>)` (`token.rs:20-26`). `Token` adds `line: u32`; equality/hash ignore the line (`token.rs:31-46`).

### 2.3 Macro storage and expansion loop

- `MacroDef { params: u8, default: Option<Vec<Token>>, body: Vec<Token>, scope: usize, global: bool }` (`expander.rs:9-15`). Stored in `HashMap<Rc<str>, MacroDef>` (`expander.rs:87`). Environments in `HashMap<Rc<str>, EnvDef>` (`:88`), theorems, flags, counters, lengths likewise.
- Input is a pull stream: `base: Vec<Token>`, LIFO `frames: Vec<Frame>`, and `pushback` (`expander.rs:83-86,199-229`). `Expander::next` (`:232-266`) loops: user macro > flag setter > `\noexpand` > primitive > return token. Style declarations are returned unexpanded (`:245-247`).
- `\def`/`\gdef` store raw bodies; parameters are undelimited `#1`..`#9` only (`expander.rs:1028-1088,943-972`). Delimited parameters are diagnosed and treated as undelimited (`:1073-1078`). `\newcommand` optional default applies to parameter 1 only (`:1149-1231`).
- `\edef`/`\xdef` are dispatched with `self.define(false, ...)` (`:275-277`), and `define` discards its `is_edef` argument (`:1029`); their bodies are therefore **not** expanded.
- `\expandafter` is partial: if the second token names a defined macro it expands that macro and re-inserts the first token under the expansion (`:479-515`); otherwise it queues `[second, first]`.
- `\csname` concatenates raw token characters/control names until `\endcsname` without expansion, then unreads a `Control` token (`:463-477`). `\the` only looks up a macro named `the<control sequence>` (`:398-414`), not `\the\countN`.
- `\let` copies a macro body or wraps one token in a 0-parameter macro (`:1102-1147`); there is no primitive-meaning/save-stack model.

### 2.4 Primitive status

Genuinely executed by `Expander::primitive` (`expander.rs:268-562`) plus `next`/conditionals:

| Area | Implemented in Rust |
|---|---|
| Definitions | `\def`, `\gdef`, `\let`, `\global`, `\long`/`\outer`/`\protected` (no-ops), `\newcommand`/`\renewcommand`/`\providecommand`/`\DeclareRobustCommand`, `\newenvironment`/`\renewenvironment`, `\newtheorem`, `\DeclareMathOperator`, `\newif` |
| Expansion | `\csname`, `\expandafter` (partial), `\noexpand`, `\string`, user macros, user environments |
| Conditionals | `\iftrue`, `\iffalse`, `\ifmmode` (hardcoded false/text branch, `:568-570`), `\ifdefined`, `\ifx`, `\ifnum`, `\ifdim`, `\ifodd`, `\if`, `\ifcsname`, `\ifcase`, `\unless`, `\newif` flags |
| Grouping | `\begingroup`/`\endgroup` (`:331-338`) |
| Counters/lengths | `\newcounter`, `\newcount` (alias), `\setcounter`, `\addtocounter`, `\stepcounter`, `\refstepcounter`, `\newlength`, `\setlength`, `\addtolength`, `\arabic`/`\roman`/`\Roman`/`\alph`/`\Alph`/`\fnsymbol` + `\@...` forms, `\value`, `\the` (limited) |
| Etoolbox | `\newtoggle`, `\toggletrue`, `\togglefalse`, `\iftoggle` |
| Misc | `\today`, `\documentclass` (records class/options), `\usepackage` (records names), `\begin`/`\end` for user-defined environments |

Recorded or swallowed: `\usepackage`/`\RequirePackage` never open files in the expander (`:424-435`); `\input`/`\include` reached at expansion time only warn (`:533-541`); `\makeatletter`, `\ExplSyntaxOn/Off`, `\protect`, `\ignorespaces`, `\unskip`, `\relax`, `\nobreak`, `\allowbreak`, `\raggedbottom`, `\flushbottom` are no-ops (`:443-447`); `\PassOptionsToPackage/Class` discards arguments (`:436-442`).

Not present in the front end: `\catcode`, count/dimen/skip/toks/box register arrays, `\countdef`, `\dimendef`, `\advance`/`\multiply`/`\divide`, `\setbox`/`\box`/`\vbox`/`\vtop`, `\halign`/`\valign`, `\number`, `\romannumeral`, `\meaning`/`\show`, `\message`/`\write`/`\read`/`\openout`, `\aftergroup`, `\afterassignment`, `\futurelet`, `\loop`/`\repeat`, `\parshape`, `\vadjust`, marks, insertions, `\output`, `\shipout`. `grep` over `crates/lrs-tex/src` finds none of these primitive names; `\hbox` is handled only as an inline box by the parser (`parser.rs:2562`), and `\penalty` is consumed as a no-op (`parser.rs:2047`).

### 2.5 Grouping/scoping

- `begin_scope` pushes macro/env name lists; `end_scope` removes non-global macros defined at that depth and all envs (`expander.rs:170-193`). There is no general save stack.
- `\global` only marks the next definition global (`expander.rs:99,270-273,1063-1069`).
- Counters (`Counters`, `expander.rs:33-37`), lengths (`:92`), flags, theorems and user environments are plain global `HashMap`s; brace/`\begingroup` scoping does not restore them.
- Parser opens an expander scope for `{...}` groups (`parser.rs:642-644,1468-1471`) and a few argument parses; `begin_environment` (`parser.rs:1204-1407`) does not open an expander scope. It does save/restore `align`, `next_indent`, `default_style` for non-top terms (`parser.rs:505-516`).

### 2.6 Registers

- Integer counters: `Counters { values: HashMap<String, i64>, resets: HashMap<String, Vec<String>> }` (`expander.rs:33-37`), pre-seeded with 20 named counters (`:42-74`).
- Dimensions: `lengths: HashMap<String, Length>` (`expander.rs:92`), defaults `parindent`, `parskip`, `baselineskip`, `textwidth`, `textheight`, `columnwidth`, `linewidth`, `oddsidemargin`, `topmargin` (`:143-155`). `Length` is `Pt|Em|Ex|Named|Factor` (`ast.rs:9-16`); named resolution is limited to textwidth/textheight/linewidth/columnwidth/parindent/baselineskip (`expander.rs:2005-2019`, `paragraph.rs:2987-3016`).
- No toks, box, skip, muskip or count register storage/allocation; no register numbers. `\newcount` and `\newlength` are name-based aliases (`expander.rs:339-364`).

### 2.7 How LaTeX is recognized; packages/classes

- LaTeX document semantics are **hardcoded in Rust**, not bootstrapped from `latex.ltx` (no `.ltx`/`.sty`/`.cls` exists in the repo).
- Parser dispatch: 279 string patterns in `handle_inline_command` (`parser.rs:1571`), 103 in `handle_block_command` (`:715`), 52 in `begin_environment` (`:1204`). Examples: `\section` -> `section_command` steps a counter and emits `Block::Heading` (`:1109-1177`); `\begin{figure}` -> `parse_float`; `\begin{tabular}` -> `parse_table`; `\begin{thebibliography}` -> `parse_bibliography`; `\begin{algorithmic}` -> `parse_algorithmic`.
- `symbols.rs` holds 773 string literals (645 unique) in static match tables for text symbols, math symbols/operators, accents, size declarations and block commands (`symbols.rs:12,123,147,215,558,598,622,639,679,696,733`).
- `\newcommand` bodies are interpreted by the expander, and `\newenvironment` bodies are expanded by `expand_user_environment_begin/end` (`expander.rs:1764-1840`). Built-in environments are parser match arms, and unknown environments are parsed as a group with a warning (`parser.rs:1394-1405`).
- `\usepackage` in `lrs-tex` only records names (`expander.rs:424-435`; parser no-op `parser.rs:726`). No TEXMF/kpsewhich lookup exists.
- `lrs-engine` reads real `.sty` files **only from the document's directory** in two independent text-scraping passes:
  - `inject_local_definitions` (`lib.rs:1949-2005`) reads `<name>.sty` for each `\usepackage`/`\RequirePackage`, then `extract_definitions` (`:1821-1947`) copies simple `\newcommand`/`\def`/`\newtheorem`/`\DeclareMathOperator` snippets into the source before `\begin{document}`. It rejects snippets containing `#`, self-reference, `\@`-internal names, or `\if`/`\expandafter`/`\csname`/`\let`/`\def`/`\catcode`/`\input`/... (`:1907-1937`).
  - `apply_local_styles` (`lib.rs:2146-2238`) re-reads the same local `.sty` files and scrapes `\geometry`, `\setlength`, `\addtolength`, font sizes, display skips, section/caption/abstract/maketitle styles, bib style, colors, `\sloppy`, `\twocolumn`, page style.
- `.cls` files are never opened. Class behavior is a Rust match on the class-name string in `layout_config_for` (`lib.rs:1447-1646`) plus class-name branches in `compile_source` (`:92-461`).

## 3. Front-end/layout interface

`Document` (`ast.rs:568-577`) is the sole front-end output consumed by layout: `blocks: Vec<Block>`, `meta: Metadata`, `footnotes: Vec<Footnote>`, `labels`, `citations`, `line_count`. `DocumentLayouter::layout(&Document)` returns `LayoutResult { pages, anchors, headings, page/media sizes, margins }` (`layout.rs:385-398`).

- `Block` (27 variants, `ast.rs:419-505`): `Paragraph, Heading, DisplayMath, List, Quote, Abstract, Aligned, Table, TableGroup, Verbatim, Theorem, Figure, Title, Cover, TableOfContents, Anchor, Bibliography, Rule, VSpace, PageBreak, SetColumns, PageNumbering, IncludePdf, Picture, Subfigure, MiniPage, Row`.
- `Inline` (31 variants, `ast.rs:136-234`): `Text, Math, Space, StretchSpace, Kern, VSpace, ItalicCorrection, Penalty, Nbsp, HFill, PageNumber, LineBreak, ColumnBreak, RowBreak, Rule, Image, Footnote, FootnoteMarkless, Ref, Link, Anchor, Superscript, Subscript, HBox, Framed, ColorBox, Picture, Rotated, Raised, BreakOpportunity, Scaled`.
- `MathNode` (23 variants, `ast.rs:690-780`): `Symbol, Text, TextStyled, Row, Class, Boxed, Frac, Sqrt, Script, Delim, ScaledDelim, BigOp, Op, Accent, UnderOver, Matrix, Style, Styled, Space, Rule, Phantom, Not, Raise`.
- `Paragraph { id, inlines, align, indent, break_before, left, line }` (`ast.rs:245-256`). `id` is a content hash with an occurrence counter (`assign_ids`, `ast.rs:857-909`).
- `ParseOptions` (`parser.rs:18-38`) carries base size, text width/height, margins, bib-label flags, per-class size overrides, `single_column`.

## 4. lrs-layout

### 4.1 Fonts and shaping

- Both metric sources are used and bundled: 150 TFM files (`assets/fonts/tfm`), 105 PFB + 105 AFM (`assets/fonts/type1`, `afm`) and Latin Modern/DejaVu TrueType faces (`assets/fonts`). `Tfm` stores widths/heights/depths/italics, ligatures, kerns, fontdimens, next-larger and extension recipes (`tfm.rs:12-49,52-...`).
- Text shaping first tries `shape_tfm`, which implements TFM widths, the ligature/kern program, `\accent` composition and OT1/T1 encodings (`font.rs:2767-3049`); it falls back to `rustybuzz` shaping (`font.rs:3053-3133`). Word/fragment runs are cached by `(FontId, size_bits, text)` (`font.rs:921,3053-3068`).
- Font families are selected by `MetricsFamily` and NFSS size ranges (`font.rs:2710-2765`). The document layouter derives `\parindent` from the TFM quad (`layout.rs:589-602`); elsewhere `em` resolves to the nominal font size (`paragraph.rs:2996`, `expander.rs:2035`).
- Math faces are Type1 LM Math (lmmi/lmsy/lmex/lmmib) or CM (cmmi/cmsy/cmex/cmmib), with TFM widths and `\fontdimen` values (`font.rs:2222-2366,1926-1977`). OpenType MATH constants are parsed into `FontData.math: Option<MathConstants>` (`font.rs:33,533,659-706`) but no layout code reads the fields; the only use of `face.math` is a check that a face is non-text for microtype expansion (`paragraph.rs:2356`). Delimiter growth uses TFM `next_larger`/`ext_recipe` and `\delimiterfactor`-style sizing (`mathlayout.rs:1495-1560,1368-1452`).

### 4.2 Paragraphs and line breaking

- `ParagraphLayouter` builds a local hlist `Node::{Box(HBox), Glue{width,stretch,shrink}, Penalty{value,flagged,hyphen,kern}, ForcedBreak, Anchor}` (`paragraph.rs:109-126`) from `Inline` values.
- Line breaking is a Knuth-Plass dynamic program: active nodes keyed by `(position, fitness)`, badness `100*|ratio|^3`, demerits `(10+badness)^2` plus penalty squares, flagged-double-hyphen +10000, fitness-class jump +10000, final-hyphen +5000 (`paragraph.rs:1840-2133`, formulas at `:2043-2100`). Four fitness classes; bold math etc.
- Passes: hardcoded `\pretolerance=100` without hyphenation, then configured tolerance with hyphenation, then tolerance >= 10000 with emergency stretch (`paragraph.rs:1901-1919`); a greedy fallback is tried before the last pass (`:2138-2158`).
- `\tolerance`/`\pretolerance`/`\hyphenpenalty`/`\adjdemerits`/... assignments in the document are parsed then discarded (`parser.rs:2239-2270`); the configured tolerance is `LayoutConfig::paragraph_tolerance` (default 200, `layout.rs:52,271`) and only `\sloppy` changes it to 9999 plus emergency stretch in the engine (`lib.rs:2223-2236`). Demerit constants are literal numbers, not TeX parameters.
- Hyphenation is Liang with the bundled US-English patterns, left/right minima 2/3, exceptions, and a per-word cache (`hyphen.rs:5,24-30,33-76,163-185`). No other language or document `\hyphenation` support (parser swallows `\hyphenation`, `parser.rs:2119-2122`).

### 4.3 Math layout

- Math is recursively laid out in TeX style: atom classes, `make_ord` kern/italic corrections, TeX's math spacing table and mu glue, four styles with fixed script sizes, fraction/sqrt/script/op-limit/delimiter/accent/matrix builders (`mathlayout.rs:246-...`, `:992,1104,1168,1298,1368,1628,1895`). Spacing uses `mathsy`/`mathex` TFM fontdimens (`:190-204,318-335`).
- Output is an `HB` hlist with glyph runs, rules, images, lines, rotated groups, link boxes, anchors (`display.rs:14-75,210-220`). `HB` also records outer math glue slots for justification (`display.rs:215-219`).

### 4.4 Page builder, floats, box model

- Vertical material is `VNode::{Box(VBox), Glue{height,stretch,shrink}, Penalty{value}, PageBreak{clear}, Float, HereFloat, Span, WideFloat, FullPage, SetColumns}` (`layout.rs:421-452`). `VBox` is width/height/depth/items/footnotes/content hash only (`:520-528`). There is no TeX `vlist` type carrying kerns/penalties inside a box, and no generic box/glue/penalty API exposed to the front end.
- The page builder is greedy first-fit with the last legal breakpoint before overflow (`layout.rs:4560`, loop `:4942-5139`). A comment names it "our greedy builder" (`:1237-1239`). Penalties permit a break when `value < 10000` (`:5015-5019`); there is no page badness, page goal, insertion or output-routine model.
- Floats: one queue per float type (`kind 'f'/'t'`), document-order `order`, `\topfraction` default 0.7 (`layout.rs:468-477,4737-4744`), placement letter from `float_placement` (`:6376-6391`). `[h]` floats may be scaled to 98% text height if factor >= 0.55 (`:2795-2806`); deferred floats are not shrunk (`:4545-4546`). Wide floats occupy a full-width area; two-column pages have per-column top-float areas (`:4735-4845`). Final two-column pages are balanced greedily (`balance_split`, `:6295-6314`).
- Footnotes are collected per column and their heights subtracted from the page (`:4948-4957`, `:5207-5211`); full-width `Span` material (title/abstract/TOC) is placed above columns (`:4657-4665`).

## 5. lrs-pdf

- Consumes `LayoutResult` pages (`Page { items: Arc<[Item]>, ... }`), `FontBook`, `ImageStore`, metadata and options (`writer.rs:109-127`). It also imports image XObjects and PDF form XObjects (`:1496-1600`), emits URI link annotations (`:207-218`), outlines/bookmarks, page labels, Info dictionary and a conventional xref.
- TrueType faces are subsetted with glyph ids unchanged (`subset.rs:1-15`) and embedded as `/Subtype /CIDFontType2`, `/CIDToGIDMap /Identity`, descendant of a `/Type0` font with `/Encoding /Identity-H`, plus `/W` widths and `/ToUnicode` (`writer.rs:655-690,959-992`).
- Type1 faces (LM/CM text and math, plus URW Times/Nimbus when selected) are embedded as `/Subtype /Type1` with `/FontFile`, `/Widths`, `/Encoding << /Differences ... >>` and `/ToUnicode` (`writer.rs:904-925`; `type1.rs:429-440`).
- `PdfCache` keys: page content streams by `Page.hash` (`writer.rs:86-93,183-203`); TrueType font programs by `(FontId, hash of used gids)` (`:608-635`); Type1 by `(FontId, hash(used T1 codes, font size))` (`:600-604,828-866`); images by `ImageId` (`:1567`).

## 6. lrs-engine caching

`Engine` holds `FontBook`, `Hyphenator`, `LayoutCache`, `ImageStore`, `PdfCache` across compiles (`lib.rs:32-39`). Layout memo in `LayoutCache` (`cache.rs:12-19`):

| Entry | Key |
|---|---|
| Paragraph layout | `Paragraph.id` (content hash), width, indent, align, base size, baselineskip, tolerance, document context hash (`layout.rs:6996-7018`) |
| Display math | `DisplayMath.id` (hash of rows+env), column width, context hash (`layout.rs:7020-7032`) |
| Block vertical material | block kind + content id/hash, width, x, align, context hash, heading index (`layout.rs:6959-6994`) |
| Page display list | page number + hashes of column node ranges, floats, spans, wide boxes (`layout.rs:6163-...`) |

Context hash = labels, citations, anchors, TOC entries, title/author/date, footnotes, image-store fingerprint (`lib.rs:1235-1270`; `image.rs:181-189`). Page/math/TOC references trigger up to four extra layout passes (`lib.rs:548-606`). Font shape/metric caches live in `FontBook` (`font.rs:921,554-555,542`); hyphen cache in `Hyphenator` (`hyphen.rs:27`).

## 7. Class/paper-specific calibration code

| Location | Amount / examples |
|---|---|
| `crates/lrs-engine/src/lib.rs` | 3,508 lines. `layout_config_for` (`:1447-1646`, 200 lines) hardcodes article/elsarticle geometry and 10/11/12pt blocks. Class/package branches `:92-461` contain e.g. elsarticle 3p/5p/1p text sizes (`:93-114`), CVPR +5.987 title tail and heading period (`:251-275`), nips_2017 title/abstract offsets (`:277-304`), NIPS14 two-rule title block and footnotes (`:305-364`), 2.09 article offsets in scaled points (`:432-461`). Counts in this file: 29 `expanded_source.contains(...)`, 48 `source.contains(...)`, 83 explicit `cfg.<field> = Some(...)` overrides; class-name occurrences: nips 35, elsarticle 24, acl 14, naacl 11, cvpr 9, iclr 6, atlas 4. |
| `crates/lrs-engine/src/lib.rs` text scrapers | ~1,850 lines between `:1648-3508`: `apply_setlength` `:1657`, `inject_local_definitions` `:1949`, `apply_display_skips` `:2010`, `apply_hyperref_colors` `:2093`, `apply_local_styles` `:2146`, `apply_size_overrides` `:2267`, `apply_notice_style` `:2318`, `apply_bibliography_style` `:2350`, `apply_caption_style` `:2480`, `apply_section_styles` `:2538`, `apply_font_sizes` `:2627`, `apply_float_fractions` `:2710`, `apply_abstract_style` `:2728`, `apply_maketitle_sizes` `:2931`, `apply_latex209_margins` `:3066`, `apply_addtolength` `:3117`, `apply_length_assignments` `:3233`, `apply_geometry` `:3309`. |
| `crates/lrs-layout/src/layout.rs` | 7,032 lines, 119-field `LayoutConfig` (`:21-212`) mostly class-calibration knobs (`heading_*_extra`, `title_lead`, `footnote_bottom`, `caption_*`, `abstract_*`, `style_skips`, `legacy209`, ...). 442 `self.cfg.` reads; direct class checks at `:674` (`elsarticle` wide front matter) and `:1303`; hardcoded float overhead 8.7pt (`:508,4768,4836,4899,5700`), 0.7 top fraction (`:4744`), 0.98/0.55 scaling (`:2799-2803`). |
| `crates/lrs-tex/src/parser.rs` | 5,046 lines; 279 inline + 103 block + 52 environment hardcoded patterns; paper-class command names (`aclfinalcopy`, `cvprfinalcopy`, `iclrfinalcopy`, `nipsfinalcopy`, `PreprintCover*`) at `:2162,2202,2311-2369`; elsarticle `frontmatter` special case `:1336-1342`; default-date suppression `:225`. |
| `crates/lrs-tex/src/ast.rs`, `crates/lrs-layout/src/paragraph.rs`, `mathlayout.rs` | Class/paper comments and constants: CERN `Cover` block (`ast.rs:443`), NIPS/ICLR `\And`/`\AND` inline breaks (`ast.rs:164-166`), spaced citation `\newblock` 0.330em (`parser.rs:1685-1690`), 8.7pt/0.75/0.55/0.787/0.98 constants. |

## 8. Tests

| Location | Tests | Kind |
|---|---:|---|
| `crates/lrs-tex/src/{lexer,expander,math,parser,bib}.rs` | 16 | unit tests inline |
| `crates/lrs-tex/tests/inputs.rs` | 4 | integration |
| `crates/lrs-tex/tests/parse.rs` | 5 | integration |
| `crates/lrs-layout/src/{hyphen,tfm}.rs` | 2 | unit |
| `crates/lrs-layout/tests/layout.rs` | 3 | integration (paragraph/math break) |
| `crates/lrs-pdf/src/subset.rs` | 1 | unit |
| `crates/lrs-engine/tests/compile.rs` | 15 | end-to-end PDF/cache/float/reference tests |
| **Total** | **46** | |

Run: `cargo test --workspace`. Observed on this checkout: **46 passed, 0 failed, 0 ignored**; `/usr/bin/time` wall **45.13 s** (test execution itself ~2.1 s; the rest is build/link). The repo's `.cargo/config.toml` sets `CC=scripts/cc.sh`, which needs `.tools/zig/zig` or a system `cc`; this worktree had neither, so the run used a temporary `CC`/linker shim pointing at the adjacent repo's Zig toolchain. No test targets exist outside `crates/`.
