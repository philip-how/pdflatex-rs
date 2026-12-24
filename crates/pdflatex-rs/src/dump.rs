//! Format snapshots (`tex.web` §1299-1329, pdfTeX §1300).
//!
//! A `.lfmt` is a versioned interpreter snapshot. Most fields use bincode,
//! with packed disk encodings for large tables. Runtime data such as host
//! streams, the input stack, selectors and the job name is reset on load.

use std::path::PathBuf;

use crate::cmd::{BATCH_MODE, ERROR_STOP_MODE, SPOTLESS};
use crate::eqtb::*;
use crate::host::Host;
use crate::ids::*;
use crate::nodes::SemanticNest;
use crate::snapshot::FormatState;
use crate::{FileData, InputName, InputState, LexState, READ_CLOSED, State, TERM_ONLY, Vm};

/// Slice-backed `bincode::BincodeRead` exposing the unconsumed trailing slice
/// so format loads decode directly from `&[u8]` (no `IoReader`
/// bounce buffer) and validate the exact `PRINTABLE_MAGIC` footer immediately
/// after the bincode payload.
pub(crate) struct SliceBincodeReader<'a> {
    slice: &'a [u8],
}

impl<'a> SliceBincodeReader<'a> {
    #[inline]
    pub(crate) fn new(slice: &'a [u8]) -> Self {
        Self { slice }
    }

    #[inline]
    pub(crate) fn remaining(&self) -> &'a [u8] {
        self.slice
    }

    pub(crate) fn deserialize<T: serde::de::DeserializeOwned>(&mut self) -> bincode::Result<T> {
        bincode::deserialize_from_custom(self)
    }

    /// The schema stores a fixed little-endian u64 element count before
    /// each vector or map. Check its entire byte span before allocating.
    pub(crate) fn take_elements(&mut self, width: usize) -> bincode::Result<&'a [u8]> {
        let len: u64 = self.deserialize()?;
        let bytes = usize::try_from(len)
            .ok()
            .and_then(|len| len.checked_mul(width))
            .ok_or_else(|| Box::new(bincode::ErrorKind::SizeLimit))?;
        self.take_slice(bytes)
    }

    /// Read a sequence length whose rows consume at least `min_width` bytes.
    pub(crate) fn sequence_len(&mut self, min_width: usize) -> bincode::Result<usize> {
        let count: usize = self.deserialize()?;
        if count > self.remaining().len() / min_width {
            return Err(Box::new(bincode::ErrorKind::SizeLimit));
        }
        Ok(count)
    }

    #[inline(always)]
    pub(crate) fn take_slice(&mut self, length: usize) -> bincode::Result<&'a [u8]> {
        if length > self.slice.len() {
            return Err(Box::new(bincode::ErrorKind::Io(std::io::Error::from(
                std::io::ErrorKind::UnexpectedEof,
            ))));
        }
        let (head, tail) = self.slice.split_at(length);
        self.slice = tail;
        Ok(head)
    }
}

impl std::io::Read for SliceBincodeReader<'_> {
    #[inline(always)]
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if out.len() > self.slice.len() {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        let (head, tail) = self.slice.split_at(out.len());
        out.copy_from_slice(head);
        self.slice = tail;
        Ok(out.len())
    }

    #[inline(always)]
    fn read_exact(&mut self, out: &mut [u8]) -> std::io::Result<()> {
        self.read(out).map(|_| ())
    }
}

impl<'a> bincode::BincodeRead<'a> for &mut SliceBincodeReader<'a> {
    #[inline(always)]
    fn forward_read_str<V>(&mut self, length: usize, visitor: V) -> bincode::Result<V::Value>
    where
        V: serde::de::Visitor<'a>,
    {
        let bytes = self.take_slice(length)?;
        let s = std::str::from_utf8(bytes)
            .map_err(|e| Box::new(bincode::ErrorKind::InvalidUtf8Encoding(e)))?;
        visitor.visit_borrowed_str(s)
    }

    #[inline(always)]
    fn get_byte_buffer(&mut self, length: usize) -> bincode::Result<Vec<u8>> {
        self.take_slice(length).map(|s| s.to_vec())
    }

    #[inline(always)]
    fn forward_read_bytes<V>(&mut self, length: usize, visitor: V) -> bincode::Result<V::Value>
    where
        V: serde::de::Visitor<'a>,
    {
        visitor.visit_borrowed_bytes(self.take_slice(length)?)
    }
}

const MAGIC: &[u8; 8] = b"LRSFMT01";
/// Schema 32 appends one footer to the unchanged bincode payload: pdfTeX
/// bakes the build-time TCX printable set into the preloaded single-byte
/// strings of the format's string pool (`tex.web` §258, §1297); a loaded
/// format therefore keeps printing bytes 128--255 verbatim even when the
/// runtime process has no `-translate-file`.  The footer stores that
/// 256-bit set so loader diagnostics, `\show` and `\write` use the format's
/// bytes.  Schema 31 formats have no footer and retain TeX's ASCII default.
const PRINTABLE_MAGIC: &[u8; 8] = b"LRSPRNT1";
const PRINTABLE_FOOTER_LEN: usize = 8 + 32;
// Schema 19: `\pdfsave`/`\pdfrestore`/`\pdfsetmatrix` whatsits.  Schemas 13
// added the transient `BoxContext::Leader` variant and `GlueSpec.shared_zero`
// identity marker; 14 added pdfTeX's persistent `\pdfglyphtounicode` map in
// `PdfState`; 16 added the serialized `BoxContext::ShipOut` variant and the
// M3.1 rules-only PDF shipout contract; 17 combined those layouts.  Schema 18
// replaced the placeholder `PdfWhatsit::Literal` with the source-exact late
// flag/mode and added the serialized color-stack whatsit.  Schema 19 adds the
// graphics-state whatsit variants, so every 0..=18 header is rejected.
// Schema 20 adds the `\pdfsavepos` whatsit variant.  Schema 21 added the
// persistent typed raw-object table and `\pdfobj`/`\pdfrefobj` whatsits.
// Schema 22 replaces the rendered raw-object byte strings with expanded
// token-list references: pdfTeX dumps `obj_tab`/`pdf_mem` token lists and
// renders them only in `pdf_write_obj`, so a schema-21 format cannot be
// migrated faithfully.  Schema 23 adds typed destination/annotation/link
// whatsits with expanded token lists and action records, plus persistent
// destination/page/thread identifiers and `obj_aux` flags in the object
// table.  Every 0..=22 header is rejected.  Pages, emitted bodies, written
// flags, page-mark lists, running-link stacks, color/graphics stacks and
// fixed output settings remain runtime state.  The live link/annotation
// rectangle words are omitted from this DTO, whose layout remains unchanged.
// Schema 24 adds the `PdfObjectKind::Outline` slot used by `\pdfoutline`
// entries (the source `obj_type_outline`).  Info/catalog/names/trailer token
// lists and the outline linked list stay runtime-only because pdfTeX does not
// dump those C globals; only `obj_tab`/`pdf_mem` are dumped.  Every 0..=23
// header is rejected.  Source formats DO dump node memory. In the supported
// command set, shipped mutable trees are consumed/flushed; surviving
// registered boxes keep scanned dimensions. This argument excludes forms and
// arbitrary internal snapshots.  Schema 25 adds genuine reusable Form
// XObjects: persistent `obj_type_xform` slots with dimensions, the owned
// `obj_xform_box` node id, expanded attribute/resource token lists,
// `pdf_xform_count`/`pdf_last_xform`, and `\pdfrefxform` whatsits.  Node
// memory is dumped, so a form-held box survives dump/load before writing;
// the port also keeps the source's already-written form box as bounded typed
// recovery (pinned pdfTeX dumps a freed pointer and segfaults after reload,
// proven in docs/trial/M3-FORMS.md).  Schema 26 adds native PNG/JPEG Image
// XObjects: the persistent source image table (`dumpimagemeta`), the
// `obj_type_ximage` slots with scanned dimensions/expanded attr tokens, and
// `\pdfrefximage` whatsits.  Runtime file handles/decoded pixels are never
// serialized; load reopens each image file as `undumpimagemeta` does.
// Schema 27 adds PDF-page image metadata (`page_box`/`selected_page`), page
// rotation and page-box origin/extent fields to the persistent image table;
// the opened PDF document, its source-object map and copied output objects
// stay runtime-only and are rebuilt from the file.  Schema 28 adds the
// serialized `FormatWhatsit::Special` `late` flag.  A typed special whatsit
// can exist through the Rust API (and be encoded) even though old CLI formats
// never defined `\special`; `#[serde(default)]` is not a bincode layout
// migration, so every shared 0..=27 header is rejected.  The regex runtime
// capture state remains outside the format and its new meaning entries are
// written only into fresh schema-28 formats.  Every 0..=27 header is rejected.
// Schema 29 adds the serialized `MarginKern` node used by pdfTeX character
// protrusion.  The per-font lp/rp/ef tables are runtime-only, matching the
// source's non-dumped `pdf_font_*_base` arrays; a loaded format always reads
// the unset defaults 0/0/1000.  Schema 30 adds the persistent font-parameter
// table pool named by each `FontInfo.param_table`.  pdfTeX dumps
// `param_base[k]` per font (`pdftex.web:33127`), so automatic-expansion
// aliases survive a format load even though `pdf_font_blink`/`auto_expand`
// reset.  There is no faithful conversion from a schema-29 `FontInfo`
// (independent cloned parameter vectors) to the new persistent identity:
// equal values do not prove a source alias, so every 0..=29 header is
// rejected.  Schema 31 adds `FontInfo.font_glue`, the per-font interword
// glue cache pdfTeX dumps as `font_glue[k]` (`pdftex.web:33128`, undumped
// at `33159`) and fills
// lazily from `param_base` (`29102-29109`).  The cached values remain
// observable after load (a base-font `\fontdimen` write need not disturb an
// expanded alias's spacing), so they are not derivable state and must be
// serialized: every 0..=30 header is rejected, including an actual
// schema-30 format.  Schema 31 is the final layout without the printable
// footer; schema 32 appends it after the unchanged bincode payload, so a
// genuine schema-31 format still loads with TeX's ASCII-only default.
// Schema 33 adds the persistent `char_base` owner table named by
// `FormatState::font_char_aliases`.  pdfTeX dumps the raw `char_base`
// offsets (`pdftex.web:33119`, `33150`), so an automatically expanded
// font's character-info block remains the base's block after load even
// though `pdf_font_blink`/`auto_expand` reset.  A schema-32 format stored
// each font's words independently; equal values cannot prove that source
// alias, so every 0..=32 header is rejected, including an actual retained
// schema-32 format.
// Schema 34 packs control-sequence names and font parameter words, and
// omits runtime input lines. Structural checkpoints retain their own layout.
const VERSION: u32 = 34;

pub(crate) const FORMAT_MAGIC: &[u8; 8] = MAGIC;
pub(crate) const FORMAT_VERSION: u32 = VERSION;

/// The format extension used by this engine (`tex.web`'s `.fmt`).
pub const FORMAT_EXTENSION: &str = ".lfmt";

impl Vm {
    /// §1300 `store_fmt_file`.  Called from `final_cleanup` for `\dump`.
    pub fn store_fmt_file(&mut self) {
        // §1301: dumping is not allowed while a group is open.
        if !self.eqtb.save_stack.is_empty() || self.eqtb.cur_level > Level::ONE {
            self.print_err("You can't dump inside a group");
            self.help(&["`{...\\dump}' is a no-no."]);
            self.succumb();
            return;
        }
        // §1300: create the format ident and announce the dump.
        let job = if self.job_name.is_empty() {
            self.open_log_file();
            self.job_name.clone()
        } else {
            self.job_name.clone()
        };
        let year = self.eqtb.int_par(YEAR_CODE);
        let month = self.eqtb.int_par(MONTH_CODE);
        let day = self.eqtb.int_par(DAY_CODE);
        self.format_ident = format!(" (preloaded format={job} {year}.{month}.{day})");
        let name = format!("{job}{FORMAT_EXTENSION}");
        self.print_nl("Beginning to dump on file ");
        self.slow_print(&name);
        self.print_nl("");
        let ident = self.format_ident.clone();
        self.slow_print(&ident);
        self.dump_font_lines();
        // §1300: the dumped hyphenation tables are the packed trie;
        // `if trie_not_ready then init_trie`.
        self.ensure_trie();
        if self.fatal {
            return;
        }
        // §1335/etex.ch §51.1335: final_cleanup discards the current marks
        // (and their e-TeX class tree) immediately before store_fmt_file.
        self.top_mark = None;
        self.first_mark = None;
        self.bot_mark = None;
        self.split_first_mark = None;
        self.split_bot_mark = None;
        self.mark_classes.clear();
        // Snapshot through the explicit format representation: token-list
        // sharing lives in the owned table, not in ambient serializer state.
        // The live state is moved out so capture needs no deep clone; it is
        // restored afterwards whether or not writing succeeds.
        let interaction = self.interaction;
        let etex = self.etex;
        let live = std::mem::replace(&mut self.state, State::new(interaction, etex));
        let mut format = FormatState::capture(live);
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        let serialized = format.write_format(&mut out);
        let restored = format.restore();
        match restored {
            Ok(state) => self.state = state,
            Err(e) => {
                self.fatal_error(&format!("*** (cannot restore after dump: {e})"));
                return;
            }
        }
        if let Err(e) = serialized {
            self.fatal_error(&format!("*** (cannot serialize format: {e})"));
            return;
        }
        out.extend_from_slice(PRINTABLE_MAGIC);
        let mut printable = [0u8; 32];
        for (byte, entry) in self.host.xprn.iter().enumerate() {
            if *entry {
                printable[byte / 8] |= 1 << (byte % 8);
            }
        }
        out.extend_from_slice(&printable);
        if let Err(e) = self.host.write_binary(&name, &out) {
            self.print_err("I can't write on file `");
            self.print_str(&name);
            self.print_str("'.");
            self.fatal_error(&format!("*** (format write failed: {e})"));
        }
    }

    /// pdfTeX prints one `\font` line per preloaded font while dumping.
    /// Memory statistics and the hyphenation trie are the parts this port
    /// does not reproduce (track E owns the trie; the counters would be
    /// invented).
    fn dump_font_lines(&mut self) {
        for k in 0..self.fonts.len() {
            let fi = self.fonts[k].clone();
            if k == 0 {
                self.print_nl("\\font");
                self.print_esc("nullfont");
                self.print_str("=nullfont");
                continue;
            }
            self.print_nl("\\font");
            self.print_esc(&fi.id_text);
            self.print_str("=");
            self.print_str(&fi.area);
            self.print_str(&fi.name);
            if fi.size != fi.design_size {
                self.print_str(" at ");
                self.print_scaled(fi.size);
                self.print_str("pt");
            }
        }
    }

    /// §1300 `load_fmt_file`: restore the serialized state.  The handler
    /// tables are fn pointers and are rebuilt from a fresh `Vm`.
    ///
    /// A successful load replaces `State` and starts an empty raw-file
    /// receipt ledger, but preserves the VM's checkpoint tracking policy
    /// selected at construction.  A load that fails before the commit below
    /// leaves the previous State and ledger untouched.  Ordinary VMs never
    /// compute the optional checkpoint format identity.
    pub fn load_format(&mut self, name: &str) -> Result<(), String> {
        let path = find_format_file(name)
            .ok_or_else(|| format!("I can't find the format file `{name}{FORMAT_EXTENSION}'!"))?;
        let data = self
            .host
            .read_binary(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        self.load_format_data(&data, &path.display().to_string(), Some(&path), false)
    }

    /// Load a format from bytes already read by a session baseline.  The
    /// ordinary path validates and decodes exactly like [`Vm::load_format`];
    /// session mode additionally refuses a format whose restore would reopen
    /// external image files outside the attempt file view.
    pub(crate) fn load_format_bytes(&mut self, data: &[u8], display: &str) -> Result<(), String> {
        self.load_format_data(data, display, None, true)
    }

    fn load_format_data(
        &mut self,
        data: &[u8],
        path_display: &str,
        path_for_identity: Option<&std::path::Path>,
        session: bool,
    ) -> Result<(), String> {
        if data.len() < 12 || &data[..8] != MAGIC {
            return Err(format!("{path_display} is not a pdflatex-rs format"));
        }
        let version = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
        if version != VERSION {
            return Err(format!(
                "{path_display} has format version {version}, expected {VERSION}"
            ));
        }
        let mut reader = SliceBincodeReader::new(&data[12..]);
        let format = FormatState::read_format(&mut reader)
            .map_err(|e| format!("bad format data in {path_display}: {e}"))?;
        // A format that reopens dumped runtime images during restore would
        // read them through native static I/O before the attempt file view
        // exists.  Refuse that profile explicitly instead of silently
        // bypassing the session; the genuine ordinary format has no rows.
        if session && !format.pdf_images.entries.is_empty() {
            return Err(format!(
                "bad format data in {path_display}: session format runtime image resources are unsupported"
            ));
        }
        // Provenance is optional for ordinary format loading. A valid OS
        // path need not be UTF-8 (e.g. an ASCII symlink to a byte-name file).
        // Only the private String-based checkpoint profile requires a
        // representable canonical identity; never reject an ordinary load.
        // Ordinary compilation also never pays the canonicalise/SHA-256 cost:
        // the crate-private tracking constructor is the only way to enable it.
        let format_identity = if self.tracks_loaded_any() {
            let format_ident = format.format_ident.clone();
            let format_interaction = format.interaction;
            path_for_identity
                .and_then(|path| std::fs::canonicalize(path).ok())
                .and_then(|canonical| {
                    canonical
                        .to_str()
                        .map(|path| crate::checkpoint::LoadedFormatIdentity {
                            path: path.to_string(),
                            len: data.len() as u64,
                            sha256: crate::checkpoint::sha256(data),
                            format_ident,
                            interaction: format_interaction,
                        })
                })
        } else {
            None
        };
        let printable = {
            let footer = reader.remaining();
            if footer.len() < PRINTABLE_FOOTER_LEN || &footer[..8] != PRINTABLE_MAGIC {
                return Err(format!(
                    "bad format data in {path_display}: missing printable table"
                ));
            }
            let mut table = [false; 256];
            for byte in 0..256 {
                table[byte] = footer[8 + byte / 8] & (1 << (byte % 8)) != 0;
            }
            table
        };
        let mut state = format
            .restore()
            .map_err(|e| format!("bad format data in {path_display}: {e}"))?;
        validate_font_param_tables(&state)
            .map_err(|e| format!("bad format data in {path_display}: {e}"))?;
        let max_print_line = self.host.max_print_line.unwrap_or(79);
        scrub_loaded_state(&mut state, max_print_line);
        // A format dumps meanings, not Rust fn pointers; rebuild handlers
        // without touching the restored eqtb.  Do this before committing the
        // restored State so a failed load leaves the previous State and
        // receipt ledger untouched.
        let handlers = crate::dispatch::fresh_handlers();
        self.state = state;
        // Drop the old object table before joining its workers. Any snapshot
        // still holding a stream body can receive its result during shutdown.
        self.pdf_workers = crate::pdf::worker::PdfWorkPool::new();
        // The format always carries the frozen printable pool table;
        // its bytes are the format's, independent of runtime TCX or prior
        // loads.
        self.host.xprn = printable;
        // `fix_date_and_time` runs after format selection (pdftex.web:33602).
        // These eqtb values come from this process's startup clock, even
        // when the format was dumped with different explicit date values.
        let (year, month, day, time) = (
            self.host.year,
            self.host.month,
            self.host.day,
            self.host.time,
        );
        self.eqtb.set_int_par(YEAR_CODE, year);
        self.eqtb.set_int_par(MONTH_CODE, month);
        self.eqtb.set_int_par(DAY_CODE, day);
        self.eqtb.set_int_par(TIME_CODE, time);
        for (file, warning) in self.state.pdf_images.take_load_warnings() {
            self.pdftex_warn_file(&file, &warning);
        }
        // Runtime PDF objects, committed pages and emitted bytes are not
        // format state (design §4.2).  A format load starts a fresh document
        // and a zero physical page counter, while the persistent glyph table
        // and font IDs restored above remain.
        self.pdf_doc = None;
        self.pdf_font_cache = crate::pdf::font::FontCache::default();
        // `pdf_font_attr`/`pdf_font_nobuiltin_tounicode` are allocated and
        // initialized in both the dump and undump sections of pdftex.ch but
        // never written to the format; a load starts empty.
        self.pdf_font_attrs.reset();
        // `pdf_font_type` and the `vf_*` arrays are C globals that
        // `store_fmt_file` does not dump (`pdftex.web:17215`, `17985`).
        // The local physical fonts they created are ordinary dumped
        // `font_info` records; only the virtual mapping is dropped.
        self.pdf_vf.reset();
        // pdftex.web:33088-33243 dumps font_info and pdf_mem but not the
        // `pdf_font_lp_base`/`rp_base`/`ef_base` C arrays.  A loaded format
        // therefore sees the getter defaults 0/0/1000; runtime assignments
        // are not restored by the public format-load path.
        self.font_codes.reset();
        // `pdf_font_blink`/`elink`/`stretch`/`shrink`/`step`/
        // `expand_ratio`/`auto_expand` are likewise C arrays that
        // `store_fmt_file` does not dump.  Expanded `font_info` metrics may
        // survive in `State::fonts`, but their expansion configuration and
        // code aliasing start fresh.
        self.font_expand.reset();
        self.pdf_color = crate::pdf::color::ColorStacks::default();
        // `\pdfmatch`'s statics (`sub_match_count`, `pmatch`, `match_string`,
        // `last_match_succeeded`) are C globals not written by
        // `store_fmt_file`; a loaded format starts with the startup values.
        self.pdf_regex = crate::pdfregex::MatchState::default();
        self.pdf_graphics = crate::pdf::graphics::GraphicsState::default();
        self.pdf_marks = crate::pdf::link::PdfMarks::default();
        // `pdf_info_toks`, catalog/names/trailer token lists and the outline
        // list are runtime C globals not written by `store_fmt_file`.  The
        // source also initializes `start_time` per process (`init_start_time`),
        // so metadata dates/IDs use this run's `SOURCE_DATE_EPOCH`/clock, not
        // the values captured when the format was dumped.
        self.pdf_meta = crate::pdf::meta::PdfMetadata::default();
        self.pdf.start_epoch = self.host.start_epoch();
        self.pdf_last_annot = 0;
        self.pdf_last_link = 0;
        self.pdf_aborted = false;
        // `pdf_last_x_pos`/`pdf_last_y_pos` are C globals, not dumped in a
        // format; a freshly loaded engine reports 0 until the next shipout.
        self.pdf_last_x_pos = 0;
        self.pdf_last_y_pos = 0;
        self.pdf_retval = 0;
        self.pdf_pending_objects.clear();
        self.pdf_last_ximage_pages = 0;
        self.pdf_last_ximage_colordepth = 0;
        // Raw-file utility receipts describe observations made by this runtime.
        // A successful format load starts a fresh document/runtime, so it
        // starts an empty ledger too; nothing in the dumped format carries an
        // earlier process's utility results.
        self.raw_file_observations.clear();
        self.raw_file_observation_overflow = false;
        self.raw_file_observation_phases.clear();
        self.loaded_input_reads.clear();
        self.loaded_input_read_overflow = false;
        self.loaded_output_opens.clear();
        self.loaded_event_seq = 0;
        self.pdf_transparent_page_group = self.state.pdf_images.transparent_group();
        self.pdf_transparent_page_group_written = false;
        self.pdf_page_group_val = None;
        self.pdf_image_config = None;
        self.pdf_form_active.clear();
        self.pdf_shipping_page = false;
        self.pdf_cur_page_height = 0;
        self.handlers = handlers;
        self.loaded_format = format_identity;
        self.loaded_format_loaded = true;
        Ok(())
    }
}

/// Validated format preparation stays local until checkpoint append handles
/// and all state associations have been acquired successfully.
pub(crate) struct ResumeFormatPreparation {
    printable: [bool; 256],
    handlers: crate::registry::Handlers,
    identity: crate::checkpoint::LoadedFormatIdentity,
}

impl ResumeFormatPreparation {
    pub(crate) fn publish(self, vm: &mut Vm) {
        vm.host.xprn = self.printable;
        vm.handlers = self.handlers;
        vm.loaded_format = Some(self.identity);
        vm.loaded_format_loaded = true;
    }
}

impl Vm {
    /// Explicit publication used only by the successful-preparation/reuse control.
    #[cfg(test)]
    pub(crate) fn load_format_resume_identity(
        &mut self,
        expected: &crate::checkpoint::LoadedFormatIdentity,
        etex: bool,
    ) -> Result<(), String> {
        self.prepare_format_resume_identity(expected, etex)?
            .publish(self);
        Ok(())
    }

    /// Private V7 fresh-resume preparation.  This is **not** a general format
    /// load and is never reachable from the ordinary CLI.
    ///
    /// A V7 capsule binds the exact canonical path, complete length and complete
    /// SHA-256 of a format file that an earlier successful [`Vm::load_format`]
    /// fully decoded, restored and validated.  Matching those same bytes here
    /// certifies that accepted provenance under the documented accidental-
    /// corruption/stale-file model; the unkeyed capsule is not authenticated
    /// against a hostile forger and this path does not claim that it is.
    ///
    /// The private path therefore validates the cheap framing
    /// (magic/version/printable footer), the exact canonical path, the complete
    /// length and the full-file digest, rebuilds handlers through the ordinary
    /// registry constructor, and leaves the VM's fresh `State` untouched.  The
    /// capsule `State` is restored and associated with `expected` later by the
    /// V7 resume body before any output effect.  The ordinary [`Vm::load_format`]
    /// remains the full-decode control/fallback.
    pub(crate) fn prepare_format_resume_identity(
        &self,
        expected: &crate::checkpoint::LoadedFormatIdentity,
        etex: bool,
    ) -> Result<ResumeFormatPreparation, String> {
        if !self.tracks_loaded_any() {
            return Err(
                "resume format preparation requires loaded-checkpoint tracking".to_string(),
            );
        }
        // A second preparation would reuse a VM whose State may already have been
        // replaced by a capsule.  Refuse before reading or mutating anything.
        if self.loaded_format_loaded || self.loaded_format.is_some() {
            return Err(
                "resume format preparation requires a VM that has not loaded a format".to_string(),
            );
        }
        let path = PathBuf::from(&expected.path);
        let canonical = std::fs::canonicalize(&path)
            .map_err(|e| format!("cannot canonicalize {}: {e}", path.display()))?;
        let canonical_text = canonical.to_str().ok_or_else(|| {
            format!(
                "format path {} is not representable as UTF-8",
                canonical.display()
            )
        })?;
        if canonical_text != expected.path {
            return Err(format!(
                "format path {} canonicalizes to {canonical_text}, capsule bound {}",
                path.display(),
                expected.path
            ));
        }
        let data = self
            .host
            .read_binary(&canonical)
            .map_err(|e| format!("cannot read {}: {e}", canonical.display()))?;
        if data.len() as u64 != expected.len {
            return Err(format!(
                "format {} has {} bytes, capsule bound {}",
                canonical.display(),
                data.len(),
                expected.len
            ));
        }
        if crate::checkpoint::sha256(&data) != expected.sha256 {
            return Err(format!(
                "format {} does not match the capsule's exact SHA-256",
                canonical.display()
            ));
        }
        if data.len() < 12 || &data[..8] != MAGIC {
            return Err(format!(
                "{} is not a pdflatex-rs format",
                canonical.display()
            ));
        }
        let version = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
        if version != VERSION {
            return Err(format!(
                "{} has format version {version}, expected {VERSION}",
                canonical.display()
            ));
        }
        if data.len() <= 12 + PRINTABLE_FOOTER_LEN {
            return Err(format!(
                "bad format data in {}: no serialized payload before the printable table",
                canonical.display()
            ));
        }
        // `dump` appends the footer last; the complete-file digest above binds
        // this exact layout.  An accepted file with trailing bytes after the
        // footer is refused by this private entry instead of searched for a
        // printable magic.  The ordinary full-load route remains the fallback.
        let footer = &data[data.len() - PRINTABLE_FOOTER_LEN..];
        if &footer[..8] != PRINTABLE_MAGIC {
            return Err(format!(
                "bad format data in {}: missing canonical trailing printable table",
                canonical.display()
            ));
        }
        let mut printable = [false; 256];
        for byte in 0..256 {
            printable[byte] = footer[8 + byte / 8] & (1 << (byte % 8)) != 0;
        }
        // Handlers come from the current engine's registry constructor, never
        // from the capsule.  The scratch State is discarded exactly as before.
        let scratch = Vm::new(expected.interaction, etex).map_err(|error| error.to_string())?;
        Ok(ResumeFormatPreparation {
            printable,
            handlers: scratch.handlers,
            identity: expected.clone(),
        })
    }
}

/// Resolve `-fmt=NAME` the way pdfTeX's `open_fmt_file` does: a direct
/// name first, then name + `.lfmt`, then name + `.fmt`, then kpathsea.
/// All resolution happens through `Host::find_file`.
fn find_format_file(name: &str) -> Option<PathBuf> {
    for candidate in [
        name.to_string(),
        format!("{name}{FORMAT_EXTENSION}"),
        format!("{name}.fmt"),
    ] {
        if let Some((path, _)) = Host::find_file(&candidate, pdflatex_rs_kpse::Format::Fmt) {
            return Some(path);
        }
    }
    None
}

/// Fields that `store_fmt_file` does not dump in TeX: the input stack,
/// open files, job/transcript names, selectors and transient diagnostics.
/// Everything else comes back verbatim from the snapshot.
/// Typed validation for the persistent `param_base` pool.
///
/// The handles are plain indices during deserialization, so a corrupt or
/// hand-written format could otherwise index out of bounds on the first
/// `\fontdimen` read.  The pool has no owner graph, hence no cycles; each
/// font must name an existing table and its advertised `font_params` count
/// must fit in that table.  Real fonts always have at least the seven
/// mandatory parameters (§573), including nullfont.
pub(crate) fn validate_font_param_tables(state: &State) -> Result<(), String> {
    if state.fonts.is_empty() {
        return Err("format has no nullfont entry".to_string());
    }
    for (index, font) in state.fonts.iter().enumerate() {
        let table = font.param_table.index();
        let Some(values) = state.font_param_tables.get(table) else {
            return Err(format!(
                "font {index} references parameter table {table}, but only {} exist",
                state.font_param_tables.len()
            ));
        };
        if font.param_count < 7 {
            return Err(format!(
                "font {index} advertises {} font parameters, fewer than the mandatory 7",
                font.param_count
            ));
        }
        if font.param_count > values.values.len() {
            return Err(format!(
                "font {index} advertises {} font parameters, but table {table} has only {}",
                font.param_count,
                values.values.len()
            ));
        }
    }
    Ok(())
}

fn scrub_loaded_state(state: &mut State, max_print_line: usize) {
    state.input_stack.clear();
    state.input_stack.reserve(64);
    state.input_stack.push(InputState::new_file(
        LexState::NewLine,
        0,
        1,
        1,
        0,
        InputName::Terminal,
        0,
        false,
    ));
    state.buffer = vec![0];
    state.first = 1;
    state.in_open = 0;
    state.files = Vec::<FileData>::new();
    state.shared_file_lines = None;
    state.pseudo_files.clear();
    state.read_open = [READ_CLOSED; 17];
    state.param_stack.clear();
    state.param_stack.reserve(64);
    state.param_tokens.clear();
    state.param_tokens.reserve(256);
    state.temp_head.clear();
    state.temp_head.reserve(64);
    state.pstack.clear();
    state.open_parens = 0;
    state.force_eof = false;
    state.name_in_progress = false;
    state.nest.clear();
    state.cur_list = SemanticNest::new();
    state.box_specs.clear();
    state.box_contexts.clear();
    state.cond = crate::cond::CondStack::default();
    state.after_token = None;
    state.job_name.clear();
    state.log_name.clear();
    state.log_opened = false;
    state.first_input_line.clear();
    state.selector = TERM_ONLY;
    state.old_setting = TERM_ONLY;
    state.term_offset = 0;
    state.file_offset = 0;
    state.tally = 0;
    state.max_print_line = max_print_line;
    state.error_line = 79;
    state.half_error_line = 50;
    state.trick_buf = vec![0; 79];
    state.trick_count = 0;
    state.first_count = 0;
    state.context_l = 0;
    state.string_buf.clear();
    state.help_line = Default::default();
    state.help_ptr = 0;
    state.use_err_help = false;
    state.error_count = 0;
    state.history = SPOTLESS;
    state.done = false;
    state.fatal = false;
    state.deletions_allowed = true;
    state.scanner_status = crate::NORMAL;
    state.align_state = 1_000_000;
    state.cur_cmd = 0;
    state.cur_chr = 0;
    state.cur_cs = CsId::NONE;
    state.cur_tok = crate::token::Token::none();
    state.cur_val = crate::scan::ScannedValue::Int(0);
    state.cur_order = 0;
    state.radix = 0;
    state.warning_index = CsId::NONE;
    state.long_state = crate::cmd::CALL;
    state.depth_threshold = 0;
    state.breadth_max = 5;
    state.display_prefix.clear();
    state.font_in_short_display = FontId::NULL;
    state.mode = crate::cmd::VMODE;
    state.startup_done = false;
    state.dead_cycles = 0;
    state.total_pages = 0;
    state.output_active = false;
    state.pack_begin_line = 0;
    state.adjust_active = false;
    state.adjust_head = None;
    state.adjust_tail = None;
    state.page_head = None;
    state.page_tail = None;
    state.page_contents = crate::nodes::PAGE_EMPTY;
    state.page_goal = 0;
    state.page_total = 0;
    state.page_depth = 0;
    state.page_stretch = [0; 4];
    state.page_shrink = 0;
    state.page_max_depth = 0;
    state.best_page_break = None;
    state.least_page_cost = 0;
    state.best_size = 0;
    state.page_ins.clear();
    state.hold_head = None;
    state.hold_tail = None;
    state.top_mark = None;
    state.first_mark = None;
    state.bot_mark = None;
    state.mark_classes.clear();
    state.insert_stack.clear();
    state.last_penalty = 0;
    state.last_kern = 0;
    state.last_glue = None;
    state.last_node_type = -1;
    state.last_badness = 0;
    state.insert_penalties = 0;
    state.split_first_mark = None;
    state.split_bot_mark = None;
    if state.interaction == BATCH_MODE {
        state.selector = crate::NO_PRINT;
    }
    debug_assert!(state.interaction <= ERROR_STOP_MODE);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::BATCH_MODE;

    /// A format payload needs the printable footer; these focused tests
    /// only exercise state validation, so use INITEX's ASCII default.
    fn with_ascii_printable(mut data: Vec<u8>) -> Vec<u8> {
        let mut bits = [0u8; 32];
        for byte in 32..=126 {
            bits[byte / 8] |= 1 << (byte % 8);
        }
        data.extend_from_slice(PRINTABLE_MAGIC);
        data.extend_from_slice(&bits);
        data
    }

    #[test]
    fn printability_is_frozen_in_the_format() {
        let source = Vm::new(BATCH_MODE, true).expect("startup");
        let mut payload = Vec::new();
        FormatState::capture(source.state)
            .write_format_payload(&mut payload)
            .unwrap();
        let mut fresh = MAGIC.to_vec();
        fresh.extend_from_slice(&VERSION.to_le_bytes());
        fresh.extend_from_slice(&payload);
        fresh = with_ascii_printable(fresh);
        let bits = fresh.len() - 32;
        fresh[bits + 195 / 8] |= 1 << (195 % 8);
        let dir = std::env::temp_dir().join(format!("lrs-printable-load-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let new = dir.join("fresh.lfmt");
        std::fs::write(&new, fresh).unwrap();
        let mut vm = Vm::new(BATCH_MODE, true).expect("startup");
        vm.host.xprn.fill(true); // Runtime TCX must not supply a missing pool.
        vm.load_format(new.to_str().unwrap()).unwrap();
        assert!(vm.host.xprn[195]);
        assert!(vm.host.xprn[32] && vm.host.xprn[126]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn old_schema_headers_are_rejected_before_parsing() {
        let source = Vm::new(BATCH_MODE, true).expect("startup");
        let mut payload = Vec::new();
        FormatState::capture(source.state)
            .write_format_payload(&mut payload)
            .unwrap();
        let dir = std::env::temp_dir().join(format!("lrs-old-schema-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for version in [31u32, 32, 33] {
            let mut data = MAGIC.to_vec();
            data.extend_from_slice(&version.to_le_bytes());
            data.extend_from_slice(&payload);
            let path = dir.join(format!("schema-{version}.lfmt"));
            std::fs::write(&path, data).unwrap();
            let mut vm = Vm::new(BATCH_MODE, true).expect("startup");
            let error = vm.load_format(path.to_str().unwrap()).unwrap_err();
            assert!(
                error.contains(&format!("has format version {version}, expected {VERSION}")),
                "unexpected diagnostic: {error}"
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn load_format_resets_runtime_pdf_state_but_keeps_persistent_map() {
        let mut source = Vm::new(BATCH_MODE, false).expect("test startup environment");
        assert_eq!(
            source.pdf_regex.match_strings(b"(a)", b"a", -1, false).0,
            b"1"
        );
        assert_eq!(source.pdf_regex.getmatch(1), b"0->a");
        source.pdf.glyph_to_unicode.define(b"tfm:cmr10/A", b"0041");
        source
            .eqtb
            .assign_glue_reg(3, crate::eqtb::GlueSpec::shared_zero(), true, false);
        source.total_pages = 7;
        let mut bytes = Vec::new();
        FormatState::capture(source.state)
            .write_format_payload(&mut bytes)
            .unwrap();
        let path = std::env::temp_dir().join(format!(
            "pdflatex-rs-runtime-reset-{}.lfmt",
            std::process::id()
        ));
        let mut data = MAGIC.to_vec();
        data.extend_from_slice(&VERSION.to_le_bytes());
        data.extend_from_slice(&bytes);
        std::fs::write(&path, with_ascii_printable(data)).unwrap();

        let mut vm = Vm::new(BATCH_MODE, false).expect("test startup environment");
        vm.pdf_workers = crate::pdf::worker::PdfWorkPool::with_max_workers(1);
        let stream = vec![b'a'; 4096];
        let deferred = vm
            .pdf_workers
            .try_submit(std::borrow::Cow::Borrowed(&stream), Vec::new(), 6)
            .unwrap();
        let stream_object = vm.state.pdf_objects.reserve(crate::pdf::PdfObjectKind::Other);
        vm.state.pdf_objects.put_standalone_body(
            stream_object,
            crate::pdf::object::ObjectBody::Pending(deferred),
        );
        let snapshot = vm.state.pdf_objects.clone();
        vm.pdf_doc = Some(crate::pdf::PdfDocument::new(
            "runtime-reset.pdf".to_string(),
            crate::pdf::PdfConfig {
                output_mode: 1,
                decimal_digits: 3,
                compress_level: 0,
                objcompress_level: 0,
                major_version: 1,
                minor_version: 4,
                mag: 1000,
            },
        ));
        vm.pdf_color.new_stack(
            b"1 0 0 rg".to_vec(),
            crate::nodes::LiteralMode::DirectPage,
            true,
        );
        assert_eq!(vm.pdf_color.used(), 2);
        vm.pdf_graphics.begin_page(100);
        vm.pdf_graphics.save(1, 2);
        vm.pdf_graphics.set_matrix(1, 2, 2.0, 0.0, 0.0, 2.0);
        assert!(vm.pdf_graphics.matrix_used());
        vm.pdf_meta.info_toks = Some(TokenList::new(vec![crate::token::Token::letter(b'A')]));
        vm.pdf_meta.catalog_openaction = Some(crate::pdf::PdfObjId(9));
        vm.pdf_meta.outlines.insert(
            crate::pdf::PdfObjId(10),
            crate::pdf::meta::OutlineEntry {
                object: crate::pdf::PdfObjId(10),
                action: crate::pdf::PdfObjId(11),
                title: crate::pdf::PdfObjId(12),
                count: 1,
                parent: None,
                prev: None,
                next: None,
                first: None,
                last: None,
                attr: None,
            },
        );
        vm.load_format(&path.to_string_lossy()).unwrap();
        assert!(!vm.pdf_workers.is_active());
        let expected = crate::pdf::worker::build_stream(&stream, b"", 6).unwrap();
        assert_eq!(snapshot.object_body(stream_object).as_deref(), Some(expected.as_slice()));
        assert!(
            vm.pdf_doc.is_none(),
            "format load must drop runtime PDF state"
        );
        assert!(
            !vm.pdf_graphics.matrix_used() && vm.pdf_graphics.end_page().is_ok(),
            "graphics stacks are pdfTeX C globals and must reset on format load"
        );
        assert_eq!(
            vm.pdf_color.used(),
            1,
            "color stacks are pdfTeX C globals and must reset on format load"
        );
        assert_eq!(
            vm.pdf_regex.getmatch(0),
            b"-1->",
            "\\pdfmatch capture statics are C globals not dumped in a format"
        );
        assert!(
            vm.pdf_meta.info_toks.is_none()
                && vm.pdf_meta.catalog_openaction.is_none()
                && vm.pdf_meta.outlines.is_empty(),
            "metadata token lists and the outline list are not dumped C globals"
        );
        assert_eq!(
            vm.pdf.glyph_to_unicode.get(b"tfm:cmr10/A"),
            Some(&crate::tounicode::GlyphUnicodeValue::Numeric(0x41))
        );
        assert!(
            vm.eqtb.glue_regs.get(3).shared_zero,
            "canonical zero-glue identity must survive format reload"
        );
        assert_eq!(
            vm.total_pages, 0,
            "physical PDF page counter is runtime state and must restart at zero"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn corrupt_font_param_table_handles_are_typed_load_failures_not_panics() {
        let mut vm = Vm::new(BATCH_MODE, false).expect("test startup environment");
        vm.fonts[0].param_table = FontParamTableId(99);
        let error = validate_font_param_tables(&vm.state).unwrap_err();
        assert!(
            error.contains("font 0 references parameter table 99"),
            "unexpected diagnostic: {error}"
        );

        vm.fonts[0].param_table = FontParamTableId(0);
        vm.fonts[0].param_count = 8;
        let error = validate_font_param_tables(&vm.state).unwrap_err();
        assert!(
            error.contains("font 0 advertises 8 font parameters, but table 0 has only 7"),
            "unexpected diagnostic: {error}"
        );

        // The public load path turns the same malformed state into a clean
        // error instead of indexing out of bounds during the first query.
        vm.fonts[0].param_table = FontParamTableId(7);
        let state = vm.state;
        let mut bytes = Vec::new();
        FormatState::capture(state)
            .write_format_payload(&mut bytes)
            .unwrap();
        let path = std::env::temp_dir().join(format!(
            "pdflatex-rs-bad-font-param-table-{}.lfmt",
            std::process::id()
        ));
        let mut data = MAGIC.to_vec();
        data.extend_from_slice(&VERSION.to_le_bytes());
        data.extend_from_slice(&bytes);
        std::fs::write(&path, with_ascii_printable(data)).unwrap();

        let mut loader = Vm::new(BATCH_MODE, false).expect("test startup environment");
        let error = loader.load_format(&path.to_string_lossy()).unwrap_err();
        assert!(
            error.contains("font 0 references parameter table 7"),
            "unexpected load diagnostic: {error}"
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn public_format_load_matches_full_snapshot_restore() {
        let mut source = Vm::new(BATCH_MODE, true).expect("test startup environment");
        source.pdf.glyph_to_unicode.define(b"A", b"0041");
        source.pdf.glyph_to_unicode.define(b"ff", b"0066 0066");
        source.files.push(FileData {
            name: "SENTINEL_NAME_OK".to_string(),
            display: "SENTINEL_DISP_OK".to_string(),
            lines: vec![
                b"first line of dumped source".to_vec(),
                b"second line of dumped source".to_vec(),
            ],
            next: 1,
        });
        let format_full = FormatState::capture(source.state);
        let payload = bincode::serialize(&format_full).unwrap();

        // Full FormatState deserialization + re-serialization must remain byte-identical.
        let reloaded_full: FormatState = bincode::deserialize(&payload).unwrap();
        assert_eq!(reloaded_full.files.len(), 1);
        assert_eq!(reloaded_full.files[0].lines.len(), 2);
        let reserialized = bincode::serialize(&reloaded_full).unwrap();
        assert_eq!(
            reserialized, payload,
            "FormatState wire bytes must remain identical across round-trip"
        );

        // The public format omits runtime input while retaining the same
        // persistent state. Only the snapshot codec carries the input lines.
        let mut frame = MAGIC.to_vec();
        frame.extend_from_slice(&VERSION.to_le_bytes());
        format_full.write_format_payload(&mut frame).unwrap();
        assert!(
            !frame
                .windows(b"SENTINEL_NAME_OK".len())
                .any(|w| w == b"SENTINEL_NAME_OK")
        );
        let valid_lfmt = with_ascii_printable(frame);

        let mut vm_fast = Vm::new(BATCH_MODE, true).expect("startup");
        vm_fast.load_format_bytes(&valid_lfmt, "mem.lfmt").unwrap();
        assert!(vm_fast.files.is_empty());
        assert_eq!(
            vm_fast.pdf.glyph_to_unicode.get(b"A"),
            Some(&crate::tounicode::GlyphUnicodeValue::Numeric(0x41))
        );
        assert_eq!(
            vm_fast.pdf.glyph_to_unicode.get(b"ff"),
            Some(&crate::tounicode::GlyphUnicodeValue::RawHex(b"00660066".to_vec()))
        );

        let mut full_state = reloaded_full.restore().unwrap();
        scrub_loaded_state(&mut full_state, vm_fast.host.max_print_line.unwrap_or(79));
        let fast_bytes = bincode::serialize(&FormatState::capture(vm_fast.state)).unwrap();
        // Match clock/start_epoch fields overwritten by load_format_data before comparing.
        let mut vm_ref = Vm::new(BATCH_MODE, true).expect("startup");
        vm_ref.state = full_state;
        vm_ref.eqtb.set_int_par(YEAR_CODE, vm_fast.host.year);
        vm_ref.eqtb.set_int_par(MONTH_CODE, vm_fast.host.month);
        vm_ref.eqtb.set_int_par(DAY_CODE, vm_fast.host.day);
        vm_ref.eqtb.set_int_par(TIME_CODE, vm_fast.host.time);
        vm_ref.pdf.start_epoch = vm_fast.host.start_epoch();
        let ref_bytes = bincode::serialize(&FormatState::capture(vm_ref.state)).unwrap();
        assert_eq!(
            fast_bytes, ref_bytes,
            "public format load must match full FormatState restore after reset"
        );

        let mut vm_err = Vm::new(BATCH_MODE, true).expect("startup");
        assert!(
            vm_err
                .load_format_bytes(&valid_lfmt[..valid_lfmt.len() - 4], "trunc-footer.lfmt")
                .is_err(),
            "truncated footer must fail closed"
        );
    }

    #[test]
    fn format_state_capture_materializes_shared_file_lines_byte_identically() {
        let make_vm = || {
            let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
            vm.files.push(FileData {
                name: "main".to_string(),
                display: "./main.tex".to_string(),
                lines: vec![b"\\documentclass{article}".to_vec(), b"hello".to_vec()],
                next: 1,
            });
            vm.files.push(FileData {
                name: "pkg".to_string(),
                display: "./pkg.sty".to_string(),
                lines: vec![b"\\def\\foo{bar}".to_vec(), b"\\endinput".to_vec()],
                next: 2,
            });
            vm.files.push(FileData {
                name: "empty".to_string(),
                display: "./empty.tex".to_string(),
                lines: Vec::new(),
                next: 0,
            });
            vm.files.push(FileData {
                name: "chap".to_string(),
                display: "./chap.tex".to_string(),
                lines: vec![b"line1".to_vec(), b"line2".to_vec(), b"line3".to_vec()],
                next: 1,
            });
            vm
        };

        let unshared = make_vm();
        let mut frozen = make_vm();
        frozen.pdf = unshared.pdf.clone();
        frozen.eqtb.set_int_par(YEAR_CODE, unshared.eqtb.int_par(YEAR_CODE));
        frozen.eqtb.set_int_par(MONTH_CODE, unshared.eqtb.int_par(MONTH_CODE));
        frozen.eqtb.set_int_par(DAY_CODE, unshared.eqtb.int_par(DAY_CODE));
        frozen.eqtb.set_int_par(TIME_CODE, unshared.eqtb.int_par(TIME_CODE));
        frozen.state.freeze_shared_files();
        assert!(frozen.state.shared_file_lines.is_some());
        assert_eq!(frozen.files[0].lines.len(), 2);
        assert!(frozen.files[1].lines.is_empty());
        assert!(frozen.files[2].lines.is_empty());
        assert!(frozen.files[3].lines.is_empty());
        for fid in 0..4 {
            assert_eq!(frozen.state.file_lines(fid), unshared.files[fid].lines.as_slice());
        }

        let fmt_unshared = FormatState::capture(unshared.state);
        let fmt_frozen = FormatState::capture(frozen.state);
        assert_eq!(fmt_frozen.files.len(), 4);
        for fid in 0..4 {
            assert_eq!(fmt_frozen.files[fid].lines, fmt_unshared.files[fid].lines);
        }
        let bytes_unshared = bincode::serialize(&fmt_unshared).unwrap();
        let bytes_frozen = bincode::serialize(&fmt_frozen).unwrap();
        assert_eq!(
            bytes_frozen, bytes_unshared,
            "FormatState wire bytes must be identical whether captured from shared or unshared files"
        );

        let mut frame = MAGIC.to_vec();
        frame.extend_from_slice(&VERSION.to_le_bytes());
        fmt_frozen.write_format_payload(&mut frame).unwrap();
        let valid_lfmt = with_ascii_printable(frame);
        let mut reloaded = Vm::new(BATCH_MODE, true).expect("startup");
        reloaded.load_format_bytes(&valid_lfmt, "mem-shared.lfmt").unwrap();
        assert!(reloaded.files.is_empty());
        assert!(reloaded.state.shared_file_lines.is_none());
    }
}
