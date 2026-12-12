//! Narrowly scoped format representation (`tex.web` §1299-1329).
//!
//! The live [`State`] keeps `TokenList` as an `Rc` handle.  A format needs
//! to preserve sharing across the whole state (§1213 compares the macro
//! meaning pointer), so this module converts the state into an owned
//! [`FormatState`] whose token-list positions are typed [`TokenRef`]s into
//! one owned table.  Capture and resolution are explicit: no thread-local,
//! global table, or process-wide serialization mode exists.
//!
//! Every field of `State` is represented.  Capture consumes the state and
//! restores an equivalent one; this is a snapshot boundary, not a runtime
//! representation change.

use crate::ids::{TokenCapture, TokenList, TokenRef, TokenResolver, TokenTable};
use crate::token::Token;
use crate::{FileData, InputName, InputState, LexState, ParamSpan, State, TokenSource};

/// Deserialize a `Vec<u8>` via `deserialize_byte_buf` (single bounds check +
/// `memcpy` on slice-backed bincode) with `visit_seq` fallback for non-byte
/// formats.  Wire-identical to standard `Vec<u8>` in bincode (`u64` len + bytes).
pub(crate) fn de_byte_vec<'de, D>(deserializer: D) -> Result<Vec<u8>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct ByteVecVisitor;
    impl<'de> serde::de::Visitor<'de> for ByteVecVisitor {
        type Value = Vec<u8>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a byte sequence")
        }

        #[inline]
        fn visit_byte_buf<E: serde::de::Error>(self, v: Vec<u8>) -> Result<Self::Value, E> {
            Ok(v)
        }

        #[inline]
        fn visit_bytes<E: serde::de::Error>(self, v: &[u8]) -> Result<Self::Value, E> {
            Ok(v.to_vec())
        }

        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut out = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(1 << 16));
            while let Some(b) = seq.next_element()? {
                out.push(b);
            }
            Ok(out)
        }
    }
    deserializer.deserialize_byte_buf(ByteVecVisitor)
}

/// Deserialize-only wrapper for `Vec<u8>` using [`de_byte_vec`].
pub(crate) struct BulkByteVec(pub(crate) Vec<u8>);

impl<'de> serde::Deserialize<'de> for BulkByteVec {
    #[inline]
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        de_byte_vec(deserializer).map(BulkByteVec)
    }
}

/// Zero-allocation validator/skipper for `FormatState::files` (`Vec<FileData>`)
/// during ordinary `load_format_data`, where `scrub_loaded_state` always
/// discards `state.files`.  Preserves exact schema-33 wire parsing, UTF-8
/// validation on `name`/`display`, and truncation/length checks without
/// allocating any line buffers.
pub(crate) struct ValidatedSkippedFiles;

impl<'de> serde::Deserialize<'de> for ValidatedSkippedFiles {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct IgnoredUtf8Str;
        impl<'de> serde::Deserialize<'de> for IgnoredUtf8Str {
            #[inline]
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct StrSkip;
                impl<'de> serde::de::Visitor<'de> for StrSkip {
                    type Value = IgnoredUtf8Str;
                    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        f.write_str("a UTF-8 string")
                    }
                    #[inline]
                    fn visit_str<E: serde::de::Error>(self, _v: &str) -> Result<Self::Value, E> {
                        Ok(IgnoredUtf8Str)
                    }
                }
                d.deserialize_str(StrSkip)
            }
        }

        struct IgnoredByteSlice;
        impl<'de> serde::Deserialize<'de> for IgnoredByteSlice {
            #[inline]
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct BytesSkip;
                impl<'de> serde::de::Visitor<'de> for BytesSkip {
                    type Value = IgnoredByteSlice;
                    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        f.write_str("a byte slice")
                    }
                    #[inline]
                    fn visit_bytes<E: serde::de::Error>(self, _v: &[u8]) -> Result<Self::Value, E> {
                        Ok(IgnoredByteSlice)
                    }
                    #[inline]
                    fn visit_byte_buf<E: serde::de::Error>(
                        self,
                        _v: Vec<u8>,
                    ) -> Result<Self::Value, E> {
                        Ok(IgnoredByteSlice)
                    }
                    fn visit_seq<A: serde::de::SeqAccess<'de>>(
                        self,
                        mut seq: A,
                    ) -> Result<Self::Value, A::Error> {
                        while seq.next_element::<u8>()?.is_some() {}
                        Ok(IgnoredByteSlice)
                    }
                }
                d.deserialize_bytes(BytesSkip)
            }
        }

        struct IgnoredLines;
        impl<'de> serde::Deserialize<'de> for IgnoredLines {
            #[inline]
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                struct LinesSkip;
                impl<'de> serde::de::Visitor<'de> for LinesSkip {
                    type Value = IgnoredLines;
                    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        f.write_str("a sequence of file lines")
                    }
                    fn visit_seq<A: serde::de::SeqAccess<'de>>(
                        self,
                        mut seq: A,
                    ) -> Result<Self::Value, A::Error> {
                        while seq.next_element::<IgnoredByteSlice>()?.is_some() {}
                        Ok(IgnoredLines)
                    }
                }
                d.deserialize_seq(LinesSkip)
            }
        }

        #[derive(serde::Deserialize)]
        struct SkippedFileData {
            _name: IgnoredUtf8Str,
            _display: IgnoredUtf8Str,
            _lines: IgnoredLines,
            _next: usize,
        }

        struct FilesSkip;
        impl<'de> serde::de::Visitor<'de> for FilesSkip {
            type Value = ValidatedSkippedFiles;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a sequence of FileData")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Self::Value, A::Error> {
                while seq.next_element::<SkippedFileData>()?.is_some() {}
                Ok(ValidatedSkippedFiles)
            }
        }
        deserializer.deserialize_seq(FilesSkip)
    }
}

/// Format representation of [`InputState`].
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct FormatInputState {
    pub state: LexState,
    pub index: u32,
    pub start: usize,
    pub loc: usize,
    pub limit: usize,
    pub list: TokenRef,
    pub name: InputName,
    pub line: i32,
    pub eof_seen: bool,
}

impl FormatInputState {
    fn capture(
        value: InputState,
        param_tokens: &[Token],
        param_refs: &[(ParamSpan, TokenRef)],
        capture: &mut TokenCapture,
    ) -> Self {
        let InputState {
            state,
            index,
            start,
            loc,
            limit,
            source,
            name,
            line,
            eof_seen,
        } = value;
        // Runtime-only `BackedUp` and `Param` sources materialise to their
        // equivalent `TokenList`/`TokenRef` so the format representation and
        // schema are unchanged.
        let list = match source {
            TokenSource::None => capture.intern(&TokenList::default()),
            TokenSource::List(list) => capture.intern(&list),
            TokenSource::BackedUp(token) => capture.intern(&TokenList::new(vec![token])),
            TokenSource::DontExpand(token) => capture.intern(&TokenList::new(vec![
                Token::cs(crate::ids::CsId(crate::eqtb::FROZEN_DONT_EXPAND as u32)),
                token,
            ])),
            TokenSource::Param { start, end } => param_refs
                .iter()
                .rev()
                .find(|(span, _)| span.start == start && span.end == end)
                .map(|(_, id)| *id)
                .unwrap_or_else(|| capture.intern(&TokenList::from_slice(&param_tokens[start..end]))),
        };
        FormatInputState {
            state,
            index,
            start,
            loc,
            limit,
            list,
            name,
            line,
            eof_seen,
        }
    }

    fn restore(self, resolver: &TokenResolver) -> Result<InputState, String> {
        let list = resolver.resolve(self.list)?;
        let source = if self.state == LexState::TokenList {
            TokenSource::List(list)
        } else {
            TokenSource::None
        };
        Ok(InputState {
            state: self.state,
            index: self.index,
            start: self.start,
            loc: self.loc,
            limit: self.limit,
            source,
            name: self.name,
            line: self.line,
            eof_seen: self.eof_seen,
        })
    }
}

/// Format representation of [`crate::page::MarkClass`].
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct FormatMarkClass {
    pub top: Option<TokenRef>,
    pub first: Option<TokenRef>,
    pub bot: Option<TokenRef>,
    pub split_first: Option<TokenRef>,
    pub split_bot: Option<TokenRef>,
}

// The field order is the schema-33 wire order. Generate both the Serde
// snapshot representation and the slice loader from the same fields.
macro_rules! format_state {
    ($( $(#[$attr:meta])* pub $field:ident: $ty:ty $(=> $read:expr)?, )*) => {
        /// The serialized form of the whole interpreter state.
        ///
        /// Parameterized on `Files` so ordinary format loads can validate and
        /// skip the input file table without allocating its source buffers.
        #[derive(serde::Serialize, serde::Deserialize)]
        pub(crate) struct FormatStateWith<Files = Vec<FileData>> {
            $( $(#[$attr])* pub $field: $ty, )*
        }

        impl FormatStateWith<ValidatedSkippedFiles> {
            pub(crate) fn read_format(
                reader: &mut crate::dump::SliceBincodeReader<'_>,
            ) -> bincode::Result<Self> {
                Ok(Self {
                    $( $field: format_state!(@read reader $(, $read)?)?, )*
                })
            }
        }
    };
    (@read $reader:ident) => { $reader.deserialize() };
    (@read $reader:ident, $read:expr) => { $read($reader) };
}

format_state! {
    /// Owned token-list table, indexed by [`TokenRef`].
    pub token_lists: TokenTable,
    pub eqtb: crate::eqtb::FormatEqtb,
    pub nodes: crate::nodes::FormatNodeArena,
    pub nest: Vec<crate::nodes::SemanticNest>,
    pub cur_list: crate::nodes::SemanticNest,
    pub box_specs: Vec<(u8, i32)>,
    pub box_contexts: Vec<crate::nodes::BoxContext>,
    pub depth_threshold: i32,
    pub breadth_max: i32,
    pub display_prefix: Vec<u8>,
    pub font_in_short_display: crate::ids::FontId,
    /// Metric data only.  pdfTeX's per-font lp/rp/ef base bindings are C
    /// arrays outside `font_info` and `pdf_mem`; the native code tables live
    /// in `Vm::font_codes`, outside this structural snapshot and outside the
    /// public format-load state.  They therefore never become persistent
    /// just because `FontInfo` is serialized here.
    pub fonts: Vec<crate::fonts::FontInfo>,
    /// Persistent `param_base` blocks.  This pool is *inside* the format
    /// state because pdfTeX dumps each font's `param_base` index: automatic
    /// expansion aliases survive dump/load even though `pdf_font_blink` and
    /// `pdf_font_auto_expand` do not.
    pub font_param_tables: Vec<crate::fonts::FontParamTable>,
    /// Source `char_base[f]` identity.  Entry `i` is the first font whose
    /// character-info block font `i` shares, or `i` itself when it owns a
    /// fresh block.  `store_fmt_file` dumps the raw `char_base` offsets, so
    /// this explicit owner graph is persistent format state.  Unlike equal
    /// names or values, it proves the source alias; restore rejects an owner
    /// that is not an earlier font.
    pub font_char_aliases: Vec<u32>,
    pub hyph: crate::hyph::HyphState => crate::hyph::HyphState::read_format,
    pub param_stack: Vec<TokenRef>,
    pub cond: crate::cond::CondStack,
    pub shown_mode: i32,
    pub is_in_csname: bool,
    pub pdf: crate::pdfstate::PdfState,
    /// pdfTeX dumps `obj_tab`, `pdf_mem`, `pdf_obj_count` and `pdf_last_obj`
    /// (`pdftex.web:33236-33290`).  Only the typed raw-object table and its
    /// number sequence persist; emitted bodies and written flags do not.
    pub pdf_objects: crate::pdf::object::PdfObjectTable,
    /// `dumpimagemeta`/`undumpimagemeta`: the source image table metadata and
    /// counters.  File bytes are reopened at load and never pixels/dumped.
    pub pdf_images: crate::pdf::image::ImageTable,
    pub input_stack: Vec<FormatInputState>,
    pub buffer: Vec<u8>,
    pub first: usize,
    pub in_open: usize,
    pub files: Files,
    pub pseudo_files: Vec<Vec<Vec<u8>>>,
    pub read_open: [u8; 17],
    pub open_parens: usize,
    pub force_eof: bool,
    pub par_loc: crate::ids::CsId,
    pub temp_head: Vec<Token>,
    pub pstack: Vec<Vec<Token>>,
    pub cur_val: crate::scan::FormatScannedValue,
    pub cur_order: u8,
    pub radix: u8,
    pub align_state: i32,
    pub align_stack: Vec<crate::align::AlignStackLevel>,
    pub preamble: Option<crate::ids::NodeId>,
    pub cur_align: Option<crate::ids::NodeId>,
    pub cur_span: Option<crate::ids::NodeId>,
    pub cur_loop: Option<crate::ids::NodeId>,
    pub cur_head: Option<crate::ids::NodeId>,
    pub cur_tail: Option<crate::ids::NodeId>,
    pub scanner_status: u8,
    pub warning_index: crate::ids::CsId,
    pub long_state: u16,
    pub name_in_progress: bool,
    pub cur_cmd: u16,
    pub cur_chr: i32,
    pub cur_cs: crate::ids::CsId,
    pub cur_tok: Token,
    pub mode: i32,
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
    pub format_ident: String,
    pub first_input_line: Vec<u8>,
    pub etex: bool,
    pub startup_done: bool,
    pub after_token: Option<Token>,
    pub dead_cycles: i32,
    pub total_pages: i32,
    pub output_active: bool,
    pub pack_begin_line: i32,
    pub adjust_active: bool,
    pub adjust_head: Option<crate::ids::NodeId>,
    pub adjust_tail: Option<crate::ids::NodeId>,
    pub page_head: Option<crate::ids::NodeId>,
    pub page_tail: Option<crate::ids::NodeId>,
    pub page_contents: u8,
    pub page_goal: i32,
    pub page_total: i32,
    pub page_depth: i32,
    pub page_stretch: [i32; 4],
    pub page_shrink: i32,
    pub page_max_depth: i32,
    pub best_page_break: Option<crate::ids::NodeId>,
    pub least_page_cost: i32,
    pub best_size: i32,
    pub page_ins: Vec<crate::page::PageInsClass>,
    pub hold_head: Option<crate::ids::NodeId>,
    pub hold_tail: Option<crate::ids::NodeId>,
    pub top_mark: Option<TokenRef>,
    pub first_mark: Option<TokenRef>,
    pub bot_mark: Option<TokenRef>,
    pub mark_classes: Vec<(u16, FormatMarkClass)>,
    pub insert_stack: Vec<u16>,
    pub last_penalty: i32,
    pub last_kern: i32,
    pub last_glue: Option<crate::eqtb::GlueSpec>,
    pub last_node_type: i32,
    pub last_badness: i32,
    pub insert_penalties: i32,
    pub mag_set: i32,
    pub split_first_mark: Option<TokenRef>,
    pub split_bot_mark: Option<TokenRef>,
}

/// Full schema-33 format snapshot retaining all `files` entries.
pub(crate) type FormatState = FormatStateWith<Vec<FileData>>;

impl FormatState {
    /// Convert a live state into its owned format representation.
    ///
    /// Table ids are assigned in the fixed sequence below, so the same state
    /// always produces the same file.
    pub(crate) fn capture(state: State) -> FormatState {
        let State {
            eqtb,
            nodes,
            nest,
            cur_list,
            box_specs,
            box_contexts,
            depth_threshold,
            breadth_max,
            display_prefix,
            font_in_short_display,
            fonts,
            font_param_tables,
            hyph,
            param_stack,
            param_tokens,
            cond,
            shown_mode,
            is_in_csname,
            pdf,
            pdf_objects,
            pdf_images,
            pdf_image_data: _,
            pdf_imports: _,
            input_stack,
            buffer,
            first,
            in_open,
            files,
            pseudo_files,
            read_open,
            open_parens,
            force_eof,
            par_loc,
            temp_head,
            pstack,
            cur_val,
            cur_order,
            radix,
            align_state,
            align_stack,
            preamble,
            cur_align,
            cur_span,
            cur_loop,
            cur_head,
            cur_tail,
            scanner_status,
            warning_index,
            long_state,
            name_in_progress,
            cur_cmd,
            cur_chr,
            cur_cs,
            cur_tok,
            mode,
            interaction,
            history,
            error_count,
            help_line,
            help_ptr,
            use_err_help,
            long_help_seen,
            deletions_allowed,
            done,
            fatal,
            selector,
            old_setting,
            term_offset,
            file_offset,
            tally,
            max_print_line,
            error_line,
            half_error_line,
            trick_buf,
            trick_count,
            first_count,
            string_buf,
            context_l,
            log_name,
            log_opened,
            job_name,
            format_ident,
            first_input_line,
            etex,
            startup_done,
            after_token,
            dead_cycles,
            total_pages,
            output_active,
            pack_begin_line,
            adjust_active,
            adjust_head,
            adjust_tail,
            page_head,
            page_tail,
            page_contents,
            page_goal,
            page_total,
            page_depth,
            page_stretch,
            page_shrink,
            page_max_depth,
            best_page_break,
            least_page_cost,
            best_size,
            page_ins,
            hold_head,
            hold_tail,
            top_mark,
            first_mark,
            bot_mark,
            mark_classes,
            insert_stack,
            last_penalty,
            last_kern,
            last_glue,
            last_node_type,
            last_badness,
            insert_penalties,
            mag_set,
            split_first_mark,
            split_bot_mark,
        } = state;

        let mut capture = TokenCapture::new();
        // Raw object definitions are expanded token lists, so capture them
        // into the same ownership table as every other token-bearing field.
        // No `Rc` address or rendered byte string crosses the format
        // boundary.
        let pdf_objects = pdf_objects.capture_table(&mut capture);
        let pdf_images = pdf_images.capture_table();
        let eqtb = eqtb.capture_format(&mut capture);
        let nodes = nodes.capture_format(&mut capture);
        let mut param_refs = Vec::with_capacity(param_stack.len());
        let param_stack = param_stack
            .iter()
            .map(|&span| {
                let id = capture.intern(&TokenList::from_slice(&param_tokens[span.start..span.end]));
                param_refs.push((span, id));
                id
            })
            .collect();
        let input_stack = input_stack
            .into_iter()
            .map(|state| FormatInputState::capture(state, &param_tokens, &param_refs, &mut capture))
            .collect();
        let cur_val = cur_val.capture_format(&mut capture);
        let split_first_mark = split_first_mark.as_ref().map(|list| capture.intern(list));
        let split_bot_mark = split_bot_mark.as_ref().map(|list| capture.intern(list));
        let top_mark = top_mark.as_ref().map(|list| capture.intern(list));
        let first_mark = first_mark.as_ref().map(|list| capture.intern(list));
        let bot_mark = bot_mark.as_ref().map(|list| capture.intern(list));
        let mark_classes = mark_classes
            .into_iter()
            .map(|(class, marks)| {
                (
                    class,
                    FormatMarkClass {
                        top: marks.top.as_ref().map(|list| capture.intern(list)),
                        first: marks.first.as_ref().map(|list| capture.intern(list)),
                        bot: marks.bot.as_ref().map(|list| capture.intern(list)),
                        split_first: marks.split_first.as_ref().map(|list| capture.intern(list)),
                        split_bot: marks.split_bot.as_ref().map(|list| capture.intern(list)),
                    },
                )
            })
            .collect();

        // Capture the source `char_base` identity before the font vector is
        // moved into the format.  Owners are first occurrences, so restore can
        // reject anything but an explicit earlier alias.
        let mut char_owners: std::collections::HashMap<usize, u32> =
            std::collections::HashMap::new();
        let font_char_aliases = fonts
            .iter()
            .enumerate()
            .map(|(index, font)| {
                *char_owners
                    .entry(font.char_info.identity())
                    .or_insert(index as u32)
            })
            .collect();

        FormatState {
            token_lists: capture.into_table(),
            eqtb,
            nodes,
            nest,
            cur_list,
            box_specs,
            box_contexts,
            depth_threshold,
            breadth_max,
            display_prefix,
            font_in_short_display,
            fonts,
            font_param_tables,
            font_char_aliases,
            hyph,
            param_stack,
            cond,
            shown_mode,
            is_in_csname,
            pdf,
            pdf_objects,
            pdf_images,
            input_stack,
            buffer,
            first,
            in_open,
            files,
            pseudo_files,
            read_open,
            open_parens,
            force_eof,
            par_loc,
            temp_head,
            pstack,
            cur_val,
            cur_order,
            radix,
            align_state,
            align_stack,
            preamble,
            cur_align,
            cur_span,
            cur_loop,
            cur_head,
            cur_tail,
            scanner_status,
            warning_index,
            long_state,
            name_in_progress,
            cur_cmd,
            cur_chr,
            cur_cs,
            cur_tok,
            mode,
            interaction,
            history,
            error_count,
            help_line,
            help_ptr,
            use_err_help,
            long_help_seen,
            deletions_allowed,
            done,
            fatal,
            selector,
            old_setting,
            term_offset,
            file_offset,
            tally,
            max_print_line,
            error_line,
            half_error_line,
            trick_buf,
            trick_count,
            first_count,
            string_buf,
            context_l,
            log_name,
            log_opened,
            job_name,
            format_ident,
            first_input_line,
            etex,
            startup_done,
            after_token,
            dead_cycles,
            total_pages,
            output_active,
            pack_begin_line,
            adjust_active,
            adjust_head,
            adjust_tail,
            page_head,
            page_tail,
            page_contents,
            page_goal,
            page_total,
            page_depth,
            page_stretch,
            page_shrink,
            page_max_depth,
            best_page_break,
            least_page_cost,
            best_size,
            page_ins,
            hold_head,
            hold_tail,
            top_mark,
            first_mark,
            bot_mark,
            mark_classes,
            insert_stack,
            last_penalty,
            last_kern,
            last_glue,
            last_node_type,
            last_badness,
            insert_penalties,
            mag_set,
            split_first_mark,
            split_bot_mark,
        }
    }

    /// Rebuild the live state, sharing one `Rc` per table entry.
    pub(crate) fn restore(self) -> Result<State, String> {
        let mut this = self;
        let files = std::mem::take(&mut this.files);
        this.restore_with_files(files)
    }
}

impl FormatStateWith<ValidatedSkippedFiles> {
    /// Rebuild the live state for `load_format_data`, where `scrub_loaded_state`
    /// discards `files` immediately after restore.
    pub(crate) fn restore_scrubbed(self) -> Result<State, String> {
        self.restore_with_files(Vec::new())
    }
}

impl<Files> FormatStateWith<Files> {
    fn restore_with_files(mut self, files: Vec<FileData>) -> Result<State, String> {
        let resolver = TokenResolver::new(self.token_lists);
        let eqtb = crate::eqtb::Eqtb::restore_format(self.eqtb, &resolver)?;
        let nodes = crate::nodes::NodeArena::restore_format(self.nodes, &resolver)?;
        // `clang` is runtime-only and serde-skipped to keep format bytes
        // stable; reconstruct it for structural snapshots.  Ordinary format
        // loads scrub `cur_list`/`nest` immediately after this returns.
        self.cur_list.recover_clang(&nodes);
        for level in &mut self.nest {
            level.recover_clang(&nodes);
        }
        let pdf_objects = crate::pdf::object::ObjectStore::from_table(self.pdf_objects, &resolver)?;
        // Source `undumpimagemeta` reopens every image file after restoring
        // its dumped metadata; missing/replaced files are typed load errors.
        let (pdf_images, image_bytes, loaded_pdf_sources) =
            crate::pdf::image::ImageStore::from_table(
                self.pdf_images,
                eqtb.int_par(crate::eqtb::PDF_MAJOR_VERSION_CODE),
                eqtb.int_par(crate::eqtb::PDF_MINOR_VERSION_CODE),
                eqtb.int_par(crate::eqtb::PDF_INCLUSION_ERRORLEVEL_CODE),
            )
            .map_err(|e| String::from_utf8_lossy(&e.message_bytes()).into_owned())?;
        // Source `obj_xform_box`/`pdf_mem` point into dumped TeX node memory.
        // Valid formats always resolve; an invalid persisted form/image graph
        // is a typed error before any reference can reach a stale slot.
        pdf_objects.validate_form_graph(&nodes)?;
        pdf_objects.validate_image_graph(&nodes, &pdf_images)?;
        let pdf_image_data = image_bytes
            .into_iter()
            .enumerate()
            .map(|(index, bytes)| (index, bytes))
            .collect();
        let mut param_tokens = Vec::new();
        let mut param_stack = Vec::with_capacity(self.param_stack.len());
        for list_ref in self.param_stack {
            let list = resolver.resolve(list_ref)?;
            let start = param_tokens.len();
            param_tokens.extend_from_slice(list.as_slice());
            let end = param_tokens.len();
            param_stack.push(ParamSpan { start, end });
        }
        let input_stack = self
            .input_stack
            .into_iter()
            .map(|state| state.restore(&resolver))
            .collect::<Result<Vec<_>, _>>()?;
        let cur_val = crate::scan::ScannedValue::restore_format(self.cur_val, &resolver)?;
        let split_first_mark = self
            .split_first_mark
            .map(|id| resolver.resolve(id))
            .transpose()?;
        let split_bot_mark = self
            .split_bot_mark
            .map(|id| resolver.resolve(id))
            .transpose()?;
        let top_mark = self.top_mark.map(|id| resolver.resolve(id)).transpose()?;
        let first_mark = self.first_mark.map(|id| resolver.resolve(id)).transpose()?;
        let bot_mark = self.bot_mark.map(|id| resolver.resolve(id)).transpose()?;
        let mut mark_classes = std::collections::BTreeMap::new();
        for (class, marks) in self.mark_classes {
            mark_classes.insert(
                class,
                crate::page::MarkClass {
                    top: marks.top.map(|id| resolver.resolve(id)).transpose()?,
                    first: marks.first.map(|id| resolver.resolve(id)).transpose()?,
                    bot: marks.bot.map(|id| resolver.resolve(id)).transpose()?,
                    split_first: marks
                        .split_first
                        .map(|id| resolver.resolve(id))
                        .transpose()?,
                    split_bot: marks.split_bot.map(|id| resolver.resolve(id)).transpose()?,
                },
            );
        }

        // Reconstruct the source `char_base` identities captured above.  The
        // owners are explicit indices, never value equality: an automatic
        // expansion variant keeps the base's block while a real TFM keeps its
        // own.  A corrupt table is a typed load error, not an out-of-bounds
        // panic or a guessed alias.
        if self.font_char_aliases.len() != self.fonts.len() {
            return Err(format!(
                "font character-info alias table has {} entries for {} fonts",
                self.font_char_aliases.len(),
                self.fonts.len()
            ));
        }
        for (index, font) in self.fonts.iter().enumerate() {
            if font.char_info.len() != 256 {
                return Err(format!(
                    "font {index} has {} character-info words, expected 256",
                    font.char_info.len()
                ));
            }
            let owner = self.font_char_aliases[index] as usize;
            if owner > index || owner >= self.fonts.len() {
                return Err(format!(
                    "font {index} names character-info owner {owner}, not an earlier font"
                ));
            }
        }
        let mut fonts = self.fonts;
        for index in 0..fonts.len() {
            let owner = self.font_char_aliases[index] as usize;
            if owner != index {
                let (earlier, later) = fonts.split_at_mut(index);
                later[0].char_info = earlier[owner].char_info.shared();
            }
        }

        Ok(State {
            eqtb,
            nodes,
            nest: self.nest,
            cur_list: self.cur_list,
            box_specs: self.box_specs,
            box_contexts: self.box_contexts,
            depth_threshold: self.depth_threshold,
            breadth_max: self.breadth_max,
            display_prefix: self.display_prefix,
            font_in_short_display: self.font_in_short_display,
            fonts: fonts,
            font_param_tables: self.font_param_tables,
            hyph: self.hyph,
            param_stack,
            param_tokens,
            cond: self.cond,
            shown_mode: self.shown_mode,
            is_in_csname: self.is_in_csname,
            pdf: self.pdf,
            pdf_objects,
            pdf_images,
            pdf_image_data,
            pdf_imports: crate::pdf::import::SourceCache::from_loaded(loaded_pdf_sources),
            input_stack,
            buffer: self.buffer,
            first: self.first,
            in_open: self.in_open,
            files,
            pseudo_files: self.pseudo_files,
            read_open: self.read_open,
            open_parens: self.open_parens,
            force_eof: self.force_eof,
            par_loc: self.par_loc,
            temp_head: self.temp_head,
            pstack: self.pstack,
            cur_val,
            cur_order: self.cur_order,
            radix: self.radix,
            align_state: self.align_state,
            align_stack: self.align_stack,
            preamble: self.preamble,
            cur_align: self.cur_align,
            cur_span: self.cur_span,
            cur_loop: self.cur_loop,
            cur_head: self.cur_head,
            cur_tail: self.cur_tail,
            scanner_status: self.scanner_status,
            warning_index: self.warning_index,
            long_state: self.long_state,
            name_in_progress: self.name_in_progress,
            cur_cmd: self.cur_cmd,
            cur_chr: self.cur_chr,
            cur_cs: self.cur_cs,
            cur_tok: self.cur_tok,
            mode: self.mode,
            interaction: self.interaction,
            history: self.history,
            error_count: self.error_count,
            help_line: self.help_line,
            help_ptr: self.help_ptr,
            use_err_help: self.use_err_help,
            long_help_seen: self.long_help_seen,
            deletions_allowed: self.deletions_allowed,
            done: self.done,
            fatal: self.fatal,
            selector: self.selector,
            old_setting: self.old_setting,
            term_offset: self.term_offset,
            file_offset: self.file_offset,
            tally: self.tally,
            max_print_line: self.max_print_line,
            error_line: self.error_line,
            half_error_line: self.half_error_line,
            trick_buf: self.trick_buf,
            trick_count: self.trick_count,
            first_count: self.first_count,
            string_buf: self.string_buf,
            context_l: self.context_l,
            log_name: self.log_name,
            log_opened: self.log_opened,
            job_name: self.job_name,
            format_ident: self.format_ident,
            first_input_line: self.first_input_line,
            etex: self.etex,
            startup_done: self.startup_done,
            after_token: self.after_token,
            dead_cycles: self.dead_cycles,
            total_pages: self.total_pages,
            output_active: self.output_active,
            pack_begin_line: self.pack_begin_line,
            adjust_active: self.adjust_active,
            adjust_head: self.adjust_head,
            adjust_tail: self.adjust_tail,
            page_head: self.page_head,
            page_tail: self.page_tail,
            page_contents: self.page_contents,
            page_goal: self.page_goal,
            page_total: self.page_total,
            page_depth: self.page_depth,
            page_stretch: self.page_stretch,
            page_shrink: self.page_shrink,
            page_max_depth: self.page_max_depth,
            best_page_break: self.best_page_break,
            least_page_cost: self.least_page_cost,
            best_size: self.best_size,
            page_ins: self.page_ins,
            hold_head: self.hold_head,
            hold_tail: self.hold_tail,
            top_mark,
            first_mark,
            bot_mark,
            mark_classes,
            insert_stack: self.insert_stack,
            last_penalty: self.last_penalty,
            last_kern: self.last_kern,
            last_glue: self.last_glue,
            last_node_type: self.last_node_type,
            last_badness: self.last_badness,
            insert_penalties: self.insert_penalties,
            mag_set: self.mag_set,
            split_first_mark,
            split_bot_mark,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vm;
    use crate::ids::{FontId, TokenList};

    #[test]
    fn backed_up_token_survives_structural_snapshot_as_one_token_list() {
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let token = crate::token::Token::other(b'x');
        vm.cur_tok = token;
        vm.back_input();
        assert_eq!(vm.cur_input().backed_up_token(), Some(token));

        let format = FormatState::capture(vm.state);
        let state = format.restore().unwrap();
        let level = state.input_stack.last().expect("backed-up level");
        assert_eq!(level.index, crate::token::BACKED_UP);
        assert_eq!(level.backed_up_token(), None);
        assert_eq!(level.token_list_len(), 1);
        assert_eq!(level.token_list_get(0), Some(token));
        assert_eq!(level.loc, 0);
    }

    #[test]
    fn persistent_font_param_aliases_survive_a_structural_snapshot() {
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let mut info = crate::fonts::FontInfo::null();
        info.name = "base".to_string();
        info.id_text = "base".to_string();
        let base = vm.install_parsed_font(crate::fonts::ParsedFont {
            info,
            params: vec![0, 1, 2, 3, 4, 5, 6],
        });
        vm.font_expand.entry(base).auto_expand = true;
        let expanded = vm.auto_expand_font(base, 20);
        vm.copy_expand_params(expanded, base, 20);
        vm.set_font_param(base.0 as usize, 5, 777);
        let table = vm.font(base).param_table;
        assert_eq!(vm.font(expanded).param_table, table);

        // The interword glue cache is per font, not per shared parameter
        // table: filling it after the auto variant was created must not
        // propagate, and the snapshot must preserve that difference next to
        // the shared `param_base` identity.
        let base_glue = vm.interword_font_glue(base);
        assert_eq!(vm.font(base).font_glue, Some(base_glue));
        assert_eq!(vm.font(expanded).font_glue, None);

        let format = FormatState::capture(vm.state);
        let state = format.restore().unwrap();
        assert_eq!(state.fonts[base.0 as usize].param_table, table);
        assert_eq!(state.fonts[expanded.0 as usize].param_table, table);
        assert_eq!(state.font_param_values(base).unwrap()[5], 777);
        assert_eq!(state.font_param_values(expanded).unwrap()[5], 777);
        assert_eq!(state.fonts[base.0 as usize].font_glue, Some(base_glue));
        assert_eq!(state.fonts[expanded.0 as usize].font_glue, None);
    }

    #[test]
    fn automatic_expansion_char_info_alias_survives_a_structural_snapshot() {
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let mut info = crate::fonts::FontInfo::null();
        info.name = "base".to_string();
        info.id_text = "base".to_string();
        info.bc = b'a';
        info.ec = b'a';
        info.widths = vec![0, 100];
        info.char_info.set(
            b'a',
            crate::fonts::CharInfo {
                width_index: 1,
                tag: crate::fonts::LIG_TAG,
                ..crate::fonts::CharInfo::default()
            },
        );
        let base = vm.install_parsed_font(crate::fonts::ParsedFont {
            info,
            params: vec![0, 1, 2, 3, 4, 5, 6],
        });
        vm.font_expand.entry(base).auto_expand = true;
        let expanded = vm.auto_expand_font(base, 20);
        vm.copy_expand_params(expanded, base, 20);

        // A real TFM installed alongside keeps an independent block.
        let mut fresh = crate::fonts::FontInfo::null();
        fresh.name = "fresh".to_string();
        fresh.id_text = "fresh".to_string();
        fresh.bc = b'a';
        fresh.ec = b'a';
        fresh.widths = vec![0, 100];
        fresh.char_info.set(
            b'a',
            crate::fonts::CharInfo {
                width_index: 1,
                tag: crate::fonts::LIG_TAG,
                ..crate::fonts::CharInfo::default()
            },
        );
        let fresh = vm.install_parsed_font(crate::fonts::ParsedFont {
            info: fresh,
            params: vec![0; 7],
        });

        let format = FormatState::capture(vm.state);
        let mut state = format.restore().unwrap();
        // The explicit owner table restored the source `char_base` alias.
        state.fonts[expanded.0 as usize].set_tag_code(b'a', -1);
        assert_eq!(state.fonts[base.0 as usize].get_tag_code(b'a'), 0);
        state.fonts[base.0 as usize]
            .char_info
            .with_mut(b'a', |info| info.tag = crate::fonts::LIG_TAG);
        state.fonts[base.0 as usize].set_tag_code(b'a', -1);
        assert_eq!(state.fonts[expanded.0 as usize].get_tag_code(b'a'), 0);
        // The fresh real TFM stayed independent in both directions.
        assert_eq!(state.fonts[fresh.0 as usize].get_tag_code(b'a'), 1);
    }

    #[test]
    fn corrupt_character_info_owner_is_a_typed_restore_error() {
        let vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let mut format = FormatState::capture(vm.state);
        format.font_char_aliases[0] = 7;
        let error = format.restore().err().expect("bad owner must fail");
        assert!(
            error.contains("names character-info owner 7, not an earlier font"),
            "unexpected diagnostic: {error}"
        );

        let vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let mut format = FormatState::capture(vm.state);
        format.font_char_aliases.clear();
        let error = format.restore().err().expect("short alias table must fail");
        assert!(
            error.contains("font character-info alias table has 0 entries for 1 fonts"),
            "unexpected diagnostic: {error}"
        );
    }

    #[test]
    fn equal_content_token_registers_stay_distinct_across_a_snapshot() {
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let first = TokenList::new(vec![Token::letter(b'x')]);
        let second = TokenList::new(vec![Token::letter(b'x')]);
        vm.eqtb.assign_toks_reg(0, first, true);
        vm.eqtb.assign_toks_reg(1, second, true);
        let format = FormatState::capture(vm.state);
        let state = format.restore().unwrap();
        assert!(
            !state
                .eqtb
                .toks_regs
                .get(0)
                .ptr_eq(&state.eqtb.toks_regs.get(1))
        );
    }

    #[test]
    fn aliased_token_registers_share_after_a_snapshot() {
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let list = TokenList::new(vec![Token::letter(b'y')]);
        vm.eqtb.assign_toks_reg(0, list.clone(), true);
        vm.eqtb.assign_toks_reg(1, list, true);
        let format = FormatState::capture(vm.state);
        let state = format.restore().unwrap();
        assert!(
            state
                .eqtb
                .toks_regs
                .get(0)
                .ptr_eq(&state.eqtb.toks_regs.get(1))
        );
    }

    #[test]
    fn paragraph_language_cache_is_recovered_across_a_structural_snapshot() {
        use crate::eqtb::LANGUAGE_CODE;
        use crate::nodes::{Node, Whatsit};

        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        vm.eqtb.set_int_par(LANGUAGE_CODE, 3);
        vm.new_graf(false);
        assert_eq!(vm.cur_list.clang, 3);
        assert_eq!(vm.cur_list.prev_graf % 65_536, 3);

        // A saved hmode level recovers from its `prev_graf` bits, while a
        // nested restricted level recovers from its own language whatsit.
        vm.push_nest();
        vm.mode = -crate::cmd::HMODE;
        vm.cur_list.mode = vm.mode;
        let w = vm.nodes.alloc(Node::Whatsit(Whatsit::Language {
            number: 4,
            left_hyphen_min: 1,
            right_hyphen_min: 1,
        }));
        vm.tail_append(w);
        vm.cur_list.clang = 4;

        let format = FormatState::capture(vm.state);
        let state = format.restore().unwrap();
        assert_eq!(state.nest.last().unwrap().clang, 3);
        assert_eq!(state.cur_list.clang, 4);
    }

    #[test]
    fn special_whatsits_keep_late_and_shared_tokens_across_a_snapshot() {
        use crate::nodes::{BoxNode, Node, Whatsit};

        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let tokens = TokenList::new(vec![Token::letter(b's')]);
        let late = vm.nodes.alloc(Node::Whatsit(Whatsit::Special {
            late: true,
            tokens: tokens.clone(),
        }));
        let early = vm.nodes.alloc(Node::Whatsit(Whatsit::Special {
            late: false,
            tokens,
        }));
        vm.nodes.set_link(late, Some(early));
        let boxed = vm.nodes.alloc(Node::HList(BoxNode {
            list: Some(late),
            ..BoxNode::empty(0)
        }));
        vm.eqtb.assign_box_reg(7, Some(boxed), true);

        let bytes = bincode::serialize(&FormatState::capture(vm.state)).unwrap();
        let format: FormatState = bincode::deserialize(&bytes).unwrap();
        let state = format.restore().unwrap();
        let Some(Node::HList(boxed)) = state.nodes.get(state.eqtb.box_regs.get(7).unwrap()) else {
            panic!("special box did not survive");
        };
        let Some(Node::Whatsit(Whatsit::Special {
            late: true,
            tokens: late_tokens,
        })) = boxed.list.and_then(|id| state.nodes.get(id))
        else {
            panic!("late special did not survive");
        };
        let Some(Node::Whatsit(Whatsit::Special {
            late: false,
            tokens: early_tokens,
        })) = state
            .nodes
            .link(boxed.list.unwrap())
            .and_then(|id| state.nodes.get(id))
        else {
            panic!("early special did not survive");
        };
        assert!(late_tokens.ptr_eq(early_tokens));
        assert_eq!(late_tokens.as_slice(), &[Token::letter(b's')][..]);
    }

    #[test]
    fn margin_kern_node_keeps_owned_character_identity_across_a_snapshot() {
        use crate::nodes::{BoxNode, MarginSide, Node};

        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let kern = vm.nodes.alloc(Node::MarginKern {
            width: -655_361,
            font: FontId::NULL,
            character: b'.',
            side: MarginSide::Left,
        });
        let boxed = vm.nodes.alloc(Node::HList(BoxNode {
            list: Some(kern),
            ..BoxNode::empty(0)
        }));
        vm.eqtb.assign_box_reg(7, Some(boxed), true);

        let bytes = bincode::serialize(&FormatState::capture(vm.state)).unwrap();
        let format: FormatState = bincode::deserialize(&bytes).unwrap();
        let state = format.restore().unwrap();
        let Some(Node::HList(boxed)) = state.nodes.get(state.eqtb.box_regs.get(7).unwrap()) else {
            panic!("margin-kern box did not survive");
        };
        let Some(Node::MarginKern {
            width,
            font,
            character,
            side,
        }) = boxed.list.and_then(|id| state.nodes.get(id))
        else {
            panic!("margin-kern node did not survive");
        };
        assert_eq!(*width, -655_361);
        assert_eq!(*font, FontId::NULL);
        assert_eq!(*character, b'.');
        assert_eq!(*side, MarginSide::Left);
    }

    #[test]
    fn leader_nodes_and_an_open_leader_context_survive_a_snapshot() {
        use crate::eqtb::GlueSpec;
        use crate::nodes::{A_LEADERS, BoxContext, BoxNode, LeaderKind, Node};

        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let rule = vm.nodes.alloc(Node::Rule {
            width: crate::nodes::NULL_FLAG, // running width, preserved verbatim
            height: 4,
            depth: 5,
        });
        let glue = vm.nodes.alloc(Node::Glue {
            spec: GlueSpec {
                width: 100,
                stretch: 20,
                stretch_order: 1,
                ..GlueSpec::default()
            },
            subtype: A_LEADERS,
            leader: Some(rule),
        });
        let boxed = vm.nodes.alloc(Node::HList(BoxNode {
            list: Some(glue),
            ..BoxNode::empty(200)
        }));
        vm.eqtb.assign_box_reg(7, Some(boxed), true);
        // A structural snapshot may be taken from a live box construction in
        // tests; ordinary `\dump` forbids any open group, so this context is
        // never serialized into a real `.lfmt`.
        vm.box_contexts.push(BoxContext::Leader {
            kind: LeaderKind::Centered,
        });
        vm.box_contexts.push(BoxContext::ShipOut);

        let bytes = bincode::serialize(&FormatState::capture(vm.state)).unwrap();
        let format: FormatState = bincode::deserialize(&bytes).unwrap();
        let state = format.restore().unwrap();
        assert_eq!(
            state.box_contexts,
            vec![
                BoxContext::Leader {
                    kind: LeaderKind::Centered
                },
                BoxContext::ShipOut,
            ]
        );
        let Some(boxed) = state.eqtb.box_regs.get(7) else {
            panic!("leader box register did not survive");
        };
        let Some(Node::HList(b)) = state.nodes.get(boxed) else {
            panic!("box register lost its HList");
        };
        let glue = b.list.expect("box lost its leader glue");
        let Some(Node::Glue {
            spec,
            subtype,
            leader: Some(leader),
        }) = state.nodes.get(glue)
        else {
            panic!("leader association did not survive");
        };
        assert_eq!(*subtype, A_LEADERS);
        assert_eq!(spec.stretch_order, 1);
        assert!(matches!(
            state.nodes.get(*leader),
            Some(Node::Rule {
                width: crate::nodes::NULL_FLAG,
                height: 4,
                depth: 5
            })
        ));
    }

    #[test]
    fn vsplit_marks_keep_their_alias_across_a_snapshot() {
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let list = TokenList::new(vec![Token::letter(b'm')]);
        vm.split_first_mark = Some(list.clone());
        vm.split_bot_mark = Some(list);
        let bytes = bincode::serialize(&FormatState::capture(vm.state)).unwrap();
        let format: FormatState = bincode::deserialize(&bytes).unwrap();
        let state = format.restore().unwrap();
        let first = state.split_first_mark.as_ref().unwrap();
        let bot = state.split_bot_mark.as_ref().unwrap();
        assert!(first.ptr_eq(bot));
        assert_eq!(first.as_slice(), &[Token::letter(b'm')][..]);
    }

    #[test]
    fn live_page_state_and_mark_aliases_survive_a_snapshot() {
        use crate::nodes::{BoxNode, Node};
        use crate::page::PageInsClass;

        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let page_box = vm.nodes.alloc(Node::HList(BoxNode::empty(65536)));
        let ins_list = vm.nodes.alloc(Node::HList(BoxNode::empty(32768)));
        let held = vm.nodes.alloc(Node::Ins {
            subtype: 3,
            float_cost: 100,
            height: 32768,
            depth: 0,
            split_top: crate::eqtb::GlueSpec::default(),
            list: Some(ins_list),
        });
        vm.page_head = Some(page_box);
        vm.page_tail = Some(page_box);
        vm.page_contents = crate::nodes::PAGE_BOX_THERE;
        vm.page_goal = 20 * 65536;
        vm.page_total = 5 * 65536;
        vm.page_depth = 1 * 65536;
        vm.best_page_break = Some(page_box);
        vm.best_size = 20 * 65536;
        vm.page_ins.push(PageInsClass {
            subtype: 3,
            split_up: true,
            height: 32768,
            last_ins_ptr: Some(held),
            best_ins_ptr: Some(held),
            broken_ptr: Some(page_box),
            broken_ins: Some(held),
        });
        vm.hold_head = Some(held);
        vm.hold_tail = Some(held);
        vm.insert_stack.push(3);
        let mark = TokenList::new(vec![Token::letter(b'm')]);
        vm.top_mark = Some(mark.clone());
        vm.first_mark = Some(mark.clone());
        vm.bot_mark = Some(mark.clone());
        vm.mark_classes.insert(
            1,
            crate::page::MarkClass {
                top: Some(mark.clone()),
                first: Some(mark.clone()),
                bot: Some(mark.clone()),
                split_first: Some(mark.clone()),
                split_bot: Some(mark.clone()),
            },
        );

        let bytes = bincode::serialize(&FormatState::capture(vm.state)).unwrap();
        let format: FormatState = bincode::deserialize(&bytes).unwrap();
        let state = format.restore().unwrap();

        assert_eq!(state.page_head, Some(page_box));
        assert_eq!(state.page_tail, Some(page_box));
        assert_eq!(state.best_page_break, Some(page_box));
        assert_eq!(state.page_contents, crate::nodes::PAGE_BOX_THERE);
        assert_eq!(state.page_ins.len(), 1);
        assert_eq!(state.page_ins[0].subtype, 3);
        assert_eq!(state.page_ins[0].last_ins_ptr, Some(held));
        assert_eq!(state.page_ins[0].best_ins_ptr, Some(held));
        assert_eq!(state.page_ins[0].broken_ptr, Some(page_box));
        assert_eq!(state.page_ins[0].broken_ins, Some(held));
        assert_eq!(state.hold_head, Some(held));
        assert_eq!(state.hold_tail, Some(held));
        assert_eq!(state.insert_stack, vec![3]);
        let top = state.top_mark.as_ref().unwrap();
        let first = state.first_mark.as_ref().unwrap();
        let bot = state.bot_mark.as_ref().unwrap();
        assert!(top.ptr_eq(first));
        assert!(first.ptr_eq(bot));
        assert_eq!(top.as_slice(), &[Token::letter(b'm')][..]);
        let class_one = state.mark_classes.get(&1).unwrap();
        assert!(class_one.top.as_ref().unwrap().ptr_eq(top));
        assert!(class_one.split_bot.as_ref().unwrap().ptr_eq(bot));
        let Some(Node::Ins { list, .. }) = state.nodes.get(held) else {
            panic!("held insertion lost");
        };
        assert_eq!(*list, Some(ins_list));
    }

    #[test]
    fn literal_and_colorstack_whatsits_roundtrip_with_shared_tokens() {
        use crate::nodes::{ColorStackCommand, LiteralMode, Node, PdfWhatsit, Whatsit};

        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let shared = TokenList::new(vec![Token::letter(b'R'), Token::space()]);
        let literal = vm
            .nodes
            .alloc(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Literal {
                late: true,
                mode: LiteralMode::DirectPage,
                tokens: shared.clone(),
            })));
        let stack = vm
            .nodes
            .alloc(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::ColorStack {
                stack: 3,
                command: ColorStackCommand::Push,
                tokens: Some(shared.clone()),
            })));
        let copy = vm.nodes.copy_node_list(Some(literal)).unwrap();
        assert_ne!(copy, literal);
        match vm.nodes.get(copy) {
            Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Literal { late, mode, tokens }))) => {
                assert!(*late);
                assert_eq!(*mode, LiteralMode::DirectPage);
                assert!(tokens.ptr_eq(&shared), "deep copy must share token refs");
            }
            other => panic!("wrong copied literal: {other:?}"),
        }

        let bytes = bincode::serialize(&FormatState::capture(vm.state)).unwrap();
        let format: FormatState = bincode::deserialize(&bytes).unwrap();
        let state = format.restore().unwrap();
        match state.nodes.get(literal) {
            Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Literal { late, mode, tokens }))) => {
                assert!(*late);
                assert_eq!(*mode, LiteralMode::DirectPage);
                assert_eq!(
                    tokens.as_slice(),
                    &[Token::letter(b'R'), Token::space()][..]
                );
            }
            other => panic!("literal lost in format: {other:?}"),
        }
        let Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::ColorStack {
            stack: 3,
            command: ColorStackCommand::Push,
            tokens: Some(tokens),
        }))) = state.nodes.get(stack)
        else {
            panic!("colorstack lost in format");
        };
        let Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Literal { tokens: lit, .. }))) =
            state.nodes.get(literal)
        else {
            panic!("literal lost in format");
        };
        assert!(tokens.ptr_eq(lit), "format must preserve token sharing");
    }

    #[test]
    fn graphics_state_whatsits_roundtrip_through_a_format() {
        use crate::nodes::{Node, PdfWhatsit, Whatsit};

        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let shared = TokenList::new(vec![Token::other(b'1'), Token::space(), Token::other(b'0')]);
        let matrix = vm
            .nodes
            .alloc(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::SetMatrix {
                tokens: shared.clone(),
            })));
        let save = vm
            .nodes
            .alloc(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Save)));
        let restore = vm
            .nodes
            .alloc(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Restore)));
        let copy = vm.nodes.copy_node_list(Some(matrix)).unwrap();
        match vm.nodes.get(copy) {
            Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::SetMatrix { tokens }))) => {
                assert!(tokens.ptr_eq(&shared), "deep copy must share token refs");
            }
            other => panic!("wrong copied setmatrix: {other:?}"),
        }

        let bytes = bincode::serialize(&FormatState::capture(vm.state)).unwrap();
        let format: FormatState = bincode::deserialize(&bytes).unwrap();
        let state = format.restore().unwrap();
        let Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::SetMatrix { tokens }))) =
            state.nodes.get(matrix)
        else {
            panic!("setmatrix lost in format");
        };
        assert_eq!(
            tokens.as_slice(),
            &[Token::other(b'1'), Token::space(), Token::other(b'0')][..]
        );
        assert!(matches!(
            state.nodes.get(save),
            Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Save)))
        ));
        assert!(matches!(
            state.nodes.get(restore),
            Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Restore)))
        ));
    }

    #[test]
    fn glyph_to_unicode_map_survives_a_snapshot_with_all_variants() {
        use crate::tounicode::{GlyphToUnicode, GlyphUnicodeValue};

        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let _ = vm.pdf.glyph_to_unicode.define(b"numeric", b"1F600");
        let _ = vm.pdf.glyph_to_unicode.define(b"raw", b"0041 00");
        let _ = vm.pdf.glyph_to_unicode.define(b"undefined", b"110000");
        let _ = vm.pdf.glyph_to_unicode.define(b"tfm:cmr10/A", b"0042");
        let _ = vm.pdf.glyph_to_unicode.define(b"byte\x80key", b"0043");
        let expected: GlyphToUnicode = vm.pdf.glyph_to_unicode.clone();

        let bytes = bincode::serialize(&FormatState::capture(vm.state)).unwrap();
        let format: FormatState = bincode::deserialize(&bytes).unwrap();
        let state = format.restore().unwrap();

        assert_eq!(state.pdf.glyph_to_unicode, expected);
        assert_eq!(
            state.pdf.glyph_to_unicode.get(b"numeric"),
            Some(&GlyphUnicodeValue::Numeric(0x1F600))
        );
        assert_eq!(
            state.pdf.glyph_to_unicode.get(b"raw"),
            Some(&GlyphUnicodeValue::RawHex(b"004100".to_vec()))
        );
        assert_eq!(
            state.pdf.glyph_to_unicode.get(b"undefined"),
            Some(&GlyphUnicodeValue::Undefined)
        );
        assert_eq!(
            state.pdf.glyph_to_unicode.get(b"tfm:cmr10/A"),
            Some(&GlyphUnicodeValue::Numeric(0x42))
        );
        assert_eq!(
            state.pdf.glyph_to_unicode.get(b"byte\x80key"),
            Some(&GlyphUnicodeValue::Numeric(0x43))
        );
        assert_eq!(state.pdf.glyph_to_unicode.len(), 5);
    }

    #[test]
    fn snapshot_contexts_do_not_leak_between_calls() {
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let list = TokenList::new(vec![Token::letter(b'z')]);
        vm.eqtb.assign_toks_reg(0, list.clone(), true);
        vm.eqtb.assign_toks_reg(1, list, true);
        let first = FormatState::capture(vm.state).restore().unwrap();
        let second = FormatState::capture(first).restore().unwrap();
        assert!(
            second
                .eqtb
                .toks_regs
                .get(0)
                .ptr_eq(&second.eqtb.toks_regs.get(1))
        );
    }

    #[test]
    fn the_same_state_dumps_to_identical_bytes() {
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let list = TokenList::new(vec![Token::letter(b'd')]);
        vm.eqtb.assign_toks_reg(0, list.clone(), true);
        vm.eqtb.assign_toks_reg(1, list, true);
        let first = FormatState::capture(vm.state);
        let first_bytes = bincode::serialize(&first).unwrap();
        let state = first.restore().unwrap();
        let second = FormatState::capture(state);
        let second_bytes = bincode::serialize(&second).unwrap();
        assert_eq!(first_bytes, second_bytes);
    }

    #[test]
    fn repeated_loads_do_not_share_a_context() {
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let list = TokenList::new(vec![Token::letter(b'r')]);
        vm.eqtb.assign_toks_reg(0, list.clone(), true);
        vm.eqtb.assign_toks_reg(1, list, true);
        let bytes = bincode::serialize(&FormatState::capture(vm.state)).unwrap();

        let first: FormatState = bincode::deserialize(&bytes).unwrap();
        let second: FormatState = bincode::deserialize(&bytes).unwrap();
        let first = first.restore().unwrap();
        let second = second.restore().unwrap();
        assert!(
            first
                .eqtb
                .toks_regs
                .get(0)
                .ptr_eq(&first.eqtb.toks_regs.get(1))
        );
        assert!(
            second
                .eqtb
                .toks_regs
                .get(0)
                .ptr_eq(&second.eqtb.toks_regs.get(1))
        );
        assert!(
            !first
                .eqtb
                .toks_regs
                .get(0)
                .ptr_eq(&second.eqtb.toks_regs.get(0))
        );
    }

    #[test]
    fn live_alignment_state_and_alignrecord_templates_survive_a_snapshot() {
        use crate::align::AlignStackLevel;
        use crate::eqtb::GlueSpec;
        use crate::eqtb::TAB_SKIP_CODE;
        use crate::nodes::{NULL_FLAG, Node, UnsetNode};
        use crate::token::Token;
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        // Both templates share one token list; the snapshot must preserve
        // that Rc identity across the format boundary (§1213).
        let shared = TokenList::new(vec![Token::letter(b'a'), Token::tab()]);
        let glue = vm.nodes.alloc(Node::Glue {
            spec: GlueSpec {
                width: 131072,
                ..GlueSpec::default()
            },
            subtype: TAB_SKIP_CODE as u8 + 1,
            leader: None,
        });
        let span = vm.nodes.alloc(Node::Span {
            width: 456,
            span: 1,
        });
        let rec = vm.nodes.alloc(Node::Unset(UnsetNode {
            width: 456,
            height: 0,
            depth: 0,
            shift: 0,
            list: None,
            glue_stretch: 0,
            glue_shrink: 0,
            glue_order: crate::nodes::NORMAL,
            glue_sign: crate::nodes::NORMAL,
            span_count: 0,
            align_extra: crate::cmd::CR_CODE,
            u_part: Some(shared.clone()),
            v_part: Some(shared.clone()),
            span_head: Some(span),
        }));
        vm.nodes.set_link(glue, Some(rec));
        vm.preamble = Some(glue);
        vm.cur_align = Some(rec);
        vm.cur_span = Some(rec);
        vm.cur_loop = Some(glue);
        vm.align_state = -1_000_000;
        vm.pack_begin_line = -7;
        vm.align_stack.push(AlignStackLevel {
            cur_align: Some(rec),
            preamble: Some(glue),
            cur_span: Some(rec),
            cur_loop: Some(glue),
            align_state: 1_000_000,
            cur_head: None,
            cur_tail: None,
        });
        let _ = NULL_FLAG;

        let bytes = bincode::serialize(&FormatState::capture(vm.state)).unwrap();
        let format: FormatState = bincode::deserialize(&bytes).unwrap();
        let state = format.restore().unwrap();

        assert_eq!(state.preamble, Some(glue));
        assert_eq!(state.cur_align, Some(rec));
        assert_eq!(state.cur_span, Some(rec));
        assert_eq!(state.cur_loop, Some(glue));
        assert_eq!(state.align_state, -1_000_000);
        assert_eq!(state.pack_begin_line, -7);
        assert_eq!(state.align_stack.len(), 1);
        assert_eq!(state.align_stack[0].cur_align, Some(rec));
        assert_eq!(state.align_stack[0].align_state, 1_000_000);
        assert_eq!(state.nodes.link(glue), Some(rec));
        let Some(Node::Unset(saved)) = state.nodes.get(rec) else {
            panic!("alignrecord did not survive the snapshot");
        };
        assert_eq!(saved.align_extra, crate::cmd::CR_CODE);
        assert_eq!(saved.width, 456);
        let u = saved.u_part.as_ref().expect("u template");
        let v = saved.v_part.as_ref().expect("v template");
        assert!(u.ptr_eq(v), "u/v sharing was not preserved");
        assert_eq!(u.as_slice(), &[Token::letter(b'a'), Token::tab()][..]);
        let Some(Node::Span { width, span: count }) = state.nodes.get(span) else {
            panic!("span node did not survive the snapshot");
        };
        assert_eq!((*width, *count), (456, 1));
    }

    #[test]
    fn live_mathlists_and_paragraph_nests_survive_a_snapshot() {
        use crate::cmd::{HMODE, MMODE};
        use crate::nodes::{
            FRACTION_NOAD, MathField, MathTarget, NoadField, NoadNode, Node, ORD_NOAD, SemanticNest,
        };
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let font = crate::ids::FontId(0);

        // An actual mlist behind a noad nucleus: char -> kern.
        let inner_char = vm.nodes.alloc(Node::Char {
            font,
            character: b'x',
        });
        let inner_kern = vm.nodes.alloc(Node::Kern {
            width: 12345,
            subtype: crate::nodes::NORMAL,
        });
        vm.nodes.set_link(inner_char, Some(inner_kern));

        let noad = vm.nodes.alloc(Node::Noad(NoadNode {
            kind: ORD_NOAD,
            nucleus: MathField::SubMlist(Some(inner_char)),
            supscr: MathField::MathChar {
                fam: 1,
                character: b'2',
            },
            ..NoadNode::new(ORD_NOAD)
        }));
        let frac = vm.nodes.alloc(Node::Noad(NoadNode::new(FRACTION_NOAD)));
        let tail = vm.nodes.alloc(Node::Penalty { penalty: 7 });
        vm.nodes.set_link(noad, Some(tail));

        // The enclosing horizontal paragraph level: char -> glue.
        let p_char = vm.nodes.alloc(Node::Char {
            font,
            character: b'A',
        });
        let p_glue = vm.nodes.alloc(Node::Glue {
            spec: crate::eqtb::GlueSpec::default(),
            subtype: crate::nodes::NORMAL,
            leader: None,
        });
        vm.nodes.set_link(p_char, Some(p_glue));
        let mut paragraph = SemanticNest::new();
        paragraph.mode = HMODE;
        paragraph.head = Some(p_char);
        paragraph.tail = Some(p_glue);
        paragraph.prev_graf = 0o40600001;
        paragraph.space_factor = 1000;
        vm.nest.push(paragraph);

        // The live math level with the incompleat fraction and a pending
        // field target (TeX's `aux` and `saved(0)`).
        vm.mode = -MMODE;
        vm.cur_list.mode = -MMODE;
        vm.cur_list.head = Some(noad);
        vm.cur_list.tail = Some(tail);
        vm.cur_list.incompleat_noad = Some(frac);
        vm.cur_list.math_target = Some(MathTarget::Field {
            noad,
            field: NoadField::Sup,
        });

        let bytes = bincode::serialize(&FormatState::capture(vm.state)).unwrap();
        let state: FormatState = bincode::deserialize(&bytes).unwrap();
        let state = state.restore().unwrap();

        assert_eq!(state.cur_list.mode, -MMODE);
        assert_eq!(state.cur_list.incompleat_noad, Some(frac));
        assert_eq!(
            state.cur_list.math_target,
            Some(MathTarget::Field {
                noad,
                field: NoadField::Sup,
            })
        );
        let Some(Node::Noad(saved)) = state.nodes.get(noad) else {
            panic!("noad did not survive the snapshot");
        };
        assert_eq!(saved.kind, ORD_NOAD);
        assert_eq!(
            saved.nucleus,
            MathField::SubMlist(Some(inner_char)),
            "nested mlist alias changed"
        );
        assert_eq!(
            saved.supscr,
            MathField::MathChar {
                fam: 1,
                character: b'2'
            }
        );
        assert_eq!(state.nodes.link(noad), Some(tail));
        assert_eq!(state.nodes.link(inner_char), Some(inner_kern));
        assert!(matches!(
            state.nodes.get(inner_kern),
            Some(Node::Kern {
                width: 12345,
                subtype: crate::nodes::NORMAL
            })
        ));
        assert!(matches!(
            state.nodes.get(frac),
            Some(Node::Noad(NoadNode {
                kind: FRACTION_NOAD,
                ..
            }))
        ));

        let paragraph = &state.nest[0];
        assert_eq!(paragraph.mode, HMODE);
        assert_eq!(paragraph.prev_graf, 0o40600001);
        assert_eq!(paragraph.head, Some(p_char));
        assert_eq!(paragraph.tail, Some(p_glue));
        assert_eq!(state.nodes.link(p_char), Some(p_glue));
    }

    #[test]
    fn a_failed_decode_does_not_contaminate_the_next_load() {
        let mut vm = Vm::new(crate::cmd::BATCH_MODE, true).expect("test startup environment");
        let list = TokenList::new(vec![Token::letter(b'q')]);
        vm.eqtb.assign_toks_reg(0, list.clone(), true);
        vm.eqtb.assign_toks_reg(1, list, true);
        let format = FormatState::capture(vm.state);
        let bytes = bincode::serialize(&format).unwrap();

        let truncated = &bytes[..bytes.len() / 2];
        assert!(bincode::deserialize::<FormatState>(truncated).is_err());

        let reloaded: FormatState = bincode::deserialize(&bytes).unwrap();
        let state = reloaded.restore().unwrap();
        assert!(
            state
                .eqtb
                .toks_regs
                .get(0)
                .ptr_eq(&state.eqtb.toks_regs.get(1))
        );
    }
}
