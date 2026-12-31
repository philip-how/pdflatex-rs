//! `pdflatex-rs`: a faithful TeX82 + e-TeX interpreter.
//!
//! This crate is the foundation of the new engine.  It ports the semantics of
//! `tex.web` (and `etex.ch`) section by section; the section numbers in the
//! comments refer to the WEB source.  The representation is deliberately
//! plain data (vecs, integers, handles) so that the whole interpreter state
//! can be serialized into a format file later.

pub mod align;
pub mod arith;
pub mod assign;
mod checkpoint;
pub mod cmd;
pub mod cond;
pub mod dispatch;
pub mod dump;
pub mod eqtb;
pub mod error;
pub mod expand;
pub mod expr;
pub mod font_expand;
pub mod fonts;
pub mod host;
pub mod hyph;
pub mod ids;
pub mod input;
pub mod io;
pub mod list_primitives;
pub mod mathmode;
pub mod nodes;
pub mod page;
pub mod paragraph;
pub mod pdf;
pub mod pdfext;
pub mod pdfregex;
pub mod pdfstate;
pub mod pdfutil;
pub mod print;
pub mod registry;
pub mod scan;
mod session;
pub mod shellescape;
pub mod snapshot;
pub mod token;
pub mod tounicode;
pub mod tracing;

#[cfg(test)]
#[path = "../tests/support/format_path.rs"]
mod test_format_path;

use cmd::*;
use eqtb::*;
use host::Host;
use ids::*;
use serde::{Deserialize, Serialize};
use token::*;

// §54: selectors.
pub const NO_PRINT: u8 = 16;
pub const TERM_ONLY: u8 = 17;
pub const LOG_ONLY: u8 = 18;
pub const TERM_AND_LOG: u8 = 19;
pub const PSEUDO: u8 = 20;
pub const NEW_STRING: u8 = 21;

// §1275: state of one `\read` stream.
pub const READ_NORMAL: u8 = 0;
pub const READ_JUST_OPEN: u8 = 1;
pub const READ_CLOSED: u8 = 2;

// §301: scanner status.
pub const NORMAL: u8 = 0;
pub const SKIPPING: u8 = 1;
pub const DEFINING: u8 = 2;
pub const MATCHING: u8 = 3;
pub const ALIGNING: u8 = 4;
pub const ABSORBING: u8 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum LexState {
    MidLine,
    SkipBlanks,
    NewLine,
    TokenList,
}

#[derive(Clone, Copy, Debug)]
pub enum InputName {
    Terminal,
    Macro(CsId),
    File(u32),
    /// A line read by `\read` from stream 0..=16 (`etex.ch` name 1..17).
    Read(u8),
    /// A pseudo file created by `\scantokens`; `true` is name 19 (traced).
    Pseudo(bool),
}

/// One macro argument's half-open token span inside [`State::param_tokens`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ParamSpan {
    pub start: u32,
    pub end: u32,
}

impl ParamSpan {
    #[inline]
    pub fn len(self) -> usize {
        (self.end - self.start) as usize
    }

    #[inline]
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// Runtime token storage for one [`InputState`] level.
///
/// Format capture converts every variant back to a [`TokenList`] so the
/// persisted format schema is unchanged.
#[derive(Clone, Debug)]
pub enum TokenSource {
    /// Non-token-list input (file, terminal, `\read`, pseudo-file).
    None,
    /// Shared immutable token list (macro body, templates, `\the`, etc.).
    List(TokenList),
    /// §325 single inline backed-up token (no heap allocation).
    BackedUp(Token),
    /// §369 inline `\noexpand` pair `[FROZEN_DONT_EXPAND, cs]` (no heap allocation).
    DontExpand(Token),
    /// Runtime slice `start..end` inside [`State::param_tokens`].
    Param { start: u32, end: u32 },
}

/// Compact discriminator for [`InputState`]'s active token source.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum SourceKind {
    None = 0,
    List = 1,
    BackedUp = 2,
    DontExpand = 3,
    Param = 4,
}

#[derive(Clone, Debug)]
pub struct InputState {
    /// Shared immutable token list when `source_kind == SourceKind::List`
    /// (`None` for all other sources; niche-optimized to 16 bytes).
    pub list: Option<TokenList>,
    /// Buffer start for file levels, or `param_tokens` start offset for `Param`.
    pub start: usize,
    pub loc: usize,
    pub limit: usize,
    pub name: InputName,
    /// `param_tokens` end offset for `Param`, or raw `Token` word for
    /// `BackedUp` / `DontExpand`.
    pub aux: u32,
    /// File index (`in_open`) for file levels; token-list type otherwise.
    pub index: u32,
    pub line: i32,
    pub state: LexState,
    pub source_kind: SourceKind,
    /// `etex.ch` §24.362: `\everyeof` has been inserted for this level.
    pub eof_seen: bool,
    /// True iff `line` is guaranteed to match the topmost `InputName::File(_)`
    /// level on `input_stack`, allowing `Vm::current_line` to return in O(1).
    pub(crate) file_line_inherited: bool,
}

#[cfg(target_pointer_width = "64")]
const _: () = assert!(std::mem::size_of::<InputState>() == 64);
const _: () = assert!(std::mem::size_of::<InputState>() <= 64);

impl InputState {
    /// Construct a file/terminal/non-token-list input frame.
    #[inline]
    pub fn new_file(
        state: LexState,
        index: u32,
        start: usize,
        loc: usize,
        limit: usize,
        name: InputName,
        line: i32,
        eof_seen: bool,
    ) -> Self {
        Self {
            list: None,
            start,
            loc,
            limit,
            name,
            aux: 0,
            index,
            line,
            state,
            source_kind: SourceKind::None,
            eof_seen,
            file_line_inherited: matches!(name, InputName::File(_)),
        }
    }

    /// Replace the runtime token source of this level.
    #[inline]
    pub fn set_source(&mut self, source: TokenSource) {
        match source {
            TokenSource::None => {
                self.list = None;
                self.aux = 0;
                self.source_kind = SourceKind::None;
            }
            TokenSource::List(list) => {
                self.list = Some(list);
                self.aux = 0;
                self.source_kind = SourceKind::List;
            }
            TokenSource::BackedUp(tok) => {
                self.list = None;
                self.aux = tok.raw();
                self.source_kind = SourceKind::BackedUp;
            }
            TokenSource::DontExpand(tok) => {
                self.list = None;
                self.aux = tok.raw();
                self.source_kind = SourceKind::DontExpand;
            }
            TokenSource::Param { start, end } => {
                self.list = None;
                self.start = start as usize;
                self.aux = end;
                self.source_kind = SourceKind::Param;
            }
        }
    }

    /// View this level's active token source as a [`TokenSource`].
    #[inline]
    pub fn source(&self) -> TokenSource {
        match self.source_kind {
            SourceKind::None => TokenSource::None,
            SourceKind::List => TokenSource::List(self.list.clone().unwrap_or_default()),
            SourceKind::BackedUp => TokenSource::BackedUp(Token::from_raw(self.aux)),
            SourceKind::DontExpand => TokenSource::DontExpand(Token::from_raw(self.aux)),
            SourceKind::Param => TokenSource::Param {
                start: u32::try_from(self.start).expect("parameter start exceeds u32::MAX"),
                end: self.aux,
            },
        }
    }

    /// True when this level stores a single inline backed-up token.
    #[inline(always)]
    pub fn is_backed_up_token(&self) -> bool {
        self.source_kind == SourceKind::BackedUp
    }

    /// The inline backed-up token, if this level stores one.
    #[inline(always)]
    pub fn backed_up_token(&self) -> Option<Token> {
        (self.source_kind == SourceKind::BackedUp).then(|| Token::from_raw(self.aux))
    }

    /// Number of tokens available at this level.
    #[inline(always)]
    pub fn token_list_len(&self) -> usize {
        if let Some(list) = &self.list {
            return list.len();
        }
        match self.source_kind {
            SourceKind::Param => (self.aux as usize).saturating_sub(self.start),
            SourceKind::BackedUp => 1,
            SourceKind::DontExpand => 2,
            _ => 0,
        }
    }

    /// Token `i` of this level when backed by a list or inline token.
    #[inline]
    pub fn token_list_get(&self, i: usize) -> Option<Token> {
        if let Some(list) = &self.list {
            return list.get(i).copied();
        }
        match self.source_kind {
            SourceKind::BackedUp if i == 0 => Some(Token::from_raw(self.aux)),
            SourceKind::DontExpand => match i {
                0 => Some(Token::cs(CsId(crate::eqtb::FROZEN_DONT_EXPAND as u32))),
                1 => Some(Token::from_raw(self.aux)),
                _ => None,
            },
            _ => None,
        }
    }

    /// Token `i` of this level, including runtime parameter spans.
    #[inline]
    pub fn token_at(&self, i: usize, param_tokens: &[Token]) -> Option<Token> {
        if let Some(list) = &self.list {
            return list.get(i).copied();
        }
        match self.source_kind {
            SourceKind::BackedUp if i == 0 => Some(Token::from_raw(self.aux)),
            SourceKind::DontExpand => match i {
                0 => Some(Token::cs(CsId(crate::eqtb::FROZEN_DONT_EXPAND as u32))),
                1 => Some(Token::from_raw(self.aux)),
                _ => None,
            },
            SourceKind::Param => {
                let idx = self.start + i;
                (idx < self.aux as usize)
                    .then(|| param_tokens.get(idx).copied())
                    .flatten()
            }
            _ => None,
        }
    }
}

#[inline]
pub(crate) fn file_lines_from_parts<'a>(
    files: &'a [FileData],
    shared: Option<&'a [std::sync::Arc<[Vec<u8>]>]>,
    fid: usize,
) -> &'a [Vec<u8>] {
    let owned = files[fid].lines.as_slice();
    if fid > 0 && owned.is_empty() {
        if let Some(lines) = shared.and_then(|slots| slots.get(fid - 1)) {
            return lines;
        }
    }
    owned
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct FileData {
    pub name: String,
    pub display: String,
    pub lines: Vec<Vec<u8>>,
    pub next: usize,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct FileName {
    pub area: String,
    pub name: String,
    pub ext: String,
}

impl FileName {
    pub fn full(&self) -> String {
        format!("{}{}{}", self.area, self.name, self.ext)
    }
}

pub struct State {
    pub eqtb: Eqtb,
    /// §125: the node arena (all lists and boxes).
    pub nodes: crate::nodes::NodeArena,
    /// §211-219: saved semantic-nest levels and the current one.
    pub nest: Vec<crate::nodes::SemanticNest>,
    pub cur_list: crate::nodes::SemanticNest,
    /// Box specifications stacked by `scan_spec` (§645).
    pub box_specs: Vec<(u8, i32)>,
    /// Box contexts waiting for their closing brace.
    pub box_contexts: Vec<crate::nodes::BoxContext>,
    /// §174: depth/breadth limits and the current display prefix.
    pub depth_threshold: i32,
    pub breadth_max: i32,
    pub display_prefix: Vec<u8>,
    pub font_in_short_display: FontId,
    /// §552-575: internal fonts, indexed by `FontId`; slot 0 is `\nullfont`.
    pub fonts: Vec<crate::fonts::FontInfo>,
    /// Persistent `font_info` parameter blocks named by each font's
    /// `param_base[f]`.  Unlike the runtime `pdf_font_blink`/`auto_expand`
    /// arrays, this identity is dumped by `store_fmt_file`
    /// (`pdftex.web:33127`): real TFMs own one table each and automatically
    /// expanded fonts share their base's table.
    pub font_param_tables: Vec<crate::fonts::FontParamTable>,
    /// §922-966: patterns, packed trie, exception dictionary and `cur_lang`.
    pub hyph: crate::hyph::HyphState,
    /// Active macro parameter spans into `param_tokens` (strictly LIFO with
    /// active `MACRO` input levels).
    pub param_stack: Vec<ParamSpan>,
    /// Flat runtime token buffer backing `param_stack` and `TokenSource::Param`.
    pub param_tokens: Vec<Token>,
    /// While `macro_call` scans arguments directly into `param_tokens`, pins
    /// the slice at or above this index so popping exhausted parent macro frames
    /// defers truncation into `param_reclaim_to` instead of overwriting live
    /// argument tokens. `usize::MAX` outside active argument scanning.
    pub(crate) param_tokens_pin: usize,
    /// Lowest `param_tokens` offset released by popped parent macro frames
    /// during an active `macro_call` argument scan.
    pub(crate) param_reclaim_to: usize,
    /// §510: condition stack and its per-file bookkeeping.
    pub cond: crate::cond::CondStack,
    /// The mode last shown by `show_cur_cmd_chr` (§510).
    pub shown_mode: i32,
    /// pdfTeX `is_in_csname`, used by `\ifincsname`.
    pub is_in_csname: bool,
    /// pdfTeX random-number and timer state.
    pub pdf: crate::pdfstate::PdfState,
    /// pdfTeX's persistent `obj_tab`/`pdf_mem` raw-object state.  Page, font
    /// and emitted bodies are runtime-only; format capture keeps the typed
    /// expanded raw-definition token lists and object-number sequence
    /// (schema 27).
    pub pdf_objects: crate::pdf::object::ObjectStore,
    /// pdfTeX's persistent `image_array` (`dumpimagemeta`): source filename,
    /// detected type and the dumped metadata/counters.  Runtime file bytes
    /// live in `pdf_image_data`, never in this table.
    pub pdf_images: crate::pdf::image::ImageStore,
    /// Runtime PNG/JPEG bytes opened by `\pdfximage` (or reopened by format
    /// load, as `undumpimagemeta` does).  Dropped after the image object is
    /// written and always cleared on load/reload.
    pub(crate) pdf_image_data: std::collections::HashMap<usize, Vec<u8>>,
    /// Runtime `PdfDocument*` list and released-document pointer for included
    /// PDFs, keyed by the exact source filename bytes.  It owns the opened
    /// `lopdf` document and the source-object -> destination-object identity
    /// map shared by the inclusions that are active together (`InObj`).
    /// Never serialized; load reopens the dumped image rows and starts with
    /// the same occurrence counts and empty maps as `undumpimagemeta`.
    pub(crate) pdf_imports: crate::pdf::import::SourceCache,

    // §301-310: input stacks.
    pub input_stack: Vec<InputState>,
    pub buffer: Vec<u8>,
    pub first: usize,
    pub in_open: usize,
    pub files: Vec<FileData>,
    /// Frozen immutable line banks for non-main `FileData` records (`fid >= 1`)
    /// captured by `SessionSnapshot`.  Slot `fid - 1` holds the read-only lines
    /// for `files[fid]` while `files[fid].lines` is emptied, so snapshot clones
    /// share captured package/class/aux line banks in O(1).  `files[0]` always
    /// stays inline, and ordinary runs, `.lfmt` dumps and `FormatState` capsules
    /// leave this `None`.
    pub(crate) shared_file_lines: Option<std::sync::Arc<[std::sync::Arc<[Vec<u8>]>]>>,
    /// Pseudo files created by `\scantokens` (`etex.ch` §24.358).  Top of
    /// stack last; each entry is a list of lines.
    pub pseudo_files: Vec<Vec<Vec<u8>>>,
    /// §1275: state of the 17 `\read` streams (0/1/2 = normal/just_open/closed).
    pub read_open: [u8; 17],
    pub open_parens: usize,
    pub force_eof: bool,
    pub par_loc: CsId,
    pub temp_head: Vec<Token>,
    pub pstack: Vec<Vec<Token>>,
    /// The result of the most recent scanner (`tex.web` §413).
    pub cur_val: crate::scan::ScannedValue,
    pub cur_order: u8,
    pub radix: u8,
    pub align_state: i32,
    /// §768: saved and current alignment state.  `preamble` is the first
    /// tabskip glue; `cur_align` names an alignrecord and `cur_loop` the
    /// tabskip glue whose following templates are copied by a periodic
    /// preamble.  `cur_head`/`cur_tail` collect cell-level adjustments.
    pub align_stack: Vec<crate::align::AlignStackLevel>,
    pub preamble: Option<NodeId>,
    pub cur_align: Option<NodeId>,
    pub cur_span: Option<NodeId>,
    pub cur_loop: Option<NodeId>,
    pub cur_head: Option<NodeId>,
    pub cur_tail: Option<NodeId>,
    pub scanner_status: u8,
    pub warning_index: CsId,
    pub long_state: u16,
    pub name_in_progress: bool,

    // §297: current token.
    pub cur_cmd: u16,
    pub cur_chr: i32,
    pub cur_cs: CsId,
    pub cur_tok: Token,

    // §211: semantic mode.  Only vertical mode is used before typesetting.
    pub mode: i32,

    // §71: error handling.
    pub interaction: u8,
    pub history: u8,
    pub error_count: i32,
    pub help_line: [String; 6],
    pub help_ptr: usize,
    pub use_err_help: bool,
    pub long_help_seen: bool,
    pub deletions_allowed: bool,
    pub done: bool,
    pub fatal: bool,

    // §58: printing.
    pub selector: u8,
    pub old_setting: u8,
    pub term_offset: usize,
    pub file_offset: usize,
    pub tally: usize,
    pub max_print_line: usize,
    pub error_line: usize,
    pub half_error_line: usize,
    pub trick_buf: Vec<u8>,
    pub trick_count: usize,
    pub first_count: usize,
    pub string_buf: Vec<u8>,
    pub context_l: usize,
    pub log_name: String,
    pub log_opened: bool,
    pub job_name: String,
    /// §1300: ` (INITEX)` or ` (preloaded format=name yyyy.m.d)`.
    pub format_ident: String,
    pub first_input_line: Vec<u8>,
    pub etex: bool,
    pub startup_done: bool,

    // §283: \afterassignment.
    pub after_token: Option<Token>,

    /// §1030: page/output state (a skeleton only; typesetting comes later).
    pub dead_cycles: i32,
    pub total_pages: i32,
    pub output_active: bool,
    /// §649/§668: source line where a paragraph/alignment pack began; a
    /// negative value denotes an alignment.  Zero means "detected at line".
    pub pack_begin_line: i32,
    /// §649: adjustment collection is enabled (TeX's `adjust_tail<>null`)
    /// while the closing brace of an adjusted hbox calls `hpack`.
    pub adjust_active: bool,
    /// §649: adjustment list produced by that `hpack`.
    pub adjust_head: Option<NodeId>,
    pub adjust_tail: Option<NodeId>,
    /// §980-1028: current page and its contributions, plus the page
    /// builder's saved metrics.  At `nest[0]` (`cur_list` when no level is
    /// saved) the vertical list *is* TeX's contribution list; `page_head`/
    /// `page_tail` hold the current page, which `build_page` grows from it.
    pub page_head: Option<NodeId>,
    pub page_tail: Option<NodeId>,
    pub page_contents: u8,
    pub page_goal: i32,
    pub page_total: i32,
    pub page_depth: i32,
    pub page_stretch: [i32; 4],
    pub page_shrink: i32,
    pub page_max_depth: i32,
    pub best_page_break: Option<NodeId>,
    pub least_page_cost: i32,
    pub best_size: i32,
    /// §980: one record per insertion class on the current page, sorted by
    /// `subtype`.  TeX keeps these as four-word page-ins nodes; the typed
    /// representation is a vector with no sentinel.
    pub page_ins: Vec<crate::page::PageInsClass>,
    /// §980: held-over insertions (`link(hold_head)` in tex.web) that are
    /// waiting for the next page.
    pub hold_head: Option<NodeId>,
    pub hold_tail: Option<NodeId>,
    /// §980: marks in effect at the previous/current page break and the
    /// first mark on the current page.  `TokenList` is an `Rc` handle, so
    /// aliases stay aliases through a snapshot.
    pub top_mark: Option<TokenList>,
    pub first_mark: Option<TokenList>,
    pub bot_mark: Option<TokenList>,
    /// e-TeX §25.382/§45.1012: current marks for classes 1..=32767.  Class 0
    /// lives in `top_mark`/`first_mark`/`bot_mark`/`split_*` above.
    pub mark_classes: std::collections::BTreeMap<u16, crate::page::MarkClass>,
    /// §1057: insertion number of each open `\insert`/`\vadjust` group.
    pub insert_stack: Vec<u16>,

    // §220/§1296: values behind \lastpenalty, \lastkern, \lastskip,
    // \lastnodetype and \badness, and the \mag freeze (§618).
    pub last_penalty: i32,
    pub last_kern: i32,
    pub last_glue: Option<GlueSpec>,
    pub last_node_type: i32,
    pub last_badness: i32,
    pub insert_penalties: i32,
    pub mag_set: i32,
    /// §976: token lists found by the most recent `\vsplit` (first/last
    /// mark in the split-off box).  `None` is TeX's `null` token ref.
    pub split_first_mark: Option<TokenList>,
    pub split_bot_mark: Option<TokenList>,
}

/// The four pdfTeX file utilities whose results expose raw bytes or
/// metadata.  A typed enum is persisted in the loaded capsule instead of a
/// borrowed diagnostic string.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum RawFileUtility {
    Md5File,
    FileSize,
    FileModDate,
    FileDump,
}

impl RawFileUtility {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            RawFileUtility::Md5File => "pdfmdfivesum file",
            RawFileUtility::FileSize => "pdffilesize",
            RawFileUtility::FileModDate => "pdffilemoddate",
            RawFileUtility::FileDump => "pdffiledump",
        }
    }
}

/// The target identity actually observed by a utility, stamped when the
/// primitive executes.  A present target is the canonical path resolved at
/// observation time; it is never reconstructed later from an old spelling.
/// Paths are byte strings so a non-UTF-8 canonical target is preserved.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum RawFileTarget {
    Missing,
    Present(Vec<u8>),
}

/// Whether the original observation named the run's own main auxiliary.
///
/// The exemption belongs to the original request/target/ownership, not to
/// whatever the request happens to resolve to at capture.  `expected` is the
/// canonical auxiliary path when it existed, or the canonical parent joined
/// with the job's auxiliary file name when the probe saw a missing file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum RawFileRole {
    External,
    OwnedAux {
        expected: Vec<u8>,
    },
    /// A second file output owned by the two-output private profile.  It is
    /// produced only when the VM is created with that explicit policy; every
    /// older profile refuses the role rather than inheriting a path-only
    /// exemption.
    OwnedOut {
        expected: Vec<u8>,
    },
}

#[cfg(unix)]
pub(crate) fn observation_path_bytes(path: &std::path::Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(not(unix))]
pub(crate) fn observation_path_bytes(path: &std::path::Path) -> Vec<u8> {
    path.to_string_lossy().into_owned().into_bytes()
}

#[cfg(unix)]
pub(crate) fn observation_path(bytes: &[u8]) -> std::path::PathBuf {
    use std::os::unix::ffi::OsStringExt;
    std::path::PathBuf::from(std::ffi::OsString::from_vec(bytes.to_vec()))
}

#[cfg(not(unix))]
pub(crate) fn observation_path(bytes: &[u8]) -> std::path::PathBuf {
    std::path::PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
}

/// Stamp the original target and auxiliary ownership of a utility request at
/// the moment the primitive executes.  A missing request is recognized as the
/// job's own auxiliary only by its exact logical name plus canonical parent;
/// arbitrary missing names stay external even if they later alias the aux.
pub(crate) fn classify_raw_file_observation(
    job_name: &str,
    request: &str,
    path: Option<&std::path::Path>,
    track_second_output: bool,
) -> (RawFileTarget, RawFileRole) {
    let aux_name = format!("{job_name}.aux");
    let out_name = format!("{job_name}.out");
    let cwd = std::env::current_dir().ok();
    if let Some(path) = path {
        let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let owned = |name: &str| {
            cwd.as_ref()
                .and_then(|cwd| std::fs::canonicalize(cwd.join(name)).ok())
                .is_some_and(|target| target == canonical)
        };
        let bytes = observation_path_bytes(&canonical);
        let role = if owned(&aux_name) {
            RawFileRole::OwnedAux {
                expected: bytes.clone(),
            }
        } else if track_second_output && owned(&out_name) {
            RawFileRole::OwnedOut {
                expected: bytes.clone(),
            }
        } else {
            RawFileRole::External
        };
        return (RawFileTarget::Present(bytes), role);
    }

    let role = cwd
        .and_then(|cwd| {
            missing_owned_output_identity(&cwd, &aux_name, request)
                .map(|expected| RawFileRole::OwnedAux { expected })
                .or_else(|| {
                    track_second_output.then(|| {
                        missing_owned_output_identity(&cwd, &out_name, request)
                            .map(|expected| RawFileRole::OwnedOut { expected })
                    })?
                })
        })
        .unwrap_or(RawFileRole::External);
    (RawFileTarget::Missing, role)
}

fn missing_owned_output_identity(
    cwd: &std::path::Path,
    output_name: &str,
    request: &str,
) -> Option<Vec<u8>> {
    // Match `find_input`'s quote handling, then use only the request's
    // logical parent plus file name.  The file itself is missing; no symlink
    // or kpathsea resolution is allowed to create the identity later.
    let cleaned: String = request.chars().filter(|&c| c != '"').collect();
    let path = std::path::Path::new(&cleaned);
    if path.file_name().and_then(|name| name.to_str()) != Some(output_name) {
        return None;
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    let parent = std::fs::canonicalize(parent).ok()?;
    let cwd = std::fs::canonicalize(cwd).ok()?;
    (parent == cwd).then(|| observation_path_bytes(&parent.join(output_name)))
}

/// Receipt of a pdfTeX file utility that exposed raw bytes or metadata
/// already read from disk (`\pdfmdfivesum file`, `\pdffiledump`,
/// `\pdffilesize`, `\pdffilemoddate`).  The loaded checkpoint profile cannot
/// reconstruct these results from normalized input lines, so the receipt is
/// persisted in the capsule: capture re-observes it at the live boundary and
/// fresh resume re-observes it before restoring or appending anything.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RawFileObservation {
    /// Which utility produced the result.
    pub utility: RawFileUtility,
    /// Requested file name after the primitive's normal expansion.  This is
    /// the primitive's token-string spelling, not a path identity.
    pub request: String,
    /// Canonical target actually observed (or a missing result).
    pub target: RawFileTarget,
    /// Original ownership stamped at observation time.
    pub role: RawFileRole,
    /// `\pdffiledump` offset (zero for the other utilities).
    pub offset: usize,
    /// `\pdffiledump` length (zero for the other utilities).
    pub length: usize,
    /// Length and digest of the exact bytes the utility returned.
    pub result_len: usize,
    pub result_sha256: [u8; 32],
}

impl RawFileObservation {
    pub(crate) fn new(
        utility: RawFileUtility,
        request: &str,
        target: RawFileTarget,
        role: RawFileRole,
        offset: usize,
        length: usize,
        result: &[u8],
    ) -> Self {
        Self {
            utility,
            request: request.to_string(),
            target,
            role,
            offset,
            length,
            result_len: result.len(),
            result_sha256: crate::checkpoint::sha256(result),
        }
    }
}

/// Event-time role of a raw-file utility receipt relative to this run's own
/// main-auxiliary output.  The V8 profile must not inherit a later
/// path-only exemption: an observation made while the pass-1 auxiliary was
/// still input has to be validated against the bytes actually read, while an
/// observation made after `\openout` names this run's output and cannot be
/// certified from a durable prefix alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum RawFileObservationPhase {
    /// The request did not name the job's main auxiliary.
    NotAux,
    /// The auxiliary was still the pre-existing input file at this event.
    AuxInputBaseline,
    /// This run had already opened/truncated the auxiliary output.
    AuxOwnedOutput,
    /// The second owned output was still the pre-existing input at this event.
    SecondOutputInputBaseline,
    /// This run had already opened/truncated the second output.
    SecondOutputOwnedOutput,
}

/// Maximum exact raw bytes the V8 profile retains for one main-aux input
/// baseline.  Larger inputs set a sticky overflow refusal instead of growing
/// the capsule without bound.
pub(crate) const MAX_LOADED_AUX_INPUT_BYTES: usize = 1_048_576;
/// Bound on tracked input-read/output-open events retained per runtime.
pub(crate) const MAX_LOADED_INPUT_EVENTS: usize = 1024;

/// One main-auxiliary input read recorded at the ordinary `start_input` seam.
/// This is runtime-only evidence of the bytes this process actually read; it
/// is never reconstructed later from the (possibly truncated) disk file.
#[derive(Clone, Debug)]
pub(crate) struct LoadedInputRead {
    pub file_index: usize,
    pub display: String,
    pub canonical: std::path::PathBuf,
    pub len: u64,
    pub sha256: [u8; 32],
    pub modified: Option<i64>,
    pub bytes: Vec<u8>,
    pub seq: u64,
}

/// One successful `\openout`, recorded at the actual open event so the V8
/// profile can order the auxiliary input read before the same path became
/// this run's output.
#[derive(Clone, Debug)]
pub(crate) struct LoadedOutputOpen {
    pub stream: u8,
    pub canonical: Vec<u8>,
    pub seq: u64,
}

/// Checkpoint instrumentation policy selected when the VM is created.
///
/// Ordinary compilation must not pay for the crate-private loaded-checkpoint
/// profile: it neither canonicalises/hashes the loaded format nor records
/// raw-file utility receipts.  Only [`Vm::new_loaded_checkpoint_tracking`]
/// selects [`LoadedCheckpointTracking::Enabled`], and only before any format
/// load, job, executed prefix or observation.  There is deliberately no
/// method to change the policy on an existing VM.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoadedCheckpointTracking {
    /// Default for every ordinary VM.  `load_format` does not compute the
    /// optional checkpoint identity and file utilities do not classify,
    /// canonicalise, hash or deduplicate their observations.
    Disabled,
    /// Crate-private loaded-checkpoint profile.  The format identity and
    /// utility receipts required by a V6 capture are recorded from the first
    /// successful format load onward.
    Enabled,
    /// Crate-private two-output profile.  In addition to the loaded-format
    /// tracking above, it recognizes the job's second conventional output as
    /// an owned path and records its input reads.  Older profiles refuse the
    /// extra role instead of inheriting the exemption.
    TwoOutput,
}

/// The interpreter: serializable `State` plus the host services that must
/// never go into a format snapshot.
pub struct Vm {
    pub state: State,
    /// Command handlers, rebuilt from the owner modules after a format load.
    pub handlers: crate::registry::Handlers,
    pub host: Host,
    /// Provenance of the format actually read by the successful
    /// `load_format` call in this process.  The checkpoint profile binds its
    /// capsule to this identity instead of trusting a caller-supplied name.
    /// `None` is ambiguous on its own: a tracked VM can load a valid format
    /// through a non-UTF path and have no representable identity, exactly as
    /// an ordinary VM never records one.  Capture therefore checks
    /// `loaded_checkpoint_tracking` first and uses `loaded_format_loaded` to
    /// distinguish "never loaded" from "loaded without an identity".
    pub(crate) loaded_format: Option<crate::checkpoint::LoadedFormatIdentity>,
    /// Whether this VM has completed at least one successful `load_format`,
    /// independent of whether that format had a representable canonical
    /// identity.  Not serialized; a format load does not change it to false.
    pub(crate) loaded_format_loaded: bool,
    /// Explicit crate-private opt-in for loaded-checkpoint instrumentation.
    /// Set only by the constructor; a successful format load preserves it and
    /// resets the runtime receipt ledger.
    pub(crate) loaded_checkpoint_tracking: LoadedCheckpointTracking,
    /// `-ini`: \dump is enabled (§1300).
    pub ini: bool,
    /// web2c's process-wide `shellenabledp`/`restrictedshell` policy.  Like
    /// the C globals it is runtime-only: `store_fmt_file` does not dump it,
    /// so format load keeps the launch policy (`texmfmp.c:init_shell_escape`,
    /// `pdftex.web:pdf_shell_escape_code`).
    pub shell_escape: crate::shellescape::ShellEscapePolicy,
    /// Transient flag while scanning an e-TeX expression (not saved).
    pub(crate) expr_had_error: bool,
    /// pdftex.web §51: payload restored by `\pdfprimitive`, valid until the
    /// next token is read (prim_eqtb in the Pascal source).
    pub(crate) primitive_payload: Option<Payload>,
    /// `main_control`'s `reswitch` label: the current token is already
    /// fetched and the character loop stopped on it (not saved).
    pub(crate) reswitch: bool,
    /// `\noboundary` applies to the next character appended to the current
    /// horizontal list (`tex.web` §1038, not saved).
    pub(crate) cancel_boundary: bool,
    /// The discretionary node and brace stage being assembled by
    /// `build_discretionary` (`tex.web` §1109, not saved).
    pub(crate) disc_stack: Vec<(NodeId, u8)>,
    /// Nested `\eqno`/`\leqno` `saved(0)` values while their mlists are
    /// scanned (`tex.web` §1173).  Transient like `disc_stack`; it never
    /// spans a format checkpoint.
    pub(crate) eqno: Vec<u8>,
    /// Assignment-scanning interlock for accent/display preambles (not saved).
    pub(crate) set_box_allowed: bool,
    /// Tokens collected by the innermost `scan_toks` for `runaway`
    /// diagnostics (not saved; `tex.web` §311/§473).
    pub(crate) scan_toks_head: Vec<Token>,
    /// Inert scratch capacity returned by owning assignment scans.  Runtime
    /// only: never captured in `State`/`FormatState`, never read as tokens,
    /// cleared before reuse, and bounded by `SCAN_TOKS_SPARE_MAX_CAPACITY`.
    pub(crate) scan_toks_spare: Vec<Token>,
    /// Start offset of the currently-scanned macro argument in `param_tokens`
    /// (for `runaway()` reconstruction during `MATCHING`).
    pub(crate) param_scan_arg_start: usize,
    /// Omitted outer `{` token when scanning an undelimited braced macro
    /// argument directly into `param_tokens` (restored only by `runaway()`).
    pub(crate) param_scan_open_brace: Token,
    /// Runtime PDF output.  Object bytes, pages and configured fixed
    /// settings are never part of a format snapshot (design §4.2).
    pub(crate) pdf_doc: Option<crate::pdf::PdfDocument>,
    /// Strictly bounded queue of deferred non-copy PNG stream payloads waiting
    /// on `pdf_workers` for insertion into the session's `PdfResourceCache`
    /// once `finish_pdf` completes.  Runtime-only; never serialized or cloned.
    pub(crate) pending_png_cache: crate::pdf::font::PendingPngQueue,
    /// Runtime Type 1 faces/map, rebuilt after format load.  Never serialized.
    pub(crate) pdf_font_cache: crate::pdf::font::FontCache,
    /// pdfTeX `pdf_font_attr`/`pdf_font_nobuiltin_tounicode` C arrays
    /// (`pdftex.web:17216-17217`).  Not written by `store_fmt_file`; a loaded
    /// format starts with every slot empty/false.
    pub(crate) pdf_font_attrs: crate::pdf::font_attr::FontAttrStore,
    /// pdfTeX `pdf_font_*_base` bindings and their `pdf_mem` code blocks.
    /// The C arrays are runtime-only; `load_fmt_file` starts with every
    /// binding unset, so getters return 0/0/1000 even though `pdf_mem` was
    /// dumped.  Kept outside `State` for the same observable behaviour and
    /// so expanded-font aliasing can share one typed table later.
    pub(crate) font_codes: crate::fonts::FontCodeStore,
    /// pdfTeX `pdf_font_blink`/`elink`/`stretch`/`shrink`/`step`/
    /// `expand_ratio`/`auto_expand` C arrays.  Like the code bases they are
    /// not part of `FontInfo` serialization and `load_fmt_file` starts them
    /// empty (`pdftex.web:33088-33108`).
    pub(crate) font_expand: crate::font_expand::FontExpandStore,
    /// `pdf_font_type` and the `vf_*` arrays (`pdftex.web:17215`,
    /// `17985-17989`).  C globals that `store_fmt_file` does not dump, so a
    /// loaded format starts with every font `new` and no decoded packets.
    pub(crate) pdf_vf: crate::pdf::vf::VfStore,
    /// pdfTeX color stacks are C globals (`utils.c:1000-1280`): runtime-only,
    /// lazily initialized, and reset by format load.
    pub(crate) pdf_color: crate::pdf::color::ColorStacks,
    /// `\pdfmatch`/`\pdflastmatch` C globals (`utils.c:810-813`): the
    /// compiled handles and last searched string are process state, never
    /// format state.
    pub(crate) pdf_regex: crate::pdfregex::MatchState,
    /// `pos_stack`/`matrix_stack` for `\pdfsave`/`\pdfrestore`/
    /// `\pdfsetmatrix` (`utils.c:1276-1400`): runtime-only page state.
    pub(crate) pdf_graphics: crate::pdf::graphics::GraphicsState,
    /// Page-local annotation/link/destination lists and the running-link
    /// stack (`pdftex.web:36293-36295`, `:36498`): runtime-only.
    pub(crate) pdf_marks: crate::pdf::link::PdfMarks,
    /// `pdf_info_toks`/`pdf_catalog_toks`/`pdf_names_toks`/trailer globals and
    /// the outline list (`pdftex.web:36301-36315`).  pdfTeX dumps `obj_tab`
    /// and `pdf_mem` but not these pointers/lists; a loaded format starts a
    /// fresh document, so this is runtime-only.
    pub(crate) pdf_meta: crate::pdf::meta::PdfMetadata,
    /// Set by `finish_pdf_output` before `render_pdf_metadata` consumes
    /// `pdf_meta` when the completed document contains document-level PDF
    /// semantics unsafe for an already-exported one-page preview (e.g. late
    /// `\pdfcatalog{/OCProperties ...}` or late `\pdfpagesattr`).
    pub(crate) completed_preview_semantics_error: Option<String>,
    /// `pdf_last_annot`/`pdf_last_link` (`pdftex.web:34911-34924`): C globals,
    /// not format state.
    pub(crate) pdf_last_annot: i32,
    pub(crate) pdf_last_link: i32,
    /// `pdftex.web:36185`: true while a leader replica is being output.
    /// Deferred `\openout`/`\write`/`\closeout` are skipped in that state.
    /// Render-only and never serialized.
    pub(crate) doing_leaders: bool,
    /// C globals `pdf_last_x_pos`/`pdf_last_y_pos` (`pdftex.web:35184`):
    /// source coordinates of the last `\pdfsavepos` reached at shipout.
    /// Runtime-only, not format state; both start at zero.
    pub(crate) pdf_last_x_pos: i32,
    pub(crate) pdf_last_y_pos: i32,
    /// `pdf_retval` (`pdftex.web:9828`): global multi-purpose return value.
    /// Runtime-only, starts at zero and is reset by format load.
    pub(crate) pdf_retval: i32,
    /// Raw objects referenced by the page currently being traversed
    /// (`pdf_obj_list`).  Page-local runtime state; duplicates are allowed
    /// because pdfTeX's writer skips objects already written.
    pub(crate) pdf_pending_objects: Vec<i32>,
    /// `pdf_last_ximage_pages`/`pdf_last_ximage_colordepth`: C globals set by
    /// `scan_image`, not dumped by pdfTeX, so they start at zero after load.
    pub(crate) pdf_last_ximage_pages: i32,
    pub(crate) pdf_last_ximage_colordepth: i32,
    /// Source `warn_pdfpagebox` (`pdftex.web:34462`): runtime-only one-shot
    /// warning flag for the obsolete page-box primitives.
    pub(crate) pdf_warn_pagebox: bool,
    /// Shared transparent page-group object allocated by `read_png_info`
    /// (`transparent_page_group`), its pre-write state, and the current page
    /// `/Group` value (`pdf_page_group_val`, reset per shipout).
    pub(crate) pdf_transparent_page_group: Option<crate::pdf::PdfObjId>,
    pub(crate) pdf_transparent_page_group_written: bool,
    pub(crate) pdf_page_group_val: Option<crate::pdf::PdfObjId>,
    /// `fixed_pdf_major_version`/`fixed_pdf_minor_version` and the four
    /// `fixed_*image*` globals frozen by `check_pdfversion`.
    pub(crate) pdf_image_config: Option<crate::pdf::image::ImageConfig>,
    /// Active recursive Form XObject writes; a source-invalid internal cycle
    /// becomes a typed fatal error instead of unbounded Rust recursion.
    pub(crate) pdf_form_active: Vec<crate::pdf::PdfObjId>,
    /// `pdftex.web:19190`'s `is_shipping_page`: true during page traversal,
    /// false while writing Form XObjects.  pdfTeX does not restore it after a
    /// form returns; the next `pdf_ship_out` sets it again.
    pub(crate) pdf_shipping_page: bool,
    /// C global `cur_page_height`: read by `pdf_begin_text`.  Form output
    /// uses the enclosing page's height (or zero for an immediate form
    /// before any page), not the form BBox height.
    pub(crate) pdf_cur_page_height: i32,
    /// `pdftex_fail`/`pdf_error` remove the in-progress PDF and exit without
    /// TeX's normal `No pages of output.` postlude.  Runtime only.
    pub(crate) pdf_aborted: bool,
    /// Lazy, bounded background pool for PDF stream compression.
    pub(crate) pdf_workers: crate::pdf::worker::PdfWorkPool,
    /// Bounded list of pre-capture raw-file utility observations in this
    /// runtime.  This is deliberately outside serializable `State`: it records
    /// what the process actually observed, and a format load starts with an
    /// empty ledger.  The loaded checkpoint profile re-observes each request at
    /// capture instead of pretending that normalized line equality also binds
    /// the raw bytes/metadata an earlier utility returned.
    pub(crate) raw_file_observations: Vec<RawFileObservation>,
    /// Set if a document exceeded the bounded observation ledger.  Capture
    /// then refuses rather than dropping a receipt it cannot revalidate.
    pub(crate) raw_file_observation_overflow: bool,
    /// Event-time role paired positionally with `raw_file_observations`.
    /// Runtime-only; a format load clears both ledgers.  Ordinary VMs never
    /// populate either.
    pub(crate) raw_file_observation_phases: Vec<RawFileObservationPhase>,
    /// Main-auxiliary input reads recorded at `start_input` while tracking is
    /// enabled.  V8 capture binds one exact read to the retained `FileData`
    /// record before the same path is truncated by `\openout`.
    pub(crate) loaded_input_reads: Vec<LoadedInputRead>,
    /// Sticky refusal if the bounded read/event storage overflowed.
    pub(crate) loaded_input_read_overflow: bool,
    /// Successful `\openout` events, used only to order/associate the V8
    /// auxiliary input baseline with the output open that truncated it.
    pub(crate) loaded_output_opens: Vec<LoadedOutputOpen>,
    /// Monotonic runtime event sequence for tracked reads/opens.
    pub(crate) loaded_event_seq: u64,
}

impl std::ops::Deref for Vm {
    type Target = State;
    fn deref(&self) -> &State {
        &self.state
    }
}

impl std::ops::DerefMut for Vm {
    fn deref_mut(&mut self) -> &mut State {
        &mut self.state
    }
}

impl State {
    #[inline]
    pub(crate) fn file_lines(&self, fid: usize) -> &[Vec<u8>] {
        file_lines_from_parts(&self.files, self.shared_file_lines.as_deref(), fid)
    }

    /// Freeze all non-main `FileData.lines` (`fid >= 1`) into shared immutable
    /// `Arc` slices so subsequent `SessionSnapshot` clones share them in O(1).
    /// `files[0]` (the main source) always remains inline.
    pub(crate) fn freeze_shared_files(&mut self) {
        let non_main = self.files.len().saturating_sub(1);
        if non_main == 0 {
            self.shared_file_lines = None;
            return;
        }
        let existing = self.shared_file_lines.as_deref();
        let existing_len = existing.map_or(0, |slots| slots.len());
        if existing_len == non_main && self.files[1..].iter().all(|file| file.lines.is_empty()) {
            return;
        }
        let mut slots = Vec::with_capacity(non_main);
        for (offset, file) in self.files[1..].iter_mut().enumerate() {
            if file.lines.is_empty() {
                if let Some(prev) = existing.and_then(|prev| prev.get(offset)) {
                    slots.push(std::sync::Arc::clone(prev));
                    continue;
                }
            }
            let owned = std::mem::take(&mut file.lines);
            slots.push(std::sync::Arc::from(owned));
        }
        self.shared_file_lines = Some(std::sync::Arc::from(slots));
    }

    /// Materialize any shared non-main line banks back into `FileData.lines`
    /// and clear `shared_file_lines`.
    pub(crate) fn materialize_shared_files(&mut self) {
        let Some(shared) = self.shared_file_lines.take() else {
            return;
        };
        for (offset, lines) in shared.iter().enumerate() {
            if let Some(file) = self.files.get_mut(offset + 1) {
                if file.lines.is_empty() && !lines.is_empty() {
                    file.lines = lines.to_vec();
                }
            }
        }
    }

    /// A fresh interpreter state, before any primitive is registered.
    /// Format loading also starts from this shape (see `dump.rs`).
    pub fn new(interaction: u8, etex: bool) -> State {
        State {
            eqtb: Eqtb::new(),
            nodes: crate::nodes::NodeArena::new(),
            pdf_objects: crate::pdf::object::ObjectStore::new(),
            pdf_images: crate::pdf::image::ImageStore::new(),
            pdf_image_data: std::collections::HashMap::new(),
            pdf_imports: crate::pdf::import::SourceCache::default(),
            nest: Vec::new(),
            cur_list: crate::nodes::SemanticNest::new(),
            box_specs: Vec::new(),
            box_contexts: Vec::new(),
            depth_threshold: 0,
            breadth_max: 5,
            display_prefix: Vec::new(),
            font_in_short_display: FontId::NULL,
            fonts: {
                let mut null = crate::fonts::FontInfo::null();
                null.param_table = crate::ids::FontParamTableId(0);
                vec![null]
            },
            font_param_tables: vec![crate::fonts::FontParamTable { values: vec![0; 7] }],
            hyph: crate::hyph::HyphState::new(),
            param_stack: Vec::new(),
            param_tokens: Vec::new(),
            param_tokens_pin: usize::MAX,
            param_reclaim_to: 0,
            cond: crate::cond::CondStack::default(),
            shown_mode: 0,
            is_in_csname: false,
            pdf: crate::pdfstate::PdfState::default(),
            input_stack: vec![InputState::new_file(
                LexState::NewLine,
                0,
                1,
                1,
                0,
                InputName::Terminal,
                0,
                false,
            )],
            buffer: vec![0],
            first: 1,
            in_open: 0,
            files: Vec::new(),
            shared_file_lines: None,
            pseudo_files: Vec::new(),
            read_open: [READ_CLOSED; 17],
            open_parens: 0,
            force_eof: false,
            par_loc: CsId::NONE,
            temp_head: Vec::new(),
            pstack: Vec::new(),
            cur_val: crate::scan::ScannedValue::Int(0),
            cur_order: 0,
            radix: 0,
            align_state: 1_000_000,
            align_stack: Vec::new(),
            preamble: None,
            cur_align: None,
            cur_span: None,
            cur_loop: None,
            cur_head: None,
            cur_tail: None,
            scanner_status: NORMAL,
            warning_index: CsId::NONE,
            long_state: CALL,
            name_in_progress: false,
            cur_cmd: 0,
            cur_chr: 0,
            cur_cs: CsId::NONE,
            cur_tok: Token::none(),
            mode: VMODE,
            interaction,
            history: FATAL_ERROR_STOP,
            error_count: 0,
            help_line: Default::default(),
            help_ptr: 0,
            use_err_help: false,
            long_help_seen: false,
            deletions_allowed: true,
            done: false,
            fatal: false,
            selector: if interaction == BATCH_MODE {
                NO_PRINT
            } else {
                TERM_ONLY
            },
            old_setting: TERM_ONLY,
            term_offset: 0,
            file_offset: 0,
            tally: 0,
            max_print_line: 79,
            error_line: 79,
            half_error_line: 50,
            trick_buf: vec![0; 79],
            trick_count: 0,
            first_count: 0,
            string_buf: Vec::new(),
            context_l: 0,
            log_name: String::new(),
            log_opened: false,
            job_name: String::new(),
            format_ident: " (INITEX)".to_string(),
            first_input_line: Vec::new(),
            etex,
            startup_done: false,
            after_token: None,
            dead_cycles: 0,
            total_pages: 0,
            output_active: false,
            pack_begin_line: 0,
            adjust_active: false,
            adjust_head: None,
            adjust_tail: None,
            page_head: None,
            page_tail: None,
            page_contents: crate::nodes::PAGE_EMPTY,
            page_goal: 0,
            page_total: 0,
            page_depth: 0,
            page_stretch: [0; 4],
            page_shrink: 0,
            page_max_depth: 0,
            best_page_break: None,
            least_page_cost: 0,
            best_size: 0,
            page_ins: Vec::new(),
            hold_head: None,
            hold_tail: None,
            top_mark: None,
            first_mark: None,
            bot_mark: None,
            mark_classes: std::collections::BTreeMap::new(),
            insert_stack: Vec::new(),
            last_penalty: 0,
            last_kern: 0,
            last_glue: None,
            last_node_type: -1,
            last_badness: 0,
            insert_penalties: 0,
            mag_set: 0,
            split_first_mark: None,
            split_bot_mark: None,
        }
    }
}

impl Vm {
    /// Capture the process startup environment.  Invalid
    /// `SOURCE_DATE_EPOCH` values return the source fatal as a typed error
    /// before any VM state or output exists.  This is the ordinary
    /// tracking-disabled constructor used by every production caller.
    pub fn new(interaction: u8, etex: bool) -> Result<Vm, crate::host::StartupError> {
        Self::new_with_loaded_checkpoint_tracking(
            interaction,
            etex,
            LoadedCheckpointTracking::Disabled,
        )
    }

    /// Crate-private initialization for the loaded-format checkpoint profile.
    /// The policy is selected here, before any format load, job, executed
    /// prefix or utility observation, and cannot be enabled later.  Ordinary
    /// callers use [`Vm::new`] and pay neither format provenance nor receipt
    /// bookkeeping.
    #[allow(dead_code)] // Reached only by the crate-private checkpoint tests.
    pub(crate) fn new_loaded_checkpoint_tracking(
        interaction: u8,
        etex: bool,
    ) -> Result<Vm, crate::host::StartupError> {
        Self::new_with_loaded_checkpoint_tracking(
            interaction,
            etex,
            LoadedCheckpointTracking::Enabled,
        )
    }

    /// Crate-private initialization for the two-output profile.  The extra
    /// second-output classification/read tracking exists only for this
    /// policy; ordinary and older loaded-checkpoint VMs are unchanged.
    #[allow(dead_code)] // Reached only by the crate-private checkpoint tests.
    pub(crate) fn new_loaded_two_output_checkpoint_tracking(
        interaction: u8,
        etex: bool,
    ) -> Result<Vm, crate::host::StartupError> {
        Self::new_with_loaded_checkpoint_tracking(
            interaction,
            etex,
            LoadedCheckpointTracking::TwoOutput,
        )
    }

    fn new_with_loaded_checkpoint_tracking(
        interaction: u8,
        etex: bool,
        loaded_checkpoint_tracking: LoadedCheckpointTracking,
    ) -> Result<Vm, crate::host::StartupError> {
        let host = Host::new()?;
        Self::new_with_host(host, interaction, etex, loaded_checkpoint_tracking)
    }

    /// Build a VM around an already constructed host.  The session attempt
    /// uses this to install its attempt-local host without reading the live
    /// environment a second time.
    pub(crate) fn new_with_host(
        host: Host,
        interaction: u8,
        etex: bool,
        loaded_checkpoint_tracking: LoadedCheckpointTracking,
    ) -> Result<Vm, crate::host::StartupError> {
        let mut state = State::new(interaction, etex);
        state.pdf = crate::pdfstate::PdfState::new(&host);
        let mut vm = Vm {
            state,
            handlers: crate::registry::Handlers::new(),
            host,
            loaded_format: None,
            loaded_format_loaded: false,
            loaded_checkpoint_tracking,
            ini: false,
            shell_escape: crate::shellescape::ShellEscapePolicy::default(),
            expr_had_error: false,
            primitive_payload: None,
            reswitch: false,
            cancel_boundary: false,
            disc_stack: Vec::new(),
            eqno: Vec::new(),
            set_box_allowed: true,
            scan_toks_head: Vec::new(),
            scan_toks_spare: Vec::new(),
            param_scan_arg_start: 0,
            param_scan_open_brace: Token::none(),
            pdf_doc: None,
            pending_png_cache: crate::pdf::font::PendingPngQueue::default(),
            pdf_font_cache: crate::pdf::font::FontCache::default(),
            pdf_font_attrs: crate::pdf::font_attr::FontAttrStore::default(),
            pdf_vf: crate::pdf::vf::VfStore::default(),
            font_codes: crate::fonts::FontCodeStore::default(),
            font_expand: crate::font_expand::FontExpandStore::default(),
            pdf_color: crate::pdf::color::ColorStacks::default(),
            pdf_regex: crate::pdfregex::MatchState::default(),
            pdf_graphics: crate::pdf::graphics::GraphicsState::default(),
            pdf_marks: crate::pdf::link::PdfMarks::default(),
            pdf_meta: crate::pdf::meta::PdfMetadata::default(),
            completed_preview_semantics_error: None,
            pdf_last_annot: 0,
            pdf_last_link: 0,
            doing_leaders: false,
            pdf_last_x_pos: 0,
            pdf_last_y_pos: 0,
            pdf_retval: 0,
            pdf_pending_objects: Vec::new(),
            pdf_last_ximage_pages: 0,
            pdf_last_ximage_colordepth: 0,
            pdf_warn_pagebox: true,
            pdf_transparent_page_group: None,
            pdf_transparent_page_group_written: false,
            pdf_page_group_val: None,
            pdf_image_config: None,
            pdf_form_active: Vec::new(),
            pdf_shipping_page: false,
            pdf_cur_page_height: 0,
            pdf_aborted: false,
            pdf_workers: crate::pdf::worker::PdfWorkPool::new(),
            raw_file_observations: Vec::new(),
            raw_file_observation_overflow: false,
            raw_file_observation_phases: Vec::new(),
            loaded_input_reads: Vec::new(),
            loaded_input_read_overflow: false,
            loaded_output_opens: Vec::new(),
            loaded_event_seq: 0,
        };
        if let Some(n) = vm.host.max_print_line {
            vm.max_print_line = n;
        }
        let (year, month, day, time) = (vm.host.year, vm.host.month, vm.host.day, vm.host.time);
        vm.eqtb.set_int_par(YEAR_CODE, year);
        vm.eqtb.set_int_par(MONTH_CODE, month);
        vm.eqtb.set_int_par(DAY_CODE, day);
        vm.eqtb.set_int_par(TIME_CODE, time);
        vm.init_primitives();
        vm.history = FATAL_ERROR_STOP;
        Ok(vm)
    }

    /// Install the launch-time shell-escape policy.  This is runtime process
    /// state: a later `load_format` must not replace it with a value baked
    /// into the format.
    pub fn set_shell_escape_policy(&mut self, policy: crate::shellescape::ShellEscapePolicy) {
        self.shell_escape = policy;
    }

    /// Record one raw-file utility observation.  Identical repeated requests
    /// are deduplicated; the ledger is bounded so an ordinary TeX loop cannot
    /// make checkpoint bookkeeping unbounded.  Overflow is itself a refusal
    /// condition at capture.  Ordinary (tracking-disabled) VMs never record a
    /// receipt, so the primitive call site does not even construct one.
    pub(crate) fn note_raw_file_observation(&mut self, observation: RawFileObservation) {
        if self.loaded_checkpoint_tracking == LoadedCheckpointTracking::Disabled {
            return;
        }
        let phase = self.raw_observation_phase(&observation);
        // Equal bytes/results do not make observations from opposite sides of
        // openout the same event. Keep receipt and phase identity together.
        if self
            .raw_file_observations
            .iter()
            .zip(&self.raw_file_observation_phases)
            .any(|(saved, saved_phase)| saved == &observation && saved_phase == &phase)
        {
            return;
        }
        if self.raw_file_observations.len() < 1024 {
            self.raw_file_observations.push(observation);
            self.raw_file_observation_phases.push(phase);
        } else {
            self.raw_file_observation_overflow = true;
        }
    }

    /// Stamp whether an auxiliary-named receipt predates this run's own
    /// `\openout` (input baseline) or follows it (owned output).  The same
    /// canonical path is insufficient: only the actual open event separates
    /// the two roles.
    fn raw_observation_phase(&self, observation: &RawFileObservation) -> RawFileObservationPhase {
        let expected = match &observation.role {
            RawFileRole::OwnedAux { expected } => expected,
            RawFileRole::OwnedOut { expected } => {
                return if self
                    .loaded_output_opens
                    .iter()
                    .any(|open| &open.canonical == expected)
                {
                    RawFileObservationPhase::SecondOutputOwnedOutput
                } else {
                    RawFileObservationPhase::SecondOutputInputBaseline
                };
            }
            RawFileRole::External => return RawFileObservationPhase::NotAux,
        };
        if self
            .loaded_output_opens
            .iter()
            .any(|open| &open.canonical == expected)
        {
            RawFileObservationPhase::AuxOwnedOutput
        } else {
            RawFileObservationPhase::AuxInputBaseline
        }
    }

    /// Whether `start_input` should record exact bytes for this file.  The
    /// profile is deliberately narrow: only `$cwd/<job>.aux` is tracked, so
    /// ordinary package/source reads are not copied or hashed even in tracked
    /// mode.  The caller still pays this check only when tracking is enabled.
    pub(crate) fn loaded_aux_input_candidate(
        &self,
        path: &std::path::Path,
        display: &str,
    ) -> Option<std::path::PathBuf> {
        if !self.tracks_loaded_any() || self.job_name.is_empty() {
            return None;
        }
        let aux_name = format!("{}.aux", self.job_name);
        let out_name = format!("{}.out", self.job_name);
        let file_name = std::path::Path::new(display)
            .file_name()
            .and_then(|name| name.to_str())?;
        if file_name != aux_name && !(self.tracks_second_output() && file_name == out_name) {
            return None;
        }
        let canonical = std::fs::canonicalize(path).ok()?;
        let cwd = std::fs::canonicalize(std::env::current_dir().ok()?).ok()?;
        (canonical.parent() == Some(cwd.as_path())).then_some(canonical)
    }

    /// Record the exact bytes and metadata of a main-auxiliary input read at
    /// the seam that actually read them, before any later `\openout` can
    /// truncate the path.
    pub(crate) fn note_loaded_input_read(
        &mut self,
        canonical: std::path::PathBuf,
        display: &str,
        file_index: usize,
        bytes: Vec<u8>,
    ) {
        if bytes.len() > MAX_LOADED_AUX_INPUT_BYTES
            || self.loaded_input_reads.len() >= MAX_LOADED_INPUT_EVENTS
        {
            self.loaded_input_read_overflow = true;
            return;
        }
        let modified =
            crate::host::Host::file_metadata(&canonical).and_then(|(_, modified)| modified);
        let len = bytes.len() as u64;
        let sha256 = crate::checkpoint::sha256(&bytes);
        let seq = self.loaded_event_seq;
        self.loaded_event_seq += 1;
        self.loaded_input_reads.push(LoadedInputRead {
            file_index,
            display: display.to_string(),
            canonical,
            len,
            sha256,
            modified,
            bytes,
            seq,
        });
    }

    /// Record a successful `\openout` with its canonical target and an event
    /// sequence, so V8 can prove the captured auxiliary input read precedes
    /// the output open rather than inferring it from the current path.
    pub(crate) fn note_loaded_output_open(&mut self, stream: u8, name: &str) {
        if !self.tracks_loaded_any() {
            return;
        }
        if self.loaded_output_opens.len() >= MAX_LOADED_INPUT_EVENTS {
            self.loaded_input_read_overflow = true;
            return;
        }
        let Ok(canonical) = std::fs::canonicalize(name) else {
            // A successful `openout` that cannot be canonicalized cannot be
            // associated with a V8 auxiliary baseline.
            self.loaded_input_read_overflow = true;
            return;
        };
        let seq = self.loaded_event_seq;
        self.loaded_event_seq += 1;
        self.loaded_output_opens.push(LoadedOutputOpen {
            stream,
            canonical: observation_path_bytes(&canonical),
            seq,
        });
    }

    /// Whether the original crate-private loaded-checkpoint profile is active.
    pub(crate) fn tracks_loaded_checkpoints(&self) -> bool {
        self.loaded_checkpoint_tracking == LoadedCheckpointTracking::Enabled
    }

    /// Whether any crate-private loaded-checkpoint policy selected runtime
    /// instrumentation.  Old profile entry checks intentionally use the
    /// stricter method above; the explicit two-output family uses this one.
    pub(crate) fn tracks_loaded_any(&self) -> bool {
        matches!(
            self.loaded_checkpoint_tracking,
            LoadedCheckpointTracking::Enabled | LoadedCheckpointTracking::TwoOutput
        )
    }

    /// Whether the explicit two-output policy selected the second owned
    /// output.  Old profiles never enable this.
    pub(crate) fn tracks_second_output(&self) -> bool {
        self.loaded_checkpoint_tracking == LoadedCheckpointTracking::TwoOutput
    }

    // ---------------------------------------------------------------
    // Control-sequence table (§256-260).
    // ---------------------------------------------------------------

    pub fn id_lookup(&mut self, name: &[u8]) -> CsId {
        self.eqtb.id_lookup(name)
    }

    pub fn primitive(&mut self, name: &str, ty: u16, value: i32) {
        self.eqtb.primitive_names.insert(name.as_bytes().to_vec());
        let cs = self.id_lookup(name.as_bytes());
        let payload = Payload::for_command(ty, value);
        let p = cs.0 as usize;
        self.eqtb.set_meaning_direct(
            p,
            Meaning {
                cmd: ty,
                payload,
                level: Level::ONE,
            },
        );
        self.eqtb
            .primitives
            .insert(name.as_bytes().to_vec(), (ty, value));
    }

    /// The typed payload of the current token, including a meaning restored
    /// by `\pdfprimitive` (`prim_eqtb` in pdftex.web §51).
    pub fn current_payload(&self) -> Payload {
        match &self.primitive_payload {
            Some(p) => p.clone(),
            None => self.eqtb.payload(self.cur_cs).clone(),
        }
    }

    pub fn cs_display_name(&self, cs: CsId) -> Vec<u8> {
        let p = cs.0 as usize;
        if p < SINGLE_BASE {
            if p < ACTIVE_BASE {
                Vec::new()
            } else {
                vec![(p - ACTIVE_BASE) as u8]
            }
        } else if p < NULL_CS {
            vec![(p - SINGLE_BASE) as u8]
        } else if p == NULL_CS {
            b"csnameendcsname".to_vec()
        } else {
            self.eqtb.name(cs).map(|n| n.to_vec()).unwrap_or_default()
        }
    }

    // ---------------------------------------------------------------
    // Save stack and grouping (§268-284).
    // ---------------------------------------------------------------

    pub fn new_save_level(&mut self, group: u8) {
        let line = self.current_line();
        let old_level = self.eqtb.cur_level;
        // e-TeX traces the entering level *before* incrementing (§274).
        if self.tracing_groups() > 0 {
            self.begin_diagnostic();
            self.print_char(b'{' as i32);
            self.print_str("entering ");
            self.print_group(group, old_level.get(), line, false);
            self.print_char(b'}' as i32);
            self.end_diagnostic(false);
        }
        let file = self.in_open;
        if !self.eqtb.begin_group(group, line, file) {
            self.overflow("grouping levels", Level::MAX as i32);
        }
    }

    pub fn save_for_after(&mut self, tok: Token) {
        if self.eqtb.cur_level > Level::ONE {
            self.eqtb.save_stack.push(SaveEntry::InsertToken(tok));
        }
    }

    /// `define` with the caller's global flag (`tex.web` §1213):
    /// `geq_define` for a global assignment, `eq_define` otherwise.
    pub fn assign_meaning(&mut self, cs: CsId, meaning: Meaning, global: bool) {
        if global {
            self.geq_define(cs, meaning);
        } else {
            self.eq_define(cs, meaning);
        }
    }

    /// `etex.ch` §19.277: an equal meaning is a reassignment with no level
    /// change; otherwise save the old entry and update its level.
    pub fn eq_define(&mut self, cs: CsId, meaning: Meaning) {
        if self.eqtb.meaning_equiv(cs, &meaning) {
            if self.tracing_assigns() > 0 {
                self.trace_assign(Location::Meaning(cs), "reassigning");
            }
            return;
        }
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::Meaning(cs), "changing");
        }
        self.eqtb.assign_meaning(cs, meaning, false);
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::Meaning(cs), "into");
        }
    }

    /// `etex.ch` §19.279: `geq_define` never takes the reassigning shortcut,
    /// so a global definition always acquires level one.
    pub fn geq_define(&mut self, cs: CsId, meaning: Meaning) {
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::Meaning(cs), "globally changing");
        }
        self.eqtb.assign_meaning(cs, meaning, true);
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::Meaning(cs), "into");
        }
    }

    /// `etex.ch` §19.278 `eq_word_define`.
    pub fn eq_word_define(
        &mut self,
        loc: Location,
        v: i32,
        current: i32,
        assign: impl FnOnce(&mut Self),
    ) {
        if current == v {
            if self.tracing_assigns() > 0 {
                self.trace_assign(loc, "reassigning");
            }
            return;
        }
        if self.tracing_assigns() > 0 {
            self.trace_assign(loc, "changing");
        }
        assign(self);
        if self.tracing_assigns() > 0 {
            self.trace_assign(loc, "into");
        }
    }

    /// `etex.ch` §19.279 `geq_word_define`: always assigns and makes the
    /// entry global, even when the value does not change.
    pub fn geq_word_define(&mut self, loc: Location, assign: impl FnOnce(&mut Self)) {
        if self.tracing_assigns() > 0 {
            self.trace_assign(loc, "globally changing");
        }
        assign(self);
        if self.tracing_assigns() > 0 {
            self.trace_assign(loc, "into");
        }
    }

    pub fn assign_int_par(&mut self, code: usize, v: i32, global: bool) {
        let loc = Location::IntParam(code as u16);
        let current = self.eqtb.int_par(code);
        if global {
            self.geq_word_define(loc, |vm| vm.eqtb.assign_int_par(code, v, true));
        } else {
            self.eq_word_define(loc, v, current, |vm| vm.eqtb.assign_int_par(code, v, false));
        }
    }

    pub fn assign_dimen_par(&mut self, code: usize, v: i32, global: bool) {
        let loc = Location::DimenParam(code as u16);
        let current = self.eqtb.dimen_par(code);
        if global {
            self.geq_word_define(loc, |vm| vm.eqtb.assign_dimen_par(code, v, true));
        } else {
            self.eq_word_define(loc, v, current, |vm| {
                vm.eqtb.assign_dimen_par(code, v, false)
            });
        }
    }

    pub fn assign_code(&mut self, kind: CodeKind, index: u8, v: i32, global: bool) {
        let loc = Location::Code(kind, index);
        let current = self.eqtb.code(kind, index);
        if global {
            self.geq_word_define(loc, |vm| vm.eqtb.assign_code(kind, index, v, true));
        } else {
            self.eq_word_define(loc, v, current, |vm| {
                vm.eqtb.assign_code(kind, index, v, false)
            });
        }
    }

    pub fn assign_box_reg(&mut self, index: u16, node: Option<NodeId>, global: bool) {
        let loc = Location::BoxReg(index);
        let current = self.eqtb.box_regs.get(index);
        if !global && current == node {
            if self.tracing_assigns() > 0 {
                self.trace_assign(loc, "reassigning");
            }
            return;
        }
        if self.tracing_assigns() > 0 {
            self.trace_assign(
                loc,
                if global {
                    "globally changing"
                } else {
                    "changing"
                },
            );
        }
        let discarded = self.eqtb.assign_box_reg(index, node, global);
        if let Some(old) = discarded {
            // §275 eq_destroy: box_ref releases its node list.
            self.nodes.flush_node_list(Some(old));
        }
        if self.tracing_assigns() > 0 {
            self.trace_assign(loc, "into");
        }
    }

    pub fn assign_glue_reg(&mut self, index: u16, v: GlueSpec, global: bool, mu: bool) {
        let loc = if mu {
            Location::MuGlueReg(index)
        } else {
            Location::GlueReg(index)
        };
        let current = if mu {
            self.eqtb.mu_glue_regs.get(index)
        } else {
            self.eqtb.glue_regs.get(index)
        };
        if !global && current == v {
            if self.tracing_assigns() > 0 {
                self.trace_assign(loc, "reassigning");
            }
            return;
        }
        if self.tracing_assigns() > 0 {
            self.trace_assign(
                loc,
                if global {
                    "globally changing"
                } else {
                    "changing"
                },
            );
        }
        self.eqtb.assign_glue_reg(index, v, global, mu);
        if self.tracing_assigns() > 0 {
            self.trace_assign(loc, "into");
        }
    }

    pub fn assign_glue_par(&mut self, code: usize, v: GlueSpec, global: bool, _mu: bool) {
        // Ordinary and math glue parameters share the same 18-entry table
        // (§232); `mu` only selects the scanned unit.
        let loc = Location::GlueParam(code as u16);
        let current = self.eqtb.glue_par(code);
        if !global && current == v {
            if self.tracing_assigns() > 0 {
                self.trace_assign(loc, "reassigning");
            }
            return;
        }
        if self.tracing_assigns() > 0 {
            self.trace_assign(
                loc,
                if global {
                    "globally changing"
                } else {
                    "changing"
                },
            );
        }
        self.eqtb.assign_glue_par(code, v, global);
        if self.tracing_assigns() > 0 {
            self.trace_assign(loc, "into");
        }
    }

    pub fn assign_int_reg(&mut self, index: u16, v: i32, global: bool) {
        let loc = Location::IntReg(index);
        let current = self.eqtb.int_regs.get(index);
        if global {
            self.geq_word_define(loc, |vm| vm.eqtb.assign_int_reg(index, v, true));
        } else {
            self.eq_word_define(loc, v, current, |vm| {
                vm.eqtb.assign_int_reg(index, v, false)
            });
        }
    }

    pub fn assign_dimen_reg(&mut self, index: u16, v: i32, global: bool) {
        let loc = Location::DimenReg(index);
        let current = self.eqtb.dimen_regs.get(index);
        if global {
            self.geq_word_define(loc, |vm| vm.eqtb.assign_dimen_reg(index, v, true));
        } else {
            self.eq_word_define(loc, v, current, |vm| {
                vm.eqtb.assign_dimen_reg(index, v, false)
            });
        }
    }

    fn tracing_assigns(&self) -> i32 {
        self.eqtb.int_par(TRACING_ASSIGNS_CODE)
    }

    fn tracing_groups(&self) -> i32 {
        self.eqtb.int_par(TRACING_GROUPS_CODE)
    }

    fn trace_assign(&mut self, loc: Location, what: &str) {
        self.begin_diagnostic();
        self.print_char(b'{' as i32);
        self.print_str(what);
        self.print_char(b' ' as i32);
        self.show_location(&loc);
        self.print_char(b'}' as i32);
        self.end_diagnostic(false);
    }

    /// §283: pop the top group off the save stack.
    pub fn unsave(&mut self) {
        if self.eqtb.cur_level <= Level::ONE {
            return;
        }
        self.eqtb.cur_level = self.eqtb.cur_level.previous().unwrap_or(Level::ONE);
        loop {
            let entry = self.eqtb.save_stack.pop();
            let Some(entry) = entry else { break };
            match entry {
                SaveEntry::LevelBoundary {
                    group,
                    boundary,
                    line,
                    file,
                } => {
                    // etex.ch §28: a group entered in one file and ended in
                    // another is reported under \tracingnesting.
                    if file < self.in_open {
                        // Entered in an outer file, ended in a nested one.
                        // The reverse case was already reported by
                        // file_warning when the inner file ended.
                        let ending_group = self.eqtb.cur_group;
                        self.group_warning(ending_group, line);
                    }
                    if self.tracing_groups() > 0 {
                        let level = self.eqtb.cur_level;
                        self.begin_diagnostic();
                        self.print_char(b'{' as i32);
                        self.print_str("leaving ");
                        self.print_group(self.eqtb.cur_group, level.get(), line, true);
                        self.print_char(b'}' as i32);
                        self.end_diagnostic(false);
                    }
                    self.eqtb.cur_group = group;
                    self.eqtb.cur_boundary = boundary;
                    break;
                }
                SaveEntry::InsertToken(tok) => {
                    self.cur_tok = tok;
                    self.back_input();
                }
                SaveEntry::Restore { loc, old, level } => {
                    let restoring = !self.eqtb.location_level(&loc).is_global();
                    let discarded = self.eqtb.restore_location(loc, old, level);
                    if let Some(node) = discarded {
                        // §275 eq_destroy for the box_ref that is forgotten.
                        self.nodes.flush_node_list(Some(node));
                    }
                    if self.tracing_restores() > 0 {
                        let what = if restoring { "restoring" } else { "retaining" };
                        self.restore_trace(&loc, what);
                    }
                }
            }
        }
    }

    fn restore_trace(&mut self, loc: &Location, what: &str) {
        self.begin_diagnostic();
        self.print_char(b'{' as i32);
        self.print_str(what);
        self.print_char(b' ' as i32);
        self.show_location(loc);
        self.print_char(b'}' as i32);
        self.end_diagnostic(false);
    }

    pub fn tracing_restores(&self) -> i32 {
        self.eqtb.int_par(TRACING_RESTORES_CODE)
    }

    // ---------------------------------------------------------------
    // Current input state helpers.
    // ---------------------------------------------------------------

    pub fn cur_input(&self) -> &InputState {
        self.input_stack.last().expect("input stack never empty")
    }

    pub fn cur_input_mut(&mut self) -> &mut InputState {
        self.input_stack
            .last_mut()
            .expect("input stack never empty")
    }

    #[inline]
    pub fn current_line(&self) -> i32 {
        if let Some(top) = self.input_stack.last() {
            if top.file_line_inherited {
                return top.line;
            }
        }
        self.current_line_slow()
    }

    #[cold]
    #[inline(never)]
    fn current_line_slow(&self) -> i32 {
        for level in self.input_stack.iter().rev() {
            if matches!(level.name, InputName::File(_)) {
                return level.line;
            }
        }
        self.input_stack.first().map(|l| l.line).unwrap_or(0)
    }

    pub fn push_input(&mut self) {
        // §301: convention (1) keeps the top entry in `cur_input`; our stack
        // keeps a copy at the end instead.
        let copy = self.cur_input().clone();
        self.input_stack.push(copy);
    }

    #[inline]
    pub fn pop_input(&mut self) {
        let len = self.input_stack.len();
        if len > 1 {
            // Truncate drops the top `InputState` in place instead of moving
            // the whole struct out onto the stack as `Vec::pop` does.
            self.input_stack.truncate(len - 1);
        }
    }

    // ---------------------------------------------------------------
    // Driver.
    // ---------------------------------------------------------------

    /// Process exit status contract: pinned pdfTeX exits non-zero once any
    /// TeX error has been reported, even when the error was recovered and a
    /// valid later PDF was written.  Warnings and a spotless history stay
    /// zero.  `fatal` implies `FATAL_ERROR_STOP` history in every path here,
    /// but keep both checks so a future fatal flag cannot silently exit 0.
    pub fn exit_failure(&self) -> bool {
        self.fatal || self.history >= crate::cmd::ERROR_MESSAGE_ISSUED
    }

    pub fn run(&mut self, file_arg: &str) {
        if !self.start_job(file_arg) {
            return;
        }
        if !self.fatal {
            self.main_control();
        }
        if !self.fatal {
            self.final_cleanup();
        }
        self.close_files_and_terminate();
    }

    /// The ordinary `run` prefix through the interpreter's first control
    /// token.  Shared by the ordinary driver and the crate-private snapshot
    /// pause path; it performs exactly the same startup effects and never
    /// finalizes the job.  Returns false only for the `&format` load-abort
    /// path, where the ordinary driver also returns without closing files.
    pub(crate) fn start_job(&mut self, file_arg: &str) -> bool {
        // INITEX fixes the date after primitive initialization as well as
        // after selecting the format/input (pdftex.web:33401,33602).
        if self.ini {
            self.host.warn_force_source_date_effective();
        }
        // §1308/pdfTeX `open_fmt_file`: `&name file` selects a format on the
        // first line of input.
        let mut file_name = file_arg.to_string();
        if let Some(spec) = file_name.strip_prefix('&') {
            let (format_name, rest) = match spec.split_once(' ') {
                Some((name, rest)) => (name, rest),
                None => (spec, ""),
            };
            if let Err(e) = self.load_format(format_name) {
                eprintln!("{e}");
                self.fatal = true;
                return false;
            }
            file_name = rest.trim_start().to_string();
        }
        self.host.warn_force_source_date_effective();
        self.print_startup();
        // §1308: the command-line file name is the first line of input.
        let bytes = file_name.as_bytes().to_vec();
        self.first_input_line = bytes.clone();
        if self.buffer.len() < bytes.len() + 2 {
            self.buffer.resize(bytes.len() + 2, 0);
        }
        self.buffer[1..1 + bytes.len()].copy_from_slice(&bytes);
        let limit = 1 + bytes.len();
        self.first = limit + 1;
        {
            let lvl = self.input_stack.first_mut().unwrap();
            lvl.start = 1;
            lvl.loc = 1;
            lvl.state = LexState::NewLine;
            lvl.limit = limit;
            lvl.line = 0;
        }
        if self.end_line_char_active() {
            if self.buffer.len() <= limit {
                self.buffer.resize(limit + 2, 0);
            }
            let elc = self.end_line_char();
            self.buffer[limit] = elc;
        } else {
            let lvl = self.input_stack.first_mut().unwrap();
            lvl.limit = limit - 1;
        }

        // pdfTeX opens the log as soon as the job name is known: either
        // `-jobname` from the command line or the first input file
        // (`start_input` below).  §537.
        if !self.job_name.is_empty() {
            self.open_log_file();
        }

        // §1309: if the first line does not start with an escape character,
        // `\input` is assumed.
        // etex.ch §53a `<Enable eTeX, if requested>`: in INITEX a leading
        // `*` on the first line enters extended mode and is skipped.
        if self.ini && self.format_ident == " (INITEX)" && bytes.first() == Some(&b'*') {
            self.etex = true;
            let lvl = self.input_stack.first_mut().unwrap();
            lvl.loc = 2;
        }
        let loc = self.input_stack.first().map(|l| l.loc).unwrap_or(1);
        let first_char = self.buffer.get(loc).copied().unwrap_or(0);
        if !bytes.is_empty() && self.eqtb.cat_code(first_char) != ESCAPE {
            self.start_input();
        }
        self.history = SPOTLESS;
        true
    }

    /// Complete a job whose control loop has returned, exactly once: the
    /// ordinary cleanup and file close, honoring the same fatal gate.
    pub(crate) fn finish_after_control(&mut self) {
        if !self.fatal {
            self.final_cleanup();
        }
        self.close_files_and_terminate();
    }

    fn print_startup(&mut self) {
        let banner = format!("This is pdflatex-rs, Version 0.1.0{}", self.format_ident);
        // Terminal banner (§57).  The log banner is written when the log is
        // opened, so that the `**file` line follows it.
        self.host.write_term(format!("{banner}\n").as_bytes());
        if self.shell_escape.enabled() {
            self.host.write_term(b" restricted \\write18 enabled.\n");
        }
        if let Some(tcx) = self.host.translate_display.clone() {
            self.host.write_term(format!(" ({tcx})\n").as_bytes());
        }
        if self.etex {
            self.host.write_term(b"entering extended mode\n");
        }
        self.host.flush_term(); // tex.web §62: update_terminal
    }

    pub fn open_log_file(&mut self) {
        if self.log_opened {
            return;
        }
        if self.job_name.is_empty() {
            self.job_name = "texput".to_string();
        }
        let name = format!("{}.log", self.job_name);
        match self.host.open_log(&name) {
            Ok(()) => {
                self.log_name = name;
                self.log_opened = true;
                self.selector = if self.interaction == BATCH_MODE {
                    LOG_ONLY
                } else {
                    TERM_AND_LOG
                };
                // §537: banner line, including the preloaded format. Keep its
                // spelling for byte-for-byte log comparison and checkpoint prefixes.
                let banner = format!("This is lrs-vm, Version 0.1.0{}", self.format_ident);
                self.write_log_line(&banner);
                if self.etex {
                    self.write_log_line("entering extended mode");
                    if self.shell_escape.enabled() {
                        self.write_log_line(" restricted \\write18 enabled.");
                    }
                    self.write_log_line(" %&-line parsing enabled.");
                }
                if let Some(tcx) = self.host.translate_display.clone() {
                    self.write_log_line(&format!(" ({tcx})"));
                }
                self.host.write_log(b"**");
                self.file_offset = 2;
                // Append the first input line.
                let line = self.first_input_line.clone();
                self.selector = LOG_ONLY;
                self.print_str(&String::from_utf8_lossy(&line));
                self.print_ln();
                self.selector = if self.interaction == BATCH_MODE {
                    LOG_ONLY
                } else {
                    TERM_AND_LOG
                };
            }
            Err(_) => {
                self.fatal_error("*** (job aborted, file error in nonstop mode)");
            }
        }
    }

    /// Write one physical line directly to the log, without selector
    /// bookkeeping (§537).
    fn write_log_line(&mut self, s: &str) {
        self.host.write_log(s.as_bytes());
        self.host.write_log(b"\n");
        self.file_offset = 0;
    }

    /// Render the runtime metadata globals at the source finalization points.
    /// `tokens_to_string` uses the live `\escapechar`/printer settings, and
    /// every value remains raw bytes end to end.
    fn render_pdf_metadata(
        &mut self,
        output_name: &str,
        creation_date: &str,
    ) -> crate::pdf::meta::PdfMetaRender {
        let mut meta = std::mem::take(&mut self.pdf_meta);

        let omit_info = self.eqtb.int_par(PDF_OMIT_INFO_DICT_CODE) != 0;
        let info_custom = meta
            .info_toks
            .take()
            .map(|tokens| self.tokens_to_string(&tokens));
        let catalog_toks = meta
            .catalog_toks
            .take()
            .map(|tokens| self.tokens_to_string(&tokens));
        let names_toks = meta
            .names_toks
            .take()
            .map(|tokens| self.tokens_to_string(&tokens));
        let trailer_toks = meta
            .trailer_toks
            .take()
            .map(|tokens| self.tokens_to_string(&tokens));
        let outline = meta.prepare_outline(|tokens| self.tokens_to_string(tokens));

        // `print_ID_alt` hashes the rendered token string and omits `/ID`
        // entirely for the empty string (`utils.c:printIDalt`).  `printID`
        // hashes the start-time string and the PDF output file name.
        let trailer_id = match meta.trailer_id_toks.take() {
            Some(tokens) => {
                let rendered = self.tokens_to_string(&tokens);
                let c_len = rendered
                    .iter()
                    .position(|&byte| byte == 0)
                    .unwrap_or(rendered.len());
                if c_len == 0 {
                    None
                } else {
                    Some(crate::pdfutil::md5_hex(&rendered[..c_len]))
                }
            }
            None => {
                let mut seed = creation_date.as_bytes().to_vec();
                seed.extend_from_slice(output_name.as_bytes());
                Some(crate::pdfutil::md5_hex(&seed))
            }
        };

        crate::pdf::meta::PdfMetaRender {
            info_custom,
            omit_info,
            omit_date: self.eqtb.int_par(PDF_INFO_OMIT_DATE_CODE) != 0,
            suppress_ptex: self.eqtb.int_par(PDF_SUPPRESS_PTEX_INFO_CODE),
            ptex_underscore: self.eqtb.int_par(PDF_PTEX_USE_UNDERSCORE_CODE) > 0
                || self.eqtb.int_par(PDF_MAJOR_VERSION_CODE) >= 2,
            creation_date: creation_date.to_string(),
            catalog_toks,
            names_toks,
            openaction: meta.catalog_openaction,
            outline,
            trailer_toks,
            trailer_id,
        }
    }

    fn finish_pdf_output(&mut self) -> Option<(String, usize, usize)> {
        // Missing destinations, final objects, the last ObjStm and the xref
        // stream use the live parameter, not the first page's frozen value.
        self.state
            .pdf_objects
            .set_stream_compress_level(self.eqtb.int_par(eqtb::PDF_COMPRESS_LEVEL_CODE));
        let first_page = self.pdf_doc.as_ref().and_then(|doc| doc.first_page());
        if let Some(first_page) = first_page {
            self.fix_missing_pdf_marks(first_page);
        }
        // `<Output fonts definition>` merges attributes between TeX fonts
        // that share one PDF font resource before any font dictionary is
        // written (`pdftex.web:20103-20121`).
        self.merge_pdf_font_attrs();
        let doc = self.pdf_doc.take()?;
        if doc.page_count() == 0 {
            // pdfTeX opened the file at the first `\pdfobj`/shipout
            // initialization; with no accepted pages it remains empty and
            // `No pages of output.` is printed.
            let name = doc.output_name().to_string();
            // Native zero-page output ignores the empty-file write error;
            // ordinary CLI behavior stays byte/status compatible.
            let _ = self.host.publish_pdf(&name, b"");
            return None;
        }
        self.completed_preview_semantics_error =
            crate::session::check_completed_document_preview_semantics(self).err();
        let creation_date = crate::pdfutil::creation_date(&self.pdf, &self.host);
        let metadata = self.render_pdf_metadata(doc.output_name(), &creation_date);
        let gentounicode = self.eqtb.int_par(PDF_GEN_TOUNICODE_CODE) > 0;
        let omit_charset = self.eqtb.int_par(PDF_OMIT_CHARSET_CODE) != 0;
        let emit_cmaps = gentounicode && !self.state.pdf.glyph_to_unicode.is_empty();
        if gentounicode && !emit_cmaps && doc.has_fonts() {
            // `write_tounicode`: the global tree is NULL.  Warn once and
            // disable ToUnicode for this output; suppresswarningdupmap does
            // not apply to glyph warnings.
            self.pdftex_warn(b"no GlyphToUnicode entry has been inserted yet!");
        }
        let pages_attr = {
            let list = self.eqtb.toks_par(PDF_PAGES_ATTR_LOC);
            if list.is_empty() {
                None
            } else {
                let bytes = self.tokens_to_string(&list);
                if bytes.is_empty() { None } else { Some(bytes) }
            }
        };
        let result = match doc.finish_with_cache(
            &mut self.state.pdf_objects,
            emit_cmaps,
            &self.state.pdf.glyph_to_unicode,
            pages_attr.as_deref(),
            metadata,
            &mut self.pdf_font_cache,
            &self.pdf_font_attrs,
            omit_charset,
            self.host.pdf_resource_cache(),
            Some(&self.pdf_workers),
        ) {
            Ok(finished) => {
                let pending_pngs = self.pending_png_cache.drain_all();
                if !pending_pngs.is_empty() {
                    if let Some(handle) = self.host.pdf_resource_cache() {
                        if let Ok(mut cache) = handle.lock() {
                            for capture in pending_pngs {
                                if let Some((key, encoded)) = capture.resolve() {
                                    cache.insert_png_encoded(key, encoded);
                                }
                            }
                        }
                    }
                }
                let pdf_len = finished.bytes.len();
                if let Err(error) = self
                    .host
                    .publish_pdf_owned(&finished.output_name, finished.bytes)
                {
                    self.report_pdf_publish_error(&finished.output_name, &error);
                    None
                } else {
                    Some((finished.output_name, finished.pages, pdf_len))
                }
            }
            Err(e) => {
                self.pending_png_cache.clear();
                self.print_nl("");
                self.print_str("pdflatex-rs: ");
                self.print_str(&e);
                self.print_ln();
                self.history = crate::cmd::FATAL_ERROR_STOP;
                self.done = true;
                self.fatal = true;
                None
            }
        };
        self.flush_pdf_font_warnings();
        result
    }

    fn report_pdf_publish_error(&mut self, name: &str, error: &std::io::Error) {
        self.print_nl("");
        self.print_str("pdflatex-rs: cannot write ");
        self.print_str(name);
        self.print_str(": ");
        self.print_str(&error.to_string());
        self.print_ln();
        self.history = crate::cmd::FATAL_ERROR_STOP;
        self.done = true;
        self.fatal = true;
    }

    /// Drain map/subset warnings gathered by the runtime font cache.  Called
    /// after each face resolution so default-map and parser diagnostics keep
    /// their source order, and again at document end for subset warnings.
    pub(crate) fn flush_pdf_font_warnings(&mut self) {
        for event in self.pdf_font_cache.take_map_events() {
            self.print_map_event(event);
        }
        for warning in self.pdf_font_cache.take_warnings() {
            match warning.file {
                Some(file) => self.pdftex_warn_file(file.as_bytes(), warning.message.as_bytes()),
                None => self.pdftex_warn(warning.message.as_bytes()),
            }
        }
    }

    /// Print one `\pdfmapfile`/`\pdfmapline` database event in source order:
    /// `{file` before its lines, the `pdftex_warn` diagnostics, then `}`.
    pub(crate) fn print_map_event(&mut self, event: crate::pdf::font::MapEvent) {
        use crate::pdf::font::MapEvent;
        match event {
            MapEvent::BeginFile(name) => {
                self.print_char(b'{' as i32);
                for &byte in name.as_bytes() {
                    self.print_char(byte as i32);
                }
            }
            MapEvent::EndFile => self.print_char(b'}' as i32),
            MapEvent::Warning { file, message } => match file {
                Some(file) => self.pdftex_warn_file(file.as_bytes(), message.as_bytes()),
                None => self.pdftex_warn(message.as_bytes()),
            },
        }
    }

    pub fn close_files_and_terminate(&mut self) {
        if self.eqtb.int_par(TRACING_STATS_CODE) > 0 {
            self.write_log_line(" ");
            self.write_log_line("Here is how much of TeX's memory you used:");
            self.write_log_line(" 1 string out of 1000");
            self.write_log_line(" 1 string characters out of 100000");
            self.write_log_line(" 1000 words of memory out of 10000");
            self.write_log_line(" 1 multiletter control sequence out of 10007");
            self.write_log_line(" 0 words of font info for 1 font, out of 1000 for 256");
            self.write_log_line(" 0 hyphenation exceptions out of 1000");
            self.write_log_line(
                " 1i,1n,1p,1000b,100s stack positions out of 5000i,500n,10000p,40000b,5000s",
            );
        }
        // §pdftex `<Finish the PDF file>`: write committed pages and print
        // the physical page count/byte summary.  A document with no accepted
        // pages leaves no PDF file and reports `No pages of output.`.
        let pdf_summary = self.finish_pdf_output();
        if self.total_pages == 0 && !self.pdf_aborted {
            self.print_nl("");
            self.print_str("No pages of output.");
            self.print_ln();
        } else if let Some((name, pages, bytes)) = pdf_summary {
            self.print_nl("Output written on ");
            self.print_str(&name);
            self.print_str(" (");
            self.print_str(&pages.to_string());
            self.print_str(" page");
            if pages != 1 {
                self.print_char(b's' as i32);
            }
            self.print_str(", ");
            self.print_str(&bytes.to_string());
            self.print_str(" bytes).");
            self.print_ln();
        }
        self.host.flush_log();
        if self.log_opened {
            self.selector = self.selector.saturating_sub(2);
            if self.selector == TERM_ONLY {
                self.print_nl("");
                self.print_str("Transcript written on ");
                let name = self.log_name.clone();
                self.print_str(&name);
                self.print_char(b'.' as i32);
            }
        }
        self.host.flush_term();
    }
}

/// Entry point for the opt-in `pdflatex-rs preview` CLI subcommand.
pub fn run_preview_cli(args: &[String]) -> std::process::ExitCode {
    session::run_preview_cli(args)
}

/// Process entry point for `pdflatex-rs` / `lrs-vm`. Exits the process.
///
/// Keeps the one-shot [`Vm`] privately owned inside the crate so non-INITEX
/// CLI compilation can opt into copy-on-write box sublist sharing without
/// exposing raw `NodeId`s, altering public [`Vm`] paths, or affecting format
/// creation (`-ini`) and checkpoint drivers.
#[doc(hidden)]
pub fn run_cli(raw_args: &[String]) -> ! {
    let status = run_cli_inner(raw_args);
    std::process::exit(i32::from(status != std::process::ExitCode::SUCCESS))
}

fn run_cli_inner(raw_args: &[String]) -> std::process::ExitCode {
    use std::io::Write;
    use std::process::ExitCode;

    use crate::cmd::{BATCH_MODE, ERROR_STOP_MODE, NONSTOP_MODE, SCROLL_MODE};
    use crate::shellescape::{ShellEscapePolicy, ShellEscapeRequest};

    if raw_args.first().map(String::as_str) == Some("preview") {
        return session::run_preview_cli(&raw_args[1..]);
    }
    let mut interaction = ERROR_STOP_MODE;
    let mut etex = false;
    let mut ini = false;
    let mut list_primitives = false;
    let mut format: Option<String> = None;
    let mut jobname: Option<String> = None;
    let mut progname: Option<String> = None;
    let mut translate_file: Option<String> = None;
    let mut shell_escape_request = ShellEscapeRequest::Default;
    let mut restricted_shell = false;
    let mut positional: Vec<String> = Vec::new();
    let mut args = raw_args.iter().cloned();
    while let Some(arg) = args.next() {
        if arg == "--list-primitives" {
            list_primitives = true;
        } else if arg == "-ini" {
            ini = true;
        } else if arg == "-etex" {
            etex = true;
        } else if arg == "-fmt" {
            format = args.next();
        } else if let Some(name) = arg.strip_prefix("-fmt=") {
            format = Some(name.to_string());
        } else if arg == "-jobname" {
            jobname = args.next();
        } else if let Some(name) = arg.strip_prefix("-jobname=") {
            jobname = Some(name.to_string());
        } else if arg == "-progname" {
            progname = args.next();
        } else if let Some(name) = arg.strip_prefix("-progname=") {
            progname = Some(name.to_string());
        } else if arg == "-translate-file" {
            translate_file = args.next();
        } else if let Some(name) = arg.strip_prefix("-translate-file=") {
            translate_file = Some(name.to_string());
        } else if let Some(mode) = arg.strip_prefix("-interaction=") {
            interaction = match mode {
                "batchmode" => BATCH_MODE,
                "nonstopmode" => NONSTOP_MODE,
                "scrollmode" => SCROLL_MODE,
                "errorstopmode" => ERROR_STOP_MODE,
                _ => ERROR_STOP_MODE,
            };
        } else if let Some(request) = ShellEscapeRequest::from_cli(&arg) {
            // web2c keeps restrictedshell independently of shellenabledp.
            // Enable/disable aliases never clear an earlier restriction.
            restricted_shell |= request == ShellEscapeRequest::Restricted;
            shell_escape_request =
                if restricted_shell && request == ShellEscapeRequest::Unrestricted {
                    ShellEscapeRequest::Restricted
                } else {
                    request
                };
        } else if arg.starts_with('-') {
            // Ignore unknown engine options for now.
        } else {
            positional.push(arg);
        }
    }
    if list_primitives {
        let out = match crate::list_primitives::list() {
            Ok(out) => out,
            Err(error) => {
                let _ = error.write_stderr();
                return ExitCode::FAILURE;
            }
        };
        let mut stdout = std::io::stdout().lock();
        if stdout.write_all(&out).is_err() {
            return ExitCode::FAILURE;
        }
        return ExitCode::SUCCESS;
    }
    // pdfTeX's first-line convention: `pdflatex-rs '&name' file` loads NAME
    // before reading the file.
    let mut first_line = None;
    if format.is_none() && positional.first().is_some_and(|a| a.starts_with('&')) {
        let mut it = positional.into_iter();
        let spec = it.next().unwrap();
        let spec = &spec[1..];
        if let Some((name, rest)) = spec.split_once(' ') {
            format = Some(name.to_string());
            positional = it.collect();
            if !rest.trim().is_empty() {
                positional.insert(0, rest.trim().to_string());
            }
        } else {
            format = Some(spec.to_string());
            positional = it.collect();
        }
    }
    let Some(file) = positional.into_iter().next() else {
        eprintln!(
            "Usage: pdflatex-rs [-ini] [-etex] [-fmt=NAME] [-jobname=NAME] [-progname=NAME] \
             [-translate-file=FILE] [-interaction=...] [-no-shell-escape] FILE"
        );
        return ExitCode::FAILURE;
    };
    // etex.ch §53a: an INITEX run whose first input line begins with `*`
    // enters extended mode (the `*` stays on the first line for the log).
    if ini && file.starts_with('*') {
        etex = true;
    }
    if let Some(name) = &format {
        first_line = Some(format!("&{name} {file}"));
    }
    if let Some(name) = &progname {
        crate::host::set_program_name(name);
    }
    let shell_escape = match ShellEscapePolicy::new(shell_escape_request) {
        Ok(policy) => policy,
        Err(error) => {
            eprintln!("pdflatex-rs: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut vm = match Vm::new(interaction, etex) {
        Ok(vm) => vm,
        Err(error) => {
            let _ = error.write_stderr();
            return ExitCode::FAILURE;
        }
    };
    vm.set_shell_escape_policy(shell_escape);
    vm.ini = ini;
    if let Some(name) = &jobname {
        vm.job_name = name.clone();
    }
    if let Some(tcx) = &translate_file {
        vm.host.set_translate_file(tcx);
    }
    if let (Some(name), None) = (&format, &first_line) {
        if let Err(e) = vm.load_format(name) {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    }
    if vm.start_job(first_line.as_deref().unwrap_or(&file)) {
        // Enable copy-on-write box sharing after format load completes, only
        // for non-INITEX CLI compilation (never `\dump`/format creation, never
        // checkpoint drivers, and never exposing `Vm` or raw `NodeId`s).
        if !vm.ini && !vm.tracks_loaded_any() {
            vm.state.nodes.set_cow_box_sharing(true);
        }
        if !vm.fatal {
            vm.main_control();
        }
        if !vm.fatal {
            vm.final_cleanup();
        }
        vm.close_files_and_terminate();
    }
    // Pinned pdfTeX propagates `history >= error_message_issued` to the
    // process status.  A recovered TeX error therefore exits 1 even though
    // the completed PDF (including later pages) is kept; warnings stay 0 and
    // fatal errors still discard the PDF elsewhere.
    let status = if vm.exit_failure() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    };
    // The PDF and any format dump are written and closed synchronously.
    // Close the remaining file writers so their buffers are written, even
    // when TeX leaves a stream open or takes an early error path.
    vm.host.flush_term();
    drop(vm.host.log_file.take());
    vm.host.open_out.clear();

    // The one-shot process can leave engine teardown to the OS.
    std::process::exit(i32::from(status != ExitCode::SUCCESS))
}
