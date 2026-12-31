//! The single consuming shipout hook (`pdftex.web:19107-19150`, §5.2).
//!
//! The order is source-exact and matters: completed-box header, first-output
//! document settings, count label, diagnostics box dump, then the huge-page
//! check **before** per-shipout initialization or traversal.  A rejected huge
//! page executes no deferred write from the box, commits no page, and still
//! takes the common postlude (closing `]`, `dead_cycles=0`, flush once).

use crate::Vm;
use crate::eqtb::GlueSpec;
use crate::eqtb::*;
use crate::fonts::{FONT_MAX, FONT_MEM_SIZE, read_font_info_io};
use crate::ids::{CsId, FontId, NodeId, TokenList};
use crate::nodes::{
    A_LEADERS, BoxNode, C_LEADERS, ColorStackCommand, MAX_DIMEN, NULL_FLAG, Node, PdfWhatsit,
    Whatsit,
};
use crate::pdf::content::{self, ContentBuilder, format_mag_bp};
use crate::pdf::graphics::parse_matrix;
use crate::pdf::link::{
    LinkLevel, MarkNodeRef, PageAnnot, PageDest, PageLink, PdfAction, PdfActionKind, PdfDestId,
    PdfDestType, PdfLinkData, PdfMarkGeometry, PdfRect,
};
use crate::pdf::vf::{self, PacketReader, RawLocal, VfKind, VfLocal, VfSink};
use std::borrow::Cow;
use crate::pdf::object::ObjectBody;
use crate::pdf::{PdfConfig, PdfDocument, PdfObjId, PdfObjectKind};

/// `\shipout` is `\leader_ship` with `a_leaders-1` (`tex.web:20827`);
/// leaders use the adjacent codes 100..102.
pub const SHIP_OUT_CODE: i32 = 99;

/// Where a consuming shipout came from.  Both paths are pages in M3.1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipoutSource {
    Explicit,
    DefaultOutput,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RejectReason {
    HugePage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipoutOutcome {
    Shipped { page: PdfObjId },
    Rejected { reason: RejectReason },
}

/// Result of writing one Form XObject.  A huge form is a recoverable source
/// rejection, not a fatal PDF error: no stream/resources are allocated, the
/// owned box is flushed once, and the caller continues (a later valid page in
/// the same job must survive).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FormWriteOutcome {
    Written,
    Rejected { reason: RejectReason },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShipoutError {
    PdfOutputDisabled,
    UnsupportedNode {
        node: &'static str,
        at: NodeId,
    },
    UnsupportedWhatsit {
        node: &'static str,
        at: NodeId,
    },
    MissingFontFace {
        font: FontId,
        name: String,
    },
    DimensionOverflow {
        at: NodeId,
    },
    InvalidPageBox,
    UnsupportedConfig(&'static str),
    Setup(&'static str),
    /// `pdftex.web`'s `pdf_error` (fatal, PDF removed): the `\pdfsetmatrix`
    /// token list did not contain exactly four numbers.
    PdfError {
        primitive: &'static str,
        message: &'static str,
    },
    /// A virtual-font error (`bad_vf`, `packet_byte`, `store_scaled_f`).
    /// `tag` is the source error's parenthesized identifier.
    VirtualFont {
        tag: String,
        message: String,
    },
    /// `overflow` inside a virtual-font packet (`pdftex.web:18352-18354`).
    VirtualFontCapacity {
        what: &'static str,
        limit: i32,
    },
    /// `pdfshipoutend`: unmatched `\pdfsave` at the end of a page or form.
    UnmatchedPdfSaves {
        count: usize,
        form: bool,
    },
    /// A raw object was referenced on a page but its reserved slot was never
    /// defined.  Source writes its freed `pdf_mem` sentinel (`\CLOBBERED.`);
    /// this port rejects the unresolved reference instead of emitting an
    /// in-use empty/garbage object.
    UnresolvedRawObject(i32),
    /// `overflow("pdf link stack size", pdf_max_link_level)` at shipout.
    LinkStackOverflow(usize),
    Io(String),
}

impl ShipoutError {
    fn message(&self) -> String {
        match self {
            ShipoutError::PdfOutputDisabled => {
                "\\pdfoutput is not positive; pdflatex-rs has no DVI output".to_string()
            }
            ShipoutError::UnsupportedNode { node, at } => {
                format!("unsupported shipout node {node} at {}", at.0)
            }
            ShipoutError::UnsupportedWhatsit { node, at } => {
                format!("unsupported shipout whatsit {node} at {}", at.0)
            }
            ShipoutError::MissingFontFace { font, name } => {
                format!("missing font face for font {} ({name})", font.0)
            }
            ShipoutError::DimensionOverflow { at } => {
                format!("shipout coordinate overflow at node {}", at.0)
            }
            ShipoutError::InvalidPageBox => "invalid PDF page dimensions".to_string(),
            ShipoutError::UnsupportedConfig(what) => {
                format!("unsupported PDF configuration: {what}")
            }
            ShipoutError::Setup(what) => format!("pdfTeX error (setup): {what}"),
            ShipoutError::PdfError { primitive, message } => {
                format!("pdfTeX error ({primitive}): {message}")
            }
            ShipoutError::VirtualFont { tag, message } => {
                format!("pdfTeX error ({tag}): {message}")
            }
            ShipoutError::VirtualFontCapacity { what, limit } => {
                format!("TeX capacity exceeded, sorry [{what}={limit}]")
            }
            ShipoutError::UnmatchedPdfSaves { count, form } => {
                format!(
                    "{count} unmatched \\pdfsave after {} shipout",
                    if *form { "form" } else { "page" }
                )
            }
            ShipoutError::UnresolvedRawObject(n) => {
                format!("pdfTeX error (ext1): referenced object {n} was never defined")
            }
            ShipoutError::LinkStackOverflow(n) => {
                format!("TeX capacity exceeded, sorry [pdf link stack size={n}]")
            }
            ShipoutError::Io(e) => e.clone(),
        }
    }
}

/// Private ownership wrapper: `take` can hand the root to exactly one
/// cleanup path.
pub struct ShipoutBox(Option<NodeId>);

impl ShipoutBox {
    pub(crate) fn new(root: NodeId) -> ShipoutBox {
        ShipoutBox(Some(root))
    }

    fn root(&self) -> Option<NodeId> {
        self.0
    }

    fn take(&mut self) -> Option<NodeId> {
        self.0.take()
    }
}

#[derive(Clone, Copy)]
struct Cursor {
    h: i64,
    v: i64,
}

/// `vf_stack_record` (`pdftex.web:18357`): the packet-local `w/x/y/z`
/// accumulators and cursor saved by `push`.
#[derive(Clone, Copy)]
struct VfStackEntry {
    h: i64,
    v: i64,
    w: i32,
    x: i32,
    y: i32,
    z: i32,
}

/// Resolve VF local font definitions through the VM and print the source's
/// non-fatal checksum/design-size diagnostics.
struct VfRuntimeSink<'a> {
    vm: &'a mut Vm,
    vf_name: String,
    vf_font: FontId,
}

impl VfSink for VfRuntimeSink<'_> {
    fn resolve_local(&mut self, local: &RawLocal) -> FontId {
        let font = self.vm.vf_load_local(&local.name, local.size);
        if font != FontId::NULL {
            // `vf_def_font` (`pdftex.web:18103-18108`): when the virtual font
            // itself carries expansion parameters, every local physical font
            // receives the same declaration.  This is what lets a later
            // `auto_expand_vf` synthesize expanded local variants that still
            // resolve through their base map entry.
            self.vm.vf_apply_local_expansion(font, self.vf_font);
        }
        font
    }

    fn local_resolved(&mut self, local: &RawLocal, font: FontId) {
        if font == FontId::NULL {
            return;
        }
        let info = self.vm.font(font);
        let checksum_bad = local.check_sum.iter().any(|&b| b != 0)
            && info.check_sum != 0
            && local.check_sum != info.check_sum.to_be_bytes();
        let design_bad = local.design_size != info.design_size;
        if checksum_bad {
            let line = format!(
                "checksum mismatch in local font {} in virtual font {}.vf ignored.",
                local.name, self.vf_name
            );
            self.vm.print_nl(&line);
        }
        if design_bad {
            let line = format!(
                "design size mismatch in local font {} in virtual font {}.vf ignored.",
                local.name, self.vf_name
            );
            self.vm.print_nl(&line);
        }
    }

    fn warn(&mut self, line: &str) {
        self.vm.print_nl(line);
    }
}

fn vf_shipout_error(error: vf::VfError) -> ShipoutError {
    ShipoutError::VirtualFont {
        tag: error.tag,
        message: error.message,
    }
}

/// Position arguments source passes to `do_annot`/`do_link`/`do_dest`
/// (`pdftex.web:37022-37031`, `:37108-37116`).
#[derive(Clone, Copy)]
struct MarkAnchor {
    left_edge: i64,
    y: i64,
}

/// Page/form-local resource lists (`pdf_font_list`/`pdf_xform_list`).
/// Per-shipout cache entry for a `VfKind::Real` font whose first-use
/// `ensure_vf_kind` + `pdf_font_for` + `resources.add_font` already succeeded
/// during the current page or Form XObject traversal.
#[derive(Clone, Copy)]
struct ResolvedRealFont {
    canonical: u32,
    doc_font_index: u32,
    size_sp: i32,
    tm_a: i32,
}

/// Per-shipout cached font entry: either a physical (`VfKind::Real`) font or a
/// virtual font whose default local font is already a resolved physical font.
#[derive(Clone)]
enum ResolvedShipoutFont {
    Real(ResolvedRealFont),
    SimpleVf {
        local_font: FontId,
        local_real: ResolvedRealFont,
        simple_chars: std::rc::Rc<[Option<u8>; 256]>,
    },
}

/// Fonts are shared globally by canonical number; XObjects are recorded once
/// per object number in first-reference order.
#[derive(Default)]
struct PdfResources {
    fonts: Vec<(u32, PdfObjId)>,
    xforms: Vec<PdfObjId>,
    images: Vec<PdfObjId>,
    resolved: Vec<Option<ResolvedShipoutFont>>,
}

impl PdfResources {
    #[inline]
    fn resolved_font(&self, font: FontId) -> Option<&ResolvedShipoutFont> {
        self.resolved.get(font.0 as usize).and_then(Option::as_ref)
    }

    #[inline]
    fn resolved_real_font(&self, font: FontId) -> Option<ResolvedRealFont> {
        match self.resolved_font(font) {
            Some(ResolvedShipoutFont::Real(real)) => Some(*real),
            _ => None,
        }
    }

    fn cache_real_font(&mut self, font: FontId, resolved: ResolvedRealFont) {
        let index = font.0 as usize;
        if self.resolved.len() <= index {
            self.resolved.resize(index + 1, None);
        }
        self.resolved[index] = Some(ResolvedShipoutFont::Real(resolved));
    }

    fn cache_simple_vf(
        &mut self,
        font: FontId,
        local_font: FontId,
        local_real: ResolvedRealFont,
        simple_chars: std::rc::Rc<[Option<u8>; 256]>,
    ) {
        let index = font.0 as usize;
        if self.resolved.len() <= index {
            self.resolved.resize(index + 1, None);
        }
        self.resolved[index] = Some(ResolvedShipoutFont::SimpleVf {
            local_font,
            local_real,
            simple_chars,
        });
    }

    fn add_font(&mut self, resource: u32, object: PdfObjId) {
        if !self.fonts.iter().any(|(r, _)| *r == resource) {
            self.fonts.push((resource, object));
        }
    }

    fn add_xform(&mut self, object: PdfObjId) {
        if !self.xforms.contains(&object) {
            self.xforms.push(object);
        }
    }

    fn add_image(&mut self, object: PdfObjId) {
        if !self.images.contains(&object) {
            self.images.push(object);
        }
    }
}

impl Vm {
    /// Shared consuming hook.  The caller has already removed the root from
    /// its owning list/register; it is consumed and flushed exactly once.
    pub(crate) fn ship_out_box(&mut self, root: NodeId, source: ShipoutSource) {
        let mut boxed = ShipoutBox::new(root);
        let result = self.ship_out_inner(&boxed, source);
        self.nodes.flush_node_list(boxed.take());
        if let Err(e) = result {
            self.report_pdf_error(&e);
        }
    }

    /// Print a fatal PDF backend error exactly as `pdf_error`/`pdftex_fail`
    /// and discard the in-progress document.  Also used by `\immediate`
    /// object writes at scan time.
    pub(crate) fn report_pdf_error(&mut self, e: &ShipoutError) {
        self.pdf_doc = None;
        self.pdf_aborted = true;
        match e {
            ShipoutError::Setup(message) => {
                self.normalize_selector();
                self.print_err("pdfTeX error (setup): ");
                self.print_str(message);
                self.clear_help();
                self.error();
                self.print_nl("!  ==> Fatal error occurred, no output PDF file produced!");
                self.history = crate::cmd::FATAL_ERROR_STOP;
                self.done = true;
                self.fatal = true;
            }
            ShipoutError::PdfError { primitive, message } => {
                // `pdf_error`/`succumb` (`pdftex.web:15627`): print the
                // error, add the terminating `.` through `error`, and
                // then the fatal no-PDF line.  The PDF file is removed.
                self.normalize_selector();
                self.print_err("pdfTeX error (");
                self.print_str(primitive);
                self.print_str("): ");
                self.print_str(message);
                self.clear_help();
                self.print_char(b'.' as i32);
                self.print_nl("");
                self.print_nl("!  ==> Fatal error occurred, no output PDF file produced!");
                self.history = crate::cmd::FATAL_ERROR_STOP;
                self.done = true;
                self.fatal = true;
                self.pdf_aborted = true;
            }
            ShipoutError::VirtualFont { tag, message } => {
                // `pdf_error` (`pdftex.web:15627`) with the source's tag.
                self.normalize_selector();
                self.print_err("pdfTeX error (");
                self.print_str(tag);
                self.print_str("): ");
                self.print_str(message);
                self.clear_help();
                self.print_char(b'.' as i32);
                self.print_nl("");
                self.print_nl("!  ==> Fatal error occurred, no output PDF file produced!");
                self.history = crate::cmd::FATAL_ERROR_STOP;
                self.done = true;
                self.fatal = true;
                self.pdf_aborted = true;
            }
            ShipoutError::VirtualFontCapacity { what, limit } => {
                self.normalize_selector();
                self.print_err("TeX capacity exceeded, sorry [");
                self.print_str(what);
                self.print_char(b'=' as i32);
                self.print_int(*limit);
                self.print_char(b']' as i32);
                self.clear_help();
                self.error();
                self.print_nl("!  ==> Fatal error occurred, no output PDF file produced!");
                self.history = crate::cmd::FATAL_ERROR_STOP;
                self.done = true;
                self.fatal = true;
                self.pdf_aborted = true;
            }
            ShipoutError::UnresolvedRawObject(n) => {
                self.normalize_selector();
                self.print_err("pdfTeX error (ext1): ");
                self.print_str(&format!("referenced object {n} was never defined"));
                self.clear_help();
                self.print_char(b'.' as i32);
                self.print_nl("");
                self.print_nl("!  ==> Fatal error occurred, no output PDF file produced!");
                self.history = crate::cmd::FATAL_ERROR_STOP;
                self.done = true;
                self.fatal = true;
                self.pdf_aborted = true;
            }
            ShipoutError::UnmatchedPdfSaves { count, form } => {
                // `pdftex_fail` (`utils.c:1367`): `!pdfTeX error:
                // <invocation>: N unmatched \pdfsave after page/form shipout`.
                self.normalize_selector();
                self.print_nl("!pdfTeX error: ");
                self.print_str(crate::host::invocation_name());
                self.print_str(": ");
                self.print_int(i32::try_from(*count).unwrap_or(i32::MAX));
                self.print_str(" unmatched \\pdfsave after ");
                self.print_str(if *form {
                    "form shipout"
                } else {
                    "page shipout"
                });
                self.print_nl("");
                self.print_nl(" ==> Fatal error occurred, no output PDF file produced!");
                self.history = crate::cmd::FATAL_ERROR_STOP;
                self.done = true;
                self.fatal = true;
                self.pdf_aborted = true;
            }
            ShipoutError::LinkStackOverflow(n) => {
                self.normalize_selector();
                self.print_err("TeX capacity exceeded, sorry [pdf link stack size=");
                self.print_int(i32::try_from(*n).unwrap_or(i32::MAX));
                self.print_char(b']' as i32);
                self.clear_help();
                self.error();
                self.print_nl("!  ==> Fatal error occurred, no output PDF file produced!");
                self.history = crate::cmd::FATAL_ERROR_STOP;
                self.done = true;
                self.fatal = true;
                self.pdf_aborted = true;
            }
            _ => self.fatal_error(&format!("*** (pdflatex-rs: {})", e.message())),
        }
    }

    fn ship_out_inner(
        &mut self,
        root: &ShipoutBox,
        _source: ShipoutSource,
    ) -> Result<ShipoutOutcome, ShipoutError> {
        if self.pdf_doc.is_none() && self.eqtb.int_par(PDF_OUTPUT_CODE) <= 0 {
            return Err(ShipoutError::PdfOutputDisabled);
        }
        let tracing = self.eqtb.int_par(TRACING_OUTPUT_CODE);
        if tracing > 0 {
            self.print_nl("");
            self.print_ln();
            self.print_str("Completed box being shipped out");
        }

        // First PDF output: document-wide settings.  This happens before the
        // page label and the huge-page check, as in pdf_ship_out.  An earlier
        // `\immediate\pdfobj` may already have started the file/version; the
        // page-level settings are still frozen here at the first shipout.
        self.init_pdf_document()?;
        let p = root.root().ok_or(ShipoutError::InvalidPageBox)?;
        let box_node = match self.nodes.get(p).cloned() {
            Some(Node::HList(b)) | Some(Node::VList(b)) => b,
            _ => {
                return Err(ShipoutError::UnsupportedNode {
                    node: node_name(&self.nodes, p),
                    at: p,
                });
            }
        };

        // `[count0.count1...]` through the last nonzero count, never modified.
        if self.term_offset > self.max_print_line.saturating_sub(9) {
            self.print_ln();
        } else if self.term_offset > 0 || self.file_offset > 0 {
            self.print_char(b' ' as i32);
        }
        self.print_char(b'[' as i32);
        let mut j = 9i32;
        while j > 0 && self.eqtb.int_regs.get(j as u16) == 0 {
            j -= 1;
        }
        for k in 0..=j {
            self.print_int(self.eqtb.int_regs.get(k as u16));
            if k < j {
                self.print_char(b'.' as i32);
            }
        }
        self.host.flush_term();

        if tracing > 0 {
            self.print_char(b']' as i32);
            self.begin_diagnostic();
            self.show_box(p);
            self.end_diagnostic(true);
        }

        // Huge-page check precedes per-shipout objects and all traversal.  The
        // same source predicate applies to Form XObjects (`write_form_contents`).
        if self.box_is_huge(&box_node) {
            self.report_huge_box(p, tracing);
            self.shipout_postlude(tracing);
            return Ok(ShipoutOutcome::Rejected {
                reason: RejectReason::HugePage,
            });
        }

        self.validate_fixed_pdf_config()?;
        self.prepare_shipout_mag();

        let (media_width, media_height, cur_h_offset, cur_v_offset) =
            self.page_dimensions(&box_node)?;
        let config = *self.pdf_doc.as_ref().expect("initialized above").config();
        // `<Initialize variables as pdf_ship_out begins>` reserves the
        // resource dictionary, Page object and content stream before any
        // traversal, so `\pdflastobj` observes the same implicit allocation
        // points as pdfTeX.
        let page_number = self.total_pages + 1;
        let build = self
            .pdf_doc
            .as_mut()
            .expect("initialized above")
            .begin_page(&mut self.state.pdf_objects, page_number);
        self.pdf_pending_objects.clear();
        // `<Initialize variables as pdf_ship_out begins>` resets
        // `pdf_page_group_val` per page/form.
        self.pdf_page_group_val = None;
        self.pdf_shipping_page = true;
        // Page-local XObject list doubles as `<Write out pending forms>`
        // input, exactly like `pdf_xform_list`.
        self.pdf_cur_page_height = media_height;
        self.pdf_marks.begin_page();
        let mut cursor = Cursor {
            h: cur_h_offset as i64,
            v: box_node.height as i64 + cur_v_offset as i64,
        };
        let mut builder = ContentBuilder::new(config.decimal_digits, media_height);
        if config.mag != 1000 {
            builder.print_real(config.mag, 3);
            builder.push_str(" 0 0 ");
            builder.print_real(config.mag, 3);
            builder.push_str(" 0 0 cm\n");
        }
        // `pdfshipoutbegin(true)` (`pdftex.web:19247`): empty position stack
        // before the page-start color replay and traversal.
        self.pdf_graphics.begin_page(media_height);
        // `pdfshipoutbegin(true)` sets `page_mode` before the page-start
        // color replay.
        self.pdf_color.begin_shipout(true);
        // `pdf_out_colorstack_startpage` (`pdftex.web:18642`, called at
        // `:19249`): page-flagged stacks replay their current literal at the
        // start of every page, after the magnification matrix.
        for literal in self.pdf_color.start_page() {
            builder
                .literal(&literal.data, literal.mode, cursor.h, cursor.v)
                .map_err(|_| ShipoutError::DimensionOverflow { at: p })?;
        }
        let mut resources = PdfResources::default();
        let traversal = match self.nodes.get(p) {
            Some(Node::VList(_)) => {
                self.vlist_out(p, &box_node, &mut builder, &mut cursor, &mut resources, -1)
            }
            Some(Node::HList(_)) => {
                self.hlist_out(p, &box_node, &mut builder, &mut cursor, &mut resources, -1)
            }
            _ => unreachable!("checked above"),
        };
        traversal?;
        builder.end_text();
        // `pdfshipoutend` runs after `pdf_end_text` (`pdftex.web:19272`):
        // an unmatched `\pdfsave` is a fatal error and the page is not
        // committed (the whole PDF is removed, as `pdftex_fail` does).
        self.pdf_graphics
            .end_page()
            .map_err(|count| ShipoutError::UnmatchedPdfSaves { count, form: false })?;

        // `<Write out pending raw objects>` runs in `<Finish shipping>`, after
        // the Page object and its Parent Pages allocation; defer it until
        // then so object-stream container numbers match the source.
        let pending = std::mem::take(&mut self.pdf_pending_objects);

        // Page attributes and resources are read when the page object and
        // resources dictionary are written, i.e. after traversal.  Deferred
        // writes during shipout can therefore change the current page.
        let page_attr = self.pdf_raw_page_attr();
        let page_resources = self.pdf_raw_page_resources();

        // Accepted traversal: increment the physical total and commit the
        // page.  `PdfDocument`'s page vector is separate from total_pages.
        self.total_pages += 1;
        let total_pages = self.total_pages;
        // `<Generate parent pages object>` happens while the source writes
        // the Page object, before pending marks.  A link action that
        // references a forward page/destination therefore allocates after the
        // new Pages object, exactly as pdfTeX does.  Begin the Page object
        // first: its object-stream container consumes an object number before
        // the Pages object (`pdf_begin_dict` precedes the `/Parent` field).
        self.state.pdf_objects.begin_object(build.page, 1);
        self.pdf_doc
            .as_mut()
            .expect("initialized above")
            .ensure_pages(&mut self.state.pdf_objects, total_pages);
        // `<Write out resource lists>` begins with pending raw objects.
        self.write_pending_raw_objects(&pending)?;
        // The Page dictionary reads `pdf_page_group_val` while it is written,
        // before `<Write out resource lists>` in the source.  Our page/finish
        // order is deferred, so capture the traversal-time value before form
        // output (which resets the global for its own local stream).
        let page_group = self.pdf_page_group_val;

        // `<Write out resource lists>` (`pdftex.web:19214-19222`): pending
        // images are emitted before pending forms, and both before marks and
        // the resources dictionary.  Recursive form output has its own local
        // lists.
        let pending_images = resources.images.clone();
        self.write_pending_images(&pending_images)?;
        let pending_forms = resources.xforms.clone();
        self.write_pending_forms(&pending_forms)?;
        let (annots, mark_bodies) = self.finalize_page_marks(build.page, media_height)?;
        let xform_refs: Vec<(i32, PdfObjId)> = resources
            .xforms
            .iter()
            .filter_map(|id| {
                self.state
                    .pdf_objects
                    .form_info(*id)
                    .map(|info| (info, *id))
            })
            .collect();
        let image_refs: Vec<(i32, PdfObjId)> = resources
            .images
            .iter()
            .filter_map(|id| {
                self.state
                    .pdf_objects
                    .ximage_info(*id)
                    .map(|info| (info, *id))
            })
            .collect();
        let image_procset = self.image_procset(&resources.images);
        let content_monochrome_only = builder.is_monochrome_only();
        let page = self
            .pdf_doc
            .as_mut()
            .expect("initialized above")
            .finish_page_with_pool(
                &mut self.state.pdf_objects,
                build,
                builder.into_bytes(),
                media_width,
                media_height,
                &resources.fonts,
                &xform_refs,
                &image_refs,
                image_procset,
                &annots,
                &mark_bodies,
                page_attr.as_deref(),
                page_resources.as_deref(),
                total_pages,
                page_group,
                content_monochrome_only,
                Some(&self.pdf_workers),
                self.host.pdf_resource_cache(),
            )
            .map_err(ShipoutError::Io)?;
        // Imported Type 1 replacement performs its map lookup while writing
        // the source-page Form; emit any deferred map diagnostics now.
        self.flush_pdf_font_warnings();
        self.shipout_postlude(tracing);
        Ok(ShipoutOutcome::Shipped { page })
    }

    /// Resolve a VM font to its PDF resource.  Sharing uses the exact TFM
    /// name (hence the same map identity) at any size; `/F<canonical>` is the
    /// first VM font number that introduced the resource.  An automatically
    /// expanded font shares the base font's program, `/BaseFont`, `/Widths`
    /// and resource object (`pdftex.web:16126-16160`); only `Tm a` differs.
    fn pdf_font_for(
        &mut self,
        font: FontId,
        code: u8,
    ) -> Result<(u32, i32, PdfObjId, i32, usize), ShipoutError> {
        let mut resource_font = font;
        while let Some(base) = self.font_expand.auto_expand_base(resource_font) {
            resource_font = base;
        }
        // The map/face lookup runs on the first use of every distinct `FontId`
        // in source order, so a sharing size performs its own `fmlookup` and
        // any warning/failure appears at the same glyph.  The owned `FontInfo`
        // snapshot is only needed when this call creates the resource.
        let pk_res = {
            let doc = self.pdf_doc.as_ref().expect("initialized");
            let fallback = crate::pdf::pk::effective_pk_resolution(
                self.state.eqtb.int_par(PDF_PK_RESOLUTION_CODE),
            );
            doc.pk_resolution_or(fallback)
        };
        let face_result = {
            let info = &self.state.fonts[resource_font.0 as usize];
            self.pdf_font_cache
                .face_io_with_pk(&mut self.host, resource_font, info, pk_res)
        };
        self.flush_pdf_font_warnings();
        let face = face_result.map_err(|e| ShipoutError::MissingFontFace {
            font: resource_font,
            name: e.0.clone(),
        })?;
        let is_pk = face.is_pk();
        let existing = {
            let info = &self.state.fonts[resource_font.0 as usize];
            self.pdf_doc
                .as_ref()
                .expect("initialized")
                .font_resource_entry_for(&info.name, info.size, is_pk)
        };
        let (canonical, object, doc_font_index) = match existing {
            Some(resource) => resource,
            None => {
                let info = self.font(resource_font).clone();
                let x_height = self.font_param(resource_font, 5).unwrap_or(0);
                let canonical = self
                    .pdf_doc
                    .as_ref()
                    .expect("initialized")
                    .canonical_font_for(&info.name, info.size, is_pk)
                    .unwrap_or(resource_font.0);
                let (object, doc_font_index) =
                    self.pdf_doc.as_mut().expect("initialized").use_font_entry(
                        &mut self.state.pdf_objects,
                        canonical,
                        face,
                        info,
                        x_height,
                    );
                (canonical, object, doc_font_index)
            }
        };
        self.pdf_doc
            .as_mut()
            .expect("initialized")
            .mark_char_at(doc_font_index, code);
        self.font_expand.mark_used(font);
        // pdf_init_font recursively initializes an auto-expanded font's
        // base (pdftex.web:16126-16135); pdf_use_font marks that base used.
        // It must participate in the final ascending attribute merge even
        // when only its expanded variants emitted glyphs. Loaded but unused
        // sizes remain excluded.
        let mut used_base = font;
        while let Some(base) = self.font_expand.auto_expand_base(used_base) {
            self.font_expand.mark_used(base);
            used_base = base;
        }
        let tm_a = self.font_expand.auto_expand_ratio(font);
        Ok((canonical, self.font(font).size, object, tm_a, doc_font_index))
    }

    /// `tfm_lookup`/`read_font_info` for a VF local font (`pdftex.web:17500`,
    /// `18070-18111`).  Local fonts are ordinary `font_info` records; source
    /// `tfm_lookup` reuses one with the same name and scaled size.
    fn vf_load_local(&mut self, name: &str, size: i32) -> FontId {
        let existing = if size != 0 {
            self.fonts
                .iter()
                .enumerate()
                .skip(1)
                .find(|(_, font)| font.name == name && font.size == size)
                .map(|(index, _)| FontId(index as u32))
        } else {
            self.fonts
                .iter()
                .enumerate()
                .skip(1)
                .find(|(_, font)| font.name == name)
                .map(|(index, _)| FontId(index as u32))
        };
        if let Some(font) = existing {
            return font;
        }
        match read_font_info_io(&mut self.host, name, "", size) {
            Ok(mut parsed) => {
                let used: usize = self.fonts.iter().map(|font| font.words).sum();
                if self.font_ptr().0 as usize == FONT_MAX
                    || used + parsed.info.words > FONT_MEM_SIZE
                {
                    self.report_font_no_room(CsId(NULL_CS as u32), name, "", size);
                    FontId::NULL
                } else {
                    parsed.info.hyphen_char = self.eqtb.int_par(DEFAULT_HYPHEN_CHAR_CODE);
                    parsed.info.skew_char = self.eqtb.int_par(DEFAULT_SKEW_CHAR_CODE);
                    self.install_parsed_font(parsed)
                }
            }
            Err(error) => {
                self.report_font_error(CsId(NULL_CS as u32), name, "", size, error);
                FontId::NULL
            }
        }
    }

    /// `vf_def_font`'s expansion propagation (`pdftex.web:18103-18108`):
    /// local fonts inherit the virtual font's step/auto flag and limits.
    fn vf_apply_local_expansion(&mut self, local: FontId, vf_font: FontId) {
        let Some(outer) = self.font_expand.get(vf_font).cloned() else {
            return;
        };
        if outer.step == 0 {
            return;
        }
        let stretch_limit = outer
            .stretch
            .and_then(|font| self.font_expand.get(font))
            .map(|info| info.expand_ratio)
            .unwrap_or(0);
        let shrink_limit = outer
            .shrink
            .and_then(|font| self.font_expand.get(font))
            .map(|info| -info.expand_ratio)
            .unwrap_or(0);
        self.set_expand_params(
            local,
            outer.auto_expand,
            stretch_limit,
            shrink_limit,
            outer.step,
            outer.expand_ratio,
        );
    }

    /// `do_vf`/`auto_expand_vf` (`pdftex.web:18113-18341`) reduced to the
    /// runtime font classification.  The first character output from a font
    /// looks for `<tfm>.vf`; a hit makes it virtual, a miss makes it real.
    fn ensure_vf_kind(&mut self, font: FontId) -> Result<VfKind, ShipoutError> {
        if let Some(kind) = self.pdf_vf.kind(font) {
            return Ok(kind);
        }
        // `auto_expand_vf`: an automatically expanded font whose base is
        // virtual reuses the base packets and expands each local font.
        let expand = self.font_expand.get(font).cloned().unwrap_or_default();
        if expand.auto_expand {
            if let Some(base) = expand.blink {
                if self.ensure_vf_kind(base)? == VfKind::Virtual {
                    let base_vf =
                        self.pdf_vf
                            .font(base)
                            .ok_or_else(|| ShipoutError::VirtualFont {
                                tag: "vf".to_string(),
                                message: "missing virtual font".to_string(),
                            })?;
                    let mut locals = Vec::with_capacity(base_vf.locals.len());
                    for local in &base_vf.locals {
                        let expanded = self.auto_expand_font(local.font, expand.expand_ratio);
                        if expanded != FontId::NULL {
                            self.copy_expand_params(expanded, local.font, expand.expand_ratio);
                        }
                        locals.push(VfLocal {
                            external: local.external,
                            font: expanded,
                        });
                    }
                    let parsed = vf::ParsedVf {
                        locals,
                        default_local: base_vf.default_local,
                        packets: base_vf.packets.clone(),
                    };
                    self.pdf_vf.insert(font, parsed);
                    self.pdf_vf.set_kind(font, VfKind::Virtual);
                    return Ok(VfKind::Virtual);
                }
            }
        }

        if self.pdf_vf.is_known_real_name(&self.state.fonts[font.0 as usize].name) {
            self.pdf_vf.set_kind(font, VfKind::Real);
            return Ok(VfKind::Real);
        }
        let file = format!("{}.vf", self.state.fonts[font.0 as usize].name);
        let Some((path, _display)) = self.host.find_file_io(&file, pdflatex_rs_kpse::Format::Vf)
        else {
            let name = self.state.fonts[font.0 as usize].name.clone();
            self.pdf_vf.mark_real_name(&name);
            self.pdf_vf.set_kind(font, VfKind::Real);
            return Ok(VfKind::Real);
        };
        let info = self.font(font).clone();
        let data = self
            .host
            .read_file_io(&path, crate::session::ReadMode::Whole)
            .ok_or_else(|| ShipoutError::VirtualFont {
                tag: "vf".to_string(),
                message: "unexpected EOF or error".to_string(),
            })?;
        let mut sink = VfRuntimeSink {
            vm: self,
            vf_name: info.name.clone(),
            vf_font: font,
        };
        let parsed = vf::parse_vf(&data, &info, &mut sink).map_err(vf_shipout_error)?;
        self.pdf_vf.insert(font, parsed);
        self.pdf_vf.set_kind(font, VfKind::Virtual);
        Ok(VfKind::Virtual)
    }

    /// `output_one_char` (`pdftex.web:18440-18449`): classify the font, then
    /// either paint one physical glyph or interpret its virtual packet.
    /// Returns the character's advance width in `font`; the caller applies the
    /// outer font's advance after this returns.
    #[allow(clippy::too_many_arguments)]
    fn vf_output_char(
        &mut self,
        font: FontId,
        character: u8,
        content: &mut ContentBuilder,
        cursor: &mut Cursor,
        resources: &mut PdfResources,
        depth: i32,
        at: NodeId,
    ) -> Result<i32, ShipoutError> {
        if let Some(cached) = resources.resolved_font(font) {
            match cached {
                ResolvedShipoutFont::Real(resolved) => {
                    return self.pdf_emit_cached_char(
                        font, character, *resolved, content, cursor, at,
                    );
                }
                ResolvedShipoutFont::SimpleVf {
                    local_font,
                    local_real,
                    simple_chars,
                } => {
                    if depth < vf::VF_MAX_RECURSION {
                        if let Some(local_char) = simple_chars[character as usize] {
                            self.pdf_emit_cached_char(
                                *local_font,
                                local_char,
                                *local_real,
                                content,
                                cursor,
                                at,
                            )?;
                            return Ok(self.font(font).char_width(character));
                        }
                    }
                    self.vf_do_packet(font, character, content, cursor, resources, depth, at)?;
                    return Ok(self.font(font).char_width(character));
                }
            }
        }
        match self.ensure_vf_kind(font)? {
            VfKind::Virtual => {
                self.vf_do_packet(font, character, content, cursor, resources, depth, at)?;
                if let Some((local_font, simple_chars)) = self.pdf_vf.simple_vf(font) {
                    if let Some(local_real) = resources.resolved_real_font(local_font) {
                        resources.cache_simple_vf(font, local_font, local_real, simple_chars);
                    }
                }
                Ok(self.font(font).char_width(character))
            }
            VfKind::Real => self.pdf_emit_char(font, character, content, cursor, resources, at),
        }
    }

    /// Hot path for a physical font already resolved in this shipout.
    #[inline]
    fn pdf_emit_cached_char(
        &mut self,
        font: FontId,
        character: u8,
        resolved: ResolvedRealFont,
        content: &mut ContentBuilder,
        cursor: &Cursor,
        at: NodeId,
    ) -> Result<i32, ShipoutError> {
        self.pdf_doc
            .as_mut()
            .expect("initialized")
            .mark_char_at(resolved.doc_font_index as usize, character);
        content
            .begin_string(
                cursor.h,
                cursor.v,
                font,
                resolved.canonical,
                resolved.size_sp,
                resolved.tm_a,
            )
            .map_err(|_| ShipoutError::DimensionOverflow { at })?;
        content.print_char(character);
        let width = self.font(font).char_width(character);
        content.advance_char_width(width);
        Ok(width)
    }

    /// One physical character: resolve its Type 1 face, start/extend the PDF
    /// string at `cursor`, paint the code and account for its TFM advance.
    /// The cursor itself is moved by the caller.
    fn pdf_emit_char(
        &mut self,
        font: FontId,
        character: u8,
        content: &mut ContentBuilder,
        cursor: &Cursor,
        resources: &mut PdfResources,
        at: NodeId,
    ) -> Result<i32, ShipoutError> {
        let (resource, size_sp, object, tm_a, doc_font_index) =
            self.pdf_font_for(font, character)?;
        resources.add_font(resource, object);
        if let Ok(doc_font_index) = u32::try_from(doc_font_index) {
            resources.cache_real_font(
                font,
                ResolvedRealFont {
                    canonical: resource,
                    doc_font_index,
                    size_sp,
                    tm_a,
                },
            );
        }
        content
            .begin_string(cursor.h, cursor.v, font, resource, size_sp, tm_a)
            .map_err(|_| ShipoutError::DimensionOverflow { at })?;
        content.print_char(character);
        let width = self.font(font).char_width(character);
        content.advance_char_width(width);
        Ok(width)
    }

    /// `do_vf_packet` (`pdftex.web:18410-18458`): interpret one character
    /// packet using the source's DVI state, restoring `cur_h`/`cur_v` on
    /// return.  Nested virtual fonts recurse through `vf_output_char`.
    #[allow(clippy::too_many_arguments)]
    fn vf_do_packet(
        &mut self,
        vf_font: FontId,
        character: u8,
        content: &mut ContentBuilder,
        cursor: &mut Cursor,
        resources: &mut PdfResources,
        depth: i32,
        at: NodeId,
    ) -> Result<(), ShipoutError> {
        let depth = depth + 1;
        if depth > vf::VF_MAX_RECURSION {
            return Err(ShipoutError::VirtualFontCapacity {
                what: "max level recursion of virtual fonts",
                limit: vf::VF_MAX_RECURSION,
            });
        }
        let saved_h = cursor.h;
        let saved_v = cursor.v;
        let packet = self.pdf_vf.packet(vf_font, character);
        // Fontless rule/movement/special packets are valid (WEB18410-18435).
        // Require a current local font only when a command uses a glyph.
        let mut f = self.pdf_vf.default_local(vf_font);
        let require_font = |font: Option<FontId>| {
            font.ok_or_else(|| ShipoutError::VirtualFont {
                tag: "vf".to_string(),
                message: "undefined local font".to_string(),
            })
        };
        let Some(packet) = packet else {
            cursor.h = saved_h;
            cursor.v = saved_v;
            return Ok(());
        };
        let packet_size = self.font(vf_font).size;
        let mut w = 0i32;
        let mut x = 0i32;
        let mut y = 0i32;
        let mut z = 0i32;
        let mut stack: Vec<VfStackEntry> = Vec::new();
        let mut reader = PacketReader::new(&packet);
        while reader.remaining() > 0 {
            let cmd = reader.byte().map_err(vf_shipout_error)?;
            let mut paint: Option<(u8, bool)> = None;
            match cmd {
                0..=127 => paint = Some((cmd, true)),
                vf::FNT_NUM_0..=vf::FNT_NUM_LAST => {
                    let external = (cmd - vf::FNT_NUM_0) as u32;
                    f = Some(self.vf_local_font(vf_font, external)?);
                }
                vf::FNT1 => {
                    let external = reader.unsigned(1).map_err(vf_shipout_error)?;
                    f = Some(self.vf_local_font(vf_font, external)?);
                }
                vf::PUSH => {
                    if stack.len() == vf::VF_STACK_SIZE {
                        return Err(ShipoutError::VirtualFontCapacity {
                            what: "virtual font stack size",
                            limit: vf::VF_STACK_SIZE as i32,
                        });
                    }
                    stack.push(VfStackEntry {
                        h: cursor.h,
                        v: cursor.v,
                        w,
                        x,
                        y,
                        z,
                    });
                }
                vf::POP => {
                    let Some(entry) = stack.pop() else {
                        return Err(ShipoutError::VirtualFont {
                            tag: "vf".to_string(),
                            message: "more POPs than PUSHs in character".to_string(),
                        });
                    };
                    cursor.h = entry.h;
                    cursor.v = entry.v;
                    w = entry.w;
                    x = entry.x;
                    y = entry.y;
                    z = entry.z;
                }
                vf::SET1..=vf::SET4 => {
                    let value = reader
                        .unsigned((cmd - vf::SET1 + 1) as usize)
                        .map_err(vf_shipout_error)?;
                    if value > 255 {
                        let c = (value & 0xff) as u8;
                        self.char_warning(require_font(f)?, c);
                    } else {
                        paint = Some((value as u8, true));
                    }
                }
                vf::PUT1..=vf::PUT4 => {
                    let value = reader
                        .unsigned((cmd - vf::PUT1 + 1) as usize)
                        .map_err(vf_shipout_error)?;
                    if value > 255 {
                        let c = (value & 0xff) as u8;
                        self.char_warning(require_font(f)?, c);
                    } else {
                        paint = Some((value as u8, false));
                    }
                }
                vf::SET_RULE | vf::PUT_RULE => {
                    let rule_ht = reader.scaled(4, packet_size).map_err(vf_shipout_error)?;
                    let rule_wd = reader.scaled(4, packet_size).map_err(vf_shipout_error)?;
                    if rule_wd > 0 && rule_ht > 0 {
                        content
                            .set_rule(cursor.h, cursor.v, rule_wd as i64, rule_ht as i64)
                            .map_err(|_| ShipoutError::DimensionOverflow { at })?;
                        if cmd == vf::SET_RULE {
                            cursor.h += rule_wd as i64;
                        }
                    }
                }
                vf::RIGHT1..=vf::RIGHT4 => {
                    let value = reader
                        .scaled((cmd - vf::RIGHT1 + 1) as usize, packet_size)
                        .map_err(vf_shipout_error)?;
                    cursor.h += value as i64;
                }
                vf::W0 => cursor.h += w as i64,
                vf::W1..=vf::W4 => {
                    w = reader
                        .scaled((cmd - vf::W0) as usize, packet_size)
                        .map_err(vf_shipout_error)?;
                    cursor.h += w as i64;
                }
                vf::X0 => cursor.h += x as i64,
                vf::X1..=vf::X4 => {
                    x = reader
                        .scaled((cmd - vf::X0) as usize, packet_size)
                        .map_err(vf_shipout_error)?;
                    cursor.h += x as i64;
                }
                vf::DOWN1..=vf::DOWN4 => {
                    let value = reader
                        .scaled((cmd - vf::DOWN1 + 1) as usize, packet_size)
                        .map_err(vf_shipout_error)?;
                    cursor.v += value as i64;
                }
                vf::Y0 => cursor.v += y as i64,
                vf::Y1..=vf::Y4 => {
                    y = reader
                        .scaled((cmd - vf::Y0) as usize, packet_size)
                        .map_err(vf_shipout_error)?;
                    cursor.v += y as i64;
                }
                vf::Z0 => cursor.v += z as i64,
                vf::Z1..=vf::Z4 => {
                    z = reader
                        .scaled((cmd - vf::Z0) as usize, packet_size)
                        .map_err(vf_shipout_error)?;
                    cursor.v += z as i64;
                }
                vf::XXX1 => {
                    let len = reader.unsigned(1).map_err(vf_shipout_error)? as usize;
                    let mut data = Vec::with_capacity(len);
                    for _ in 0..len {
                        data.push(reader.byte().map_err(vf_shipout_error)?);
                    }
                    self.vf_special(&data, content, cursor, at)?;
                }
                vf::NOP => {}
                _ => {
                    return Err(ShipoutError::VirtualFont {
                        tag: "vf".to_string(),
                        message: "invalid DVI command".to_string(),
                    });
                }
            }
            if let Some((paint_char, char_move)) = paint {
                let f = require_font(f)?;
                let width = self.vf_output_char(f, paint_char, content, cursor, resources, depth, at)?;
                if char_move {
                    cursor.h += width as i64;
                }
            }
        }
        cursor.h = saved_h;
        cursor.v = saved_v;
        Ok(())
    }

    fn vf_local_font(&self, vf_font: FontId, external: u32) -> Result<FontId, ShipoutError> {
        self.pdf_vf
            .local(vf_font, external)
            .ok_or_else(|| ShipoutError::VirtualFont {
                tag: "vf".to_string(),
                message: "local font not found".to_string(),
            })
    }

    /// `literal(s, scan_special, false)` for an `xxx` packet command.  Only a
    /// leading `PDF:`/`pdf:` payload is printed; non-PDF specials are silent
    /// because the source passes `warn=false`.
    fn vf_special(
        &mut self,
        data: &[u8],
        content: &mut ContentBuilder,
        cursor: &Cursor,
        at: NodeId,
    ) -> Result<(), ShipoutError> {
        let is_pdf = data.starts_with(b"PDF:") || data.starts_with(b"pdf:");
        if !is_pdf {
            return Ok(());
        }
        let (mode, start) = if data[4..].starts_with(b"direct:") {
            (crate::nodes::LiteralMode::DirectAlways, 4 + 7)
        } else if data[4..].starts_with(b"page:") {
            (crate::nodes::LiteralMode::DirectPage, 4 + 5)
        } else {
            (crate::nodes::LiteralMode::SetOrigin, 4)
        };
        content
            .literal(&data[start..], mode, cursor.h, cursor.v)
            .map_err(|_| ShipoutError::DimensionOverflow { at })
    }

    /// `<Update the values of max_h and max_v; but if the page is too large,
    /// goto done>` (`pdftex.web:15058-15078`), shared verbatim by pages and
    /// forms.  `\voffset`/`\hoffset` are the live source globals for both.
    fn box_is_huge(&self, box_node: &BoxNode) -> bool {
        let v_offset = self.eqtb.dimen_par(V_OFFSET_CODE) as i64;
        let h_offset = self.eqtb.dimen_par(H_OFFSET_CODE) as i64;
        box_node.height as i64 > MAX_DIMEN as i64
            || box_node.depth as i64 > MAX_DIMEN as i64
            || box_node.height as i64 + box_node.depth as i64 + v_offset > MAX_DIMEN as i64
            || box_node.width as i64 + h_offset > MAX_DIMEN as i64
    }

    /// The shared source diagnostic for a rejected huge box.  The caller owns
    /// the common postlude/flush order: pages close `]`, forms do not.
    fn report_huge_box(&mut self, root: NodeId, tracing: i32) {
        self.print_err("Huge page cannot be shipped out");
        self.help(&[
            "The page just created is more than 18 feet tall or",
            "more than 18 feet wide, so I suspect something went wrong.",
        ]);
        self.error();
        if tracing <= 0 {
            self.begin_diagnostic();
            self.print_nl("The following box has been deleted:");
            self.show_box(root);
            self.end_diagnostic(true);
        }
    }

    fn shipout_postlude(&mut self, tracing: i32) {
        if tracing <= 0 {
            self.print_char(b']' as i32);
        }
        self.dead_cycles = 0;
        self.host.flush_term();
    }

    /// `check_pdfversion`/`ensure_pdf_open`/`fix_pdfoutput`
    /// (`pdftex.web:15463-15535`, `19050-19065`).  This is reached by the
    /// first `\immediate\pdfobj` as well as by the first shipout: both start
    /// the PDF file and freeze version/output/draft, but only a shipout fixes
    /// the page-level decimal/magnification/compression settings.
    pub(crate) fn start_pdf_output(&mut self) -> Result<(), ShipoutError> {
        // Also refresh after output has opened: fixed object-compression
        // eligibility does not freeze the live stream-compression parameter.
        self.state
            .pdf_objects
            .set_stream_compress_level(self.eqtb.int_par(PDF_COMPRESS_LEVEL_CODE));
        if self.pdf_doc.is_some() {
            return self.validate_fixed_pdf_config();
        }
        if self.eqtb.int_par(PDF_OUTPUT_CODE) <= 0 {
            return Err(ShipoutError::PdfOutputDisabled);
        }
        let image_config = self
            .pdf_image_config
            .unwrap_or_else(|| self.freeze_image_config());
        let mut major = image_config.major;
        if major < 1 {
            self.print_err("pdfTeX error (invalid pdfmajorversion)");
            self.print_ln();
            self.help(&[
                "The pdfmajorversion must be 1 or greater.",
                "I changed this to 1.",
            ]);
            self.int_error(major);
            self.assign_int_par(PDF_MAJOR_VERSION_CODE, 1, true);
            major = 1;
        }
        let mut minor = image_config.minor;
        if !(0..=9).contains(&minor) {
            self.print_err("pdfTeX error (invalid pdfminorversion)");
            self.print_ln();
            self.help(&[
                "The pdfminorversion must be between 0 and 9.",
                "I changed this to 4.",
            ]);
            self.int_error(minor);
            self.assign_int_par(PDF_MINOR_VERSION_CODE, 4, true);
            minor = 4;
        }
        // `<Set fix_int...>`/object-stream gate (`pdftex.web:15489-15500`).
        // The value is clamped (not an error), and a positive level with a
        // fixed version below 1.5 is disabled with the source warning.
        let mut objcompress_level = self.eqtb.int_par(PDF_OBJCOMPRESSLEVEL_CODE).clamp(0, 3);
        if !((major > 1) || minor >= 5) && objcompress_level > 0 {
            self.pdf_warning_web(
                "Object streams",
                b"\\pdfobjcompresslevel > 0 requires PDF-1.5 or greater. Object streams disabled now.",
                true,
                true,
            );
            objcompress_level = 0;
        }
        // A positive `\pdfdraftmode` forces both compression levels to zero in
        // `fix_pdf_draftmode`; draft output itself remains a later layer.
        if self.eqtb.int_par(PDF_DRAFTMODE_CODE) != 0 {
            return Err(ShipoutError::UnsupportedConfig(
                "\\pdfdraftmode (draft output is later)",
            ));
        }
        let compress_level = self.eqtb.int_par(PDF_COMPRESS_LEVEL_CODE);
        if !(0..=9).contains(&compress_level) {
            return Err(ShipoutError::UnsupportedConfig(
                "\\pdfcompresslevel outside 0..9",
            ));
        }
        let digits = self.eqtb.int_par(PDF_DECIMAL_DIGITS_CODE).clamp(0, 4) as u32;
        let output_name = if self.job_name.is_empty() {
            "texput.pdf".to_string()
        } else {
            format!("{}.pdf", self.job_name)
        };
        self.pdf_doc = Some(PdfDocument::new(
            output_name,
            PdfConfig {
                output_mode: self.eqtb.int_par(PDF_OUTPUT_CODE),
                decimal_digits: digits,
                compress_level,
                objcompress_level,
                major_version: major,
                minor_version: minor,
                mag: 1000,
            },
        ));
        self.state
            .pdf_objects
            .configure_object_streams(objcompress_level, compress_level);
        Ok(())
    }

    fn init_pdf_document(&mut self) -> Result<(), ShipoutError> {
        self.start_pdf_output()?;
        if !self
            .pdf_doc
            .as_ref()
            .expect("started above")
            .page_settings_frozen()
        {
            let digits = self.eqtb.int_par(PDF_DECIMAL_DIGITS_CODE).clamp(0, 4) as u32;
            let compress_level = self.eqtb.int_par(PDF_COMPRESS_LEVEL_CODE);
            let mag = self.prepare_shipout_mag();
            let pk_res = crate::pdf::pk::effective_pk_resolution(
                self.eqtb.int_par(PDF_PK_RESOLUTION_CODE),
            );
            self.pdf_doc
                .as_mut()
                .expect("started above")
                .freeze_page_settings(digits, compress_level, mag, pk_res);
        }
        Ok(())
    }

    fn validate_fixed_pdf_config(&self) -> Result<(), ShipoutError> {
        let fixed = self.pdf_doc.as_ref().expect("initialized").config();
        if self.eqtb.int_par(PDF_OUTPUT_CODE) != fixed.output_mode {
            return Err(ShipoutError::Setup(
                "\\pdfoutput can only be changed before anything is written to the output",
            ));
        }
        if self.eqtb.int_par(PDF_DRAFTMODE_CODE) != 0 {
            return Err(ShipoutError::Setup(
                "\\pdfdraftmode can only be changed before anything is written to the output",
            ));
        }
        if self.eqtb.int_par(PDF_MAJOR_VERSION_CODE) != fixed.major_version
            || self.eqtb.int_par(PDF_MINOR_VERSION_CODE) != fixed.minor_version
        {
            return Err(ShipoutError::Setup(
                "PDF version cannot be changed after data is written to the PDF file",
            ));
        }
        Ok(())
    }

    /// `prepare_mag` at shipout (`tex.web:6132`): freeze one ratio per job.
    fn prepare_shipout_mag(&mut self) -> i32 {
        let mag = self.eqtb.int_par(MAG_CODE);
        if self.mag_set > 0 && mag != self.mag_set {
            self.print_err("Incompatible magnification (");
            self.print_int(mag);
            self.print_str(");");
            self.print_nl(" the previous value will be retained");
            self.help(&[
                "I can handle only one magnification ratio per job. So I've",
                "reverted to the magnification you used earlier on this run.",
            ]);
            let mag_set = self.mag_set;
            self.int_error(mag_set);
            self.assign_int_par(MAG_CODE, mag_set, true);
        }
        let mag = self.eqtb.int_par(MAG_CODE);
        if !(1..=32768).contains(&mag) {
            self.print_err("Illegal magnification has been changed to 1000");
            self.help(&["The magnification ratio must be between 1 and 32768."]);
            self.int_error(mag);
            self.assign_int_par(MAG_CODE, 1000, true);
        }
        let mag = self.eqtb.int_par(MAG_CODE);
        self.mag_set = mag;
        mag
    }

    /// `Calculate page dimensions and margins` (`pdftex.web:19213-19221`).
    fn page_dimensions(&self, box_node: &BoxNode) -> Result<(i32, i32, i32, i32), ShipoutError> {
        let h_origin = self.eqtb.dimen_par(PDF_H_ORIGIN_CODE) as i64;
        let v_origin = self.eqtb.dimen_par(PDF_V_ORIGIN_CODE) as i64;
        let h_offset = self.eqtb.dimen_par(H_OFFSET_CODE) as i64;
        let v_offset = self.eqtb.dimen_par(V_OFFSET_CODE) as i64;
        let cur_h_offset = h_origin + h_offset;
        let cur_v_offset = v_origin + v_offset;
        let given_width = self.eqtb.dimen_par(PDF_PAGE_WIDTH_CODE) as i64;
        let given_height = self.eqtb.dimen_par(PDF_PAGE_HEIGHT_CODE) as i64;
        let width = if given_width != 0 {
            given_width
        } else {
            box_node.width as i64 + 2 * cur_h_offset
        };
        let height = if given_height != 0 {
            given_height
        } else {
            box_node.height as i64 + box_node.depth as i64 + 2 * cur_v_offset
        };
        Ok((
            i32::try_from(width).map_err(|_| ShipoutError::InvalidPageBox)?,
            i32::try_from(height).map_err(|_| ShipoutError::InvalidPageBox)?,
            i32::try_from(cur_h_offset).map_err(|_| ShipoutError::InvalidPageBox)?,
            i32::try_from(cur_v_offset).map_err(|_| ShipoutError::InvalidPageBox)?,
        ))
    }

    fn hlist_out(
        &mut self,
        this_box_id: NodeId,
        this_box: &BoxNode,
        content: &mut ContentBuilder,
        cursor: &mut Cursor,
        resources: &mut PdfResources,
        level: i32,
    ) -> Result<(), ShipoutError> {
        let pushed_shared = this_box
            .list
            .is_some_and(|head| self.nodes.is_shared_head(head));
        if pushed_shared {
            self.pdf_marks.shared_box_path.push(this_box_id);
        }
        let result = self.hlist_out_inner(this_box, content, cursor, resources, level);
        if pushed_shared {
            self.pdf_marks.shared_box_path.pop();
        }
        result
    }

    fn hlist_out_inner(
        &mut self,
        this_box: &BoxNode,
        content: &mut ContentBuilder,
        cursor: &mut Cursor,
        resources: &mut PdfResources,
        level: i32,
    ) -> Result<(), ShipoutError> {
        let base_line = cursor.v;
        let left_edge = cursor.h;
        let level = level + 1;
        // `<Create link annotations for the current hbox if needed>`
        // (`pdftex.web:18790`): a still-open running link gets one annotation
        // segment for every hbox at its start nesting level.
        if !self.pdf_marks.link_stack.is_empty() {
            self.append_running_links(level, this_box, left_edge, base_line, content.page_height())?;
        }
        let g_order = this_box.glue_order;
        let g_sign = this_box.glue_sign;
        let glue_set = this_box.glue_set;
        let mut cur_glue = 0.0f64;
        let mut cur_g = 0i32;
        let mut p = this_box.list;
        while let Some(id) = p {
            match self.nodes.get(id) {
                None => {
                    return Err(ShipoutError::UnsupportedNode {
                        node: "dangling node",
                        at: id,
                    });
                }
                Some(&Node::Char { font, character }) => {
                    let width =
                        self.vf_output_char(font, character, content, cursor, resources, 0, id)?;
                    cursor.h += width as i64;
                }
                Some(&Node::Ligature {
                    font, character, ..
                }) => {
                    // Paint the ligature's own character; `list` is only the
                    // diagnostic component text and is never traversed.
                    let width =
                        self.vf_output_char(font, character, content, cursor, resources, 0, id)?;
                    cursor.h += width as i64;
                }
                Some(Node::HList(child)) => {
                    if child.list.is_none() {
                        cursor.h += child.width as i64;
                    } else {
                        let child = child.clone();
                        cursor.v = base_line + child.shift as i64;
                        let edge = cursor.h + child.width as i64;
                        self.hlist_out(id, &child, content, cursor, resources, level)?;
                        cursor.h = edge;
                        cursor.v = base_line;
                    }
                }
                Some(Node::VList(child)) => {
                    if child.list.is_none() {
                        cursor.h += child.width as i64;
                    } else {
                        let child = child.clone();
                        cursor.v = base_line + child.shift as i64;
                        let edge = cursor.h + child.width as i64;
                        self.vlist_out(id, &child, content, cursor, resources, level)?;
                        cursor.h = edge;
                        cursor.v = base_line;
                    }
                }
                Some(&Node::Rule {
                    width,
                    height,
                    depth,
                }) => {
                    let mut rule_ht = height as i64;
                    let mut rule_dp = depth as i64;
                    let rule_wd = width as i64;
                    if height == NULL_FLAG {
                        rule_ht = this_box.height as i64;
                    }
                    if depth == NULL_FLAG {
                        rule_dp = this_box.depth as i64;
                    }
                    let thickness = rule_ht + rule_dp;
                    if thickness > 0 && rule_wd > 0 {
                        cursor.v = base_line + rule_dp;
                        content
                            .set_rule(cursor.h, cursor.v, rule_wd, thickness)
                            .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                        cursor.v = base_line;
                    }
                    cursor.h += rule_wd;
                }
                Some(&Node::Glue {
                    spec,
                    subtype,
                    leader,
                }) => {
                    let rule_wd =
                        effective_glue(&spec, g_sign, g_order, glue_set, &mut cur_glue, &mut cur_g);
                    match leader {
                        Some(leader_id) => self.hlist_leader(
                            id, subtype, leader_id, rule_wd, this_box, content, cursor, base_line,
                            left_edge, resources, level,
                        )?,
                        None => cursor.h += rule_wd,
                    }
                }
                Some(&Node::Kern { width, .. }) => {
                    cursor.h += width as i64;
                }
                Some(&Node::MarginKern { width, .. }) => {
                    // pdftex.web:14712: margin kernels advance `cur_h` and
                    // paint no character.
                    cursor.h += width as i64;
                }
                Some(&Node::Math { subtype, width }) => {
                    if subtype > 1 {
                        return Err(ShipoutError::UnsupportedNode {
                            node: "LR math direction",
                            at: id,
                        });
                    }
                    cursor.h += width as i64;
                }
                Some(&Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXform {
                    object,
                    width,
                    height: _,
                    depth: _,
                }))) => {
                    // `<Output a Form node in a hlist>` (`pdftex.web:37151`):
                    // paint at the baseline, then advance by the node's width.
                    self.out_form(id, object, content, cursor, resources)?;
                    cursor.h += width as i64;
                    cursor.v = base_line;
                }
                Some(&Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXimage {
                    object,
                    width,
                    height: _,
                    depth,
                }))) => {
                    // `<Output a Image node in a hlist>` (`pdftex.web:37137`):
                    // `cur_v := base_line + pdf_depth`, paint, advance width.
                    let save_v = cursor.v;
                    cursor.v = base_line + depth as i64;
                    self.out_image(id, object, content, cursor, resources)?;
                    cursor.h += width as i64;
                    cursor.v = save_v;
                }
                Some(Node::Whatsit(w)) => {
                    let w = w.clone();
                    self.out_whatsit(
                        id,
                        w,
                        content,
                        cursor,
                        resources,
                        level,
                        this_box,
                        MarkAnchor {
                            left_edge,
                            y: base_line,
                        },
                    )?;
                }
                Some(
                    Node::Ins { .. }
                    | Node::Mark { .. }
                    | Node::Adjust(_)
                    | Node::Disc { .. }
                    | Node::Penalty { .. },
                ) => {}
                Some(
                    Node::Unset(_)
                    | Node::Noad(_)
                    | Node::Style { .. }
                    | Node::Choice { .. }
                    | Node::Span { .. },
                ) => {
                    return Err(ShipoutError::UnsupportedNode {
                        node: node_name(&self.nodes, id),
                        at: id,
                    });
                }
            }
            p = self.nodes.link(id);
        }
        cursor.v = base_line;
        Ok(())
    }

    fn vlist_out(
        &mut self,
        this_box_id: NodeId,
        this_box: &BoxNode,
        content: &mut ContentBuilder,
        cursor: &mut Cursor,
        resources: &mut PdfResources,
        level: i32,
    ) -> Result<(), ShipoutError> {
        let pushed_shared = this_box
            .list
            .is_some_and(|head| self.nodes.is_shared_head(head));
        if pushed_shared {
            self.pdf_marks.shared_box_path.push(this_box_id);
        }
        let result = self.vlist_out_inner(this_box, content, cursor, resources, level);
        if pushed_shared {
            self.pdf_marks.shared_box_path.pop();
        }
        result
    }

    fn vlist_out_inner(
        &mut self,
        this_box: &BoxNode,
        content: &mut ContentBuilder,
        cursor: &mut Cursor,
        resources: &mut PdfResources,
        level: i32,
    ) -> Result<(), ShipoutError> {
        let left_edge = cursor.h;
        let level = level + 1;
        cursor.v -= this_box.height as i64;
        let top_edge = cursor.v;
        let g_order = this_box.glue_order;
        let g_sign = this_box.glue_sign;
        let glue_set = this_box.glue_set;
        let mut cur_glue = 0.0f64;
        let mut cur_g = 0i32;
        let mut p = this_box.list;
        while let Some(id) = p {
            match self.nodes.get(id) {
                None => {
                    return Err(ShipoutError::UnsupportedNode {
                        node: "dangling node",
                        at: id,
                    });
                }
                Some(Node::Char { .. }) => {
                    return Err(ShipoutError::UnsupportedNode {
                        node: "character in vertical list",
                        at: id,
                    });
                }
                Some(Node::Ligature { .. }) => {
                    return Err(ShipoutError::UnsupportedNode {
                        node: "ligature in vertical list",
                        at: id,
                    });
                }
                Some(Node::HList(child)) => {
                    if child.list.is_none() {
                        cursor.v += child.height as i64 + child.depth as i64;
                    } else {
                        let child = child.clone();
                        cursor.v += child.height as i64;
                        let save_v = cursor.v;
                        cursor.h = left_edge + child.shift as i64;
                        self.hlist_out(id, &child, content, cursor, resources, level)?;
                        cursor.v = save_v + child.depth as i64;
                        cursor.h = left_edge;
                    }
                }
                Some(Node::VList(child)) => {
                    if child.list.is_none() {
                        cursor.v += child.height as i64 + child.depth as i64;
                    } else {
                        let child = child.clone();
                        cursor.v += child.height as i64;
                        let save_v = cursor.v;
                        cursor.h = left_edge + child.shift as i64;
                        self.vlist_out(id, &child, content, cursor, resources, level)?;
                        cursor.v = save_v + child.depth as i64;
                        cursor.h = left_edge;
                    }
                }
                Some(&Node::Rule {
                    width,
                    height,
                    depth,
                }) => {
                    let rule_wd = if width == NULL_FLAG {
                        this_box.width as i64
                    } else {
                        width as i64
                    };
                    let thickness = height as i64 + depth as i64;
                    cursor.v += thickness;
                    if thickness > 0 && rule_wd > 0 {
                        content
                            .set_rule(cursor.h, cursor.v, rule_wd, thickness)
                            .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                        cursor.h = left_edge;
                    }
                }
                Some(&Node::Glue {
                    spec,
                    subtype,
                    leader,
                }) => {
                    let rule_ht =
                        effective_glue(&spec, g_sign, g_order, glue_set, &mut cur_glue, &mut cur_g);
                    match leader {
                        Some(leader_id) => self.vlist_leader(
                            id, subtype, leader_id, rule_ht, this_box, content, cursor, left_edge,
                            top_edge, resources, level,
                        )?,
                        None => cursor.v += rule_ht,
                    }
                }
                Some(&Node::Kern { width, .. }) => {
                    cursor.v += width as i64;
                }
                Some(Node::Math { .. }) => {
                    return Err(ShipoutError::UnsupportedNode {
                        node: "math in vertical list",
                        at: id,
                    });
                }
                Some(&Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXform {
                    object,
                    width: _,
                    height,
                    depth,
                }))) => {
                    // `<Output a Form node in a vlist>` (`pdftex.web:37049`):
                    // advance by the node height, paint, then leave depth.
                    cursor.v += height as i64;
                    let save_v = cursor.v;
                    cursor.h = left_edge;
                    self.out_form(id, object, content, cursor, resources)?;
                    cursor.v = save_v + depth as i64;
                    cursor.h = left_edge;
                }
                Some(&Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXimage {
                    object,
                    width: _,
                    height,
                    depth,
                }))) => {
                    // `<Output a Image node in a vlist>` (`pdftex.web:37076`):
                    // advance by height+depth, paint from the new baseline.
                    cursor.v += height as i64 + depth as i64;
                    let save_v = cursor.v;
                    cursor.h = left_edge;
                    self.out_image(id, object, content, cursor, resources)?;
                    cursor.v = save_v;
                    cursor.h = left_edge;
                }
                Some(Node::Whatsit(w)) => {
                    let w = w.clone();
                    self.out_whatsit(
                        id,
                        w,
                        content,
                        cursor,
                        resources,
                        level,
                        this_box,
                        MarkAnchor {
                            left_edge,
                            y: top_edge + this_box.height as i64,
                        },
                    )?;
                }
                Some(
                    Node::Ins { .. }
                    | Node::Mark { .. }
                    | Node::Adjust(_)
                    | Node::Disc { .. }
                    | Node::MarginKern { .. }
                    | Node::Penalty { .. },
                ) => {}
                Some(
                    Node::Unset(_)
                    | Node::Noad(_)
                    | Node::Style { .. }
                    | Node::Choice { .. }
                    | Node::Span { .. },
                ) => {
                    return Err(ShipoutError::UnsupportedNode {
                        node: node_name(&self.nodes, id),
                        at: id,
                    });
                }
            }
            p = self.nodes.link(id);
        }
        cursor.h = left_edge;
        Ok(())
    }

    /// `pdftex.web:18855-18896`, `@<(\pdfTeX) Output leaders in an hlist>`.
    /// `rule_wd` is the adjusted glue width.  The stored leader node is only
    /// read; every replica re-enters the ordinary recursive output routine
    /// from the saved parent coordinates.
    #[allow(clippy::too_many_arguments)]
    fn hlist_leader(
        &mut self,
        at: NodeId,
        subtype: u8,
        leader_id: NodeId,
        rule_wd: i64,
        this_box: &BoxNode,
        content: &mut ContentBuilder,
        cursor: &mut Cursor,
        base_line: i64,
        left_edge: i64,
        resources: &mut PdfResources,
        level: i32,
    ) -> Result<(), ShipoutError> {
        let leader = self
            .nodes
            .get(leader_id)
            .cloned()
            .ok_or(ShipoutError::UnsupportedNode {
                node: "missing leader box",
                at: leader_id,
            })?;
        match leader {
            Node::Rule {
                width: _,
                height,
                depth,
            } => {
                let mut rule_ht = height as i64;
                let mut rule_dp = depth as i64;
                if height == NULL_FLAG {
                    rule_ht = this_box.height as i64;
                }
                if depth == NULL_FLAG {
                    rule_dp = this_box.depth as i64;
                }
                let thickness = rule_ht + rule_dp;
                if thickness > 0 && rule_wd > 0 {
                    cursor.v = base_line + rule_dp;
                    content
                        .set_rule(cursor.h, cursor.v, rule_wd, thickness)
                        .map_err(|_| ShipoutError::DimensionOverflow { at })?;
                    cursor.v = base_line;
                }
                cursor.h += rule_wd;
            }
            Node::HList(box_node) | Node::VList(box_node) => {
                let is_vlist = matches!(self.nodes.get(leader_id), Some(Node::VList(_)));
                let leader_wd = box_node.width as i64;
                if leader_wd > 0 && rule_wd > 0 {
                    let rule_wd = rule_wd + 10; // floating-point rounding slop
                    let edge = cursor.h + rule_wd;
                    let mut lx = 0i64;
                    if subtype == A_LEADERS {
                        let save_h = cursor.h;
                        cursor.h = left_edge + leader_wd * ((cursor.h - left_edge) / leader_wd);
                        if cursor.h < save_h {
                            cursor.h += leader_wd;
                        }
                    } else {
                        let lq = rule_wd / leader_wd;
                        let lr = rule_wd % leader_wd;
                        if subtype == C_LEADERS {
                            cursor.h += lr / 2;
                        } else {
                            lx = lr / (lq + 1);
                            cursor.h += (lr - (lq - 1) * lx) / 2;
                        }
                    }
                    while cursor.h + leader_wd <= edge {
                        let save_h = cursor.h;
                        cursor.v = base_line + box_node.shift as i64;
                        let outer = self.doing_leaders;
                        self.doing_leaders = true;
                        let result = if is_vlist {
                            self.vlist_out(leader_id, &box_node, content, cursor, resources, level)
                        } else {
                            self.hlist_out(leader_id, &box_node, content, cursor, resources, level)
                        };
                        self.doing_leaders = outer;
                        result?;
                        cursor.v = base_line;
                        cursor.h = save_h + leader_wd + lx;
                    }
                    cursor.h = edge - 10;
                } else {
                    cursor.h += rule_wd;
                }
            }
            _ => {
                return Err(ShipoutError::UnsupportedNode {
                    node: node_name(&self.nodes, leader_id),
                    at: leader_id,
                });
            }
        }
        Ok(())
    }

    /// `pdftex.web:18995-19044`, `@<(\pdfTeX) Output leaders in a vlist>`.
    #[allow(clippy::too_many_arguments)]
    fn vlist_leader(
        &mut self,
        at: NodeId,
        subtype: u8,
        leader_id: NodeId,
        rule_ht: i64,
        this_box: &BoxNode,
        content: &mut ContentBuilder,
        cursor: &mut Cursor,
        left_edge: i64,
        top_edge: i64,
        resources: &mut PdfResources,
        level: i32,
    ) -> Result<(), ShipoutError> {
        let leader = self
            .nodes
            .get(leader_id)
            .cloned()
            .ok_or(ShipoutError::UnsupportedNode {
                node: "missing leader box",
                at: leader_id,
            })?;
        match leader {
            Node::Rule {
                width,
                height: _,
                depth: _,
            } => {
                // `pdftex.web:19016-19022`: a rule leader in a vlist sets
                // `rule_wd` from the rule but `rule_dp:=0`, so `fin_rule`
                // paints one rule whose thickness is the adjusted glue
                // height; the stored height/depth are not used.
                let rule_wd = if width == NULL_FLAG {
                    this_box.width as i64
                } else {
                    width as i64
                };
                let thickness = rule_ht;
                cursor.v += thickness;
                if thickness > 0 && rule_wd > 0 {
                    content
                        .set_rule(cursor.h, cursor.v, rule_wd, thickness)
                        .map_err(|_| ShipoutError::DimensionOverflow { at })?;
                    cursor.h = left_edge;
                }
            }
            Node::HList(box_node) | Node::VList(box_node) => {
                let is_vlist = matches!(self.nodes.get(leader_id), Some(Node::VList(_)));
                let leader_ht = box_node.height as i64 + box_node.depth as i64;
                if leader_ht > 0 && rule_ht > 0 {
                    let rule_ht = rule_ht + 10; // floating-point rounding slop
                    let edge = cursor.v + rule_ht;
                    let mut lx = 0i64;
                    if subtype == A_LEADERS {
                        let save_v = cursor.v;
                        cursor.v = top_edge + leader_ht * ((cursor.v - top_edge) / leader_ht);
                        if cursor.v < save_v {
                            cursor.v += leader_ht;
                        }
                    } else {
                        let lq = rule_ht / leader_ht;
                        let lr = rule_ht % leader_ht;
                        if subtype == C_LEADERS {
                            cursor.v += lr / 2;
                        } else {
                            lx = lr / (lq + 1);
                            cursor.v += (lr - (lq - 1) * lx) / 2;
                        }
                    }
                    while cursor.v + leader_ht <= edge {
                        let save_v = cursor.v;
                        cursor.h = left_edge + box_node.shift as i64;
                        cursor.v = save_v + box_node.height as i64;
                        let outer = self.doing_leaders;
                        self.doing_leaders = true;
                        let result = if is_vlist {
                            self.vlist_out(leader_id, &box_node, content, cursor, resources, level)
                        } else {
                            self.hlist_out(leader_id, &box_node, content, cursor, resources, level)
                        };
                        self.doing_leaders = outer;
                        result?;
                        cursor.h = left_edge;
                        cursor.v = save_v + leader_ht + lx;
                    }
                    cursor.v = edge - 10;
                } else {
                    cursor.v += rule_ht;
                }
            }
            _ => {
                return Err(ShipoutError::UnsupportedNode {
                    node: node_name(&self.nodes, leader_id),
                    at: leader_id,
                });
            }
        }
        Ok(())
    }

    /// `\immediate\pdfxform ...` (`pdftex.web:36222-36226`): start the PDF
    /// output if necessary, freeze first-shipout output settings (`digits`,
    /// `\mag`, `\pdfpkresolution`) without freezing page compression, then run
    /// the form shipout immediately.  Form output does not increment
    /// `total_pages` and prints no page label.
    pub(crate) fn write_form_object_immediate(&mut self, id: i32) -> Result<(), ShipoutError> {
        self.start_pdf_output()?;
        let digits = self.eqtb.int_par(PDF_DECIMAL_DIGITS_CODE).clamp(0, 4) as u32;
        let mag = self.prepare_shipout_mag();
        let pk_res = crate::pdf::pk::effective_pk_resolution(
            self.eqtb.int_par(PDF_PK_RESOLUTION_CODE),
        );
        self.pdf_doc
            .as_mut()
            .expect("started above")
            .freeze_output_settings(digits, mag, pk_res);
        // A huge form has already printed its recoverable source diagnostic;
        // `\immediate` continues with the rest of the input.
        self.write_form_object(PdfObjId(id as u32)).map(|_| ())
    }

    /// `<Write out pending forms>` (`pdftex.web:19524-19548`).  Form objects
    /// are written at most once per run; a repeated reference only appends
    /// the number to the resource list.
    fn write_pending_forms(&mut self, ids: &[PdfObjId]) -> Result<(), ShipoutError> {
        for id in ids {
            // A huge form is a recoverable rejection.  Its queued reference is
            // not retried: the form slot/counter remains, the definition and
            // owned box are gone, and the surrounding page/form still ships.
            let _ = self.write_form_object(*id)?;
        }
        Ok(())
    }

    /// Output one Form XObject.  The source recurses through nested forms and
    /// has no explicit depth guard; legal input is a DAG because
    /// `\pdfrefxform` can only reference an already-defined form.  An active
    /// set turns a corrupted/cyclic internal graph into a typed fatal PDF
    /// error instead of unbounded recursion.
    fn write_form_object(&mut self, id: PdfObjId) -> Result<FormWriteOutcome, ShipoutError> {
        if self.state.pdf_objects.form_is_written(id) {
            return Ok(FormWriteOutcome::Written);
        }
        // A queued reference can still name a form rejected earlier in this
        // job.  The source would re-enter its freed box; this port keeps the
        // bounded typed state and skips it so later pages survive.
        if self.state.pdf_objects.form_is_rejected(id) {
            return Ok(FormWriteOutcome::Rejected {
                reason: RejectReason::HugePage,
            });
        }
        if self.pdf_form_active.contains(&id) {
            return Err(ShipoutError::PdfError {
                primitive: "ext1",
                message: "form XObject cycle detected",
            });
        }
        let def = self
            .state
            .pdf_objects
            .form_def(id.0 as i32)
            .cloned()
            .ok_or(ShipoutError::PdfError {
                primitive: "ext1",
                message: "cannot find referenced object",
            })?;
        self.pdf_form_active.push(id);
        let result = self.write_form_contents(id, &def);
        self.pdf_form_active.pop();
        result
    }

    fn write_form_contents(
        &mut self,
        id: PdfObjId,
        def: &crate::pdf::object::FormDef,
    ) -> Result<FormWriteOutcome, ShipoutError> {
        let (root, is_vlist) = match self.nodes.get(def.box_node).cloned() {
            Some(Node::VList(box_node)) => (box_node, true),
            Some(Node::HList(box_node)) => (box_node, false),
            _ => {
                return Err(ShipoutError::PdfError {
                    primitive: "ext1",
                    message: "cannot find referenced object",
                });
            }
        };
        let tracing = self.eqtb.int_par(TRACING_OUTPUT_CODE);
        if tracing > 0 {
            self.print_nl("");
            self.print_ln();
            self.print_str("Completed box being shipped out");
            self.begin_diagnostic();
            self.show_box(def.box_node);
            self.end_diagnostic(true);
        }

        // The source runs the same huge-box test before `<Initialize variables
        // as pdf_ship_out begins>`, i.e. before `pdf_last_resources` or any
        // dictionary/stream/traversal/deferred I/O.  The form object remains
        // allocated with its source counter and becomes a free xref entry.
        if self.box_is_huge(&root) {
            self.report_huge_box(def.box_node, tracing);
            self.dead_cycles = 0;
            self.host.flush_term();
            let accepted = self.state.pdf_objects.reject_form(id);
            debug_assert!(accepted, "rejected form definition disappeared");
            self.nodes.flush_node_list(Some(def.box_node));
            return Ok(FormWriteOutcome::Rejected {
                reason: RejectReason::HugePage,
            });
        }

        // Source order: `pdf_last_resources := pdf_new_objnum` first, then
        // the form dictionary/stream and traversal.
        let resources_object = self.state.pdf_objects.reserve(PdfObjectKind::Other);
        // `<Write out Form stream header>` starts the form stream before
        // traversal; record that output point while keeping the bytes for the
        // source write point below.
        self.state.pdf_objects.begin_object(id, 0);
        let config = *self.pdf_doc.as_ref().expect("started").config();
        let digits = config.decimal_digits;
        let attr = def
            .attr
            .as_ref()
            .map(|tokens| self.tokens_to_string(tokens));
        // `pdf_begin_stream` reads the live compression level before
        // traversal; a later change does not retrofit this form stream.
        let compress_level = self.eqtb.int_par(PDF_COMPRESS_LEVEL_CODE);
        let form_height = def.height as i64 + def.depth as i64;
        let form_height = i32::try_from(form_height)
            .map_err(|_| ShipoutError::DimensionOverflow { at: def.box_node })?;
        let saved_pending = std::mem::replace(&mut self.pdf_pending_objects, Vec::new());
        let outcome: Result<(Vec<u8>, PdfResources), ShipoutError> = (|| {
            self.pdf_shipping_page = false;
            // `<Initialize variables as pdf_ship_out begins>` resets the
            // page group for forms too; a form's own dictionary does not carry
            // /Group but the PNG write path still uses the runtime value.
            self.pdf_page_group_val = None;
            self.pdf_graphics.begin_form(form_height);
            self.pdf_color.begin_shipout(false);
            let mut builder = ContentBuilder::new_with_text_page_height(
                digits,
                form_height,
                self.pdf_cur_page_height,
            );
            let mut cursor = Cursor {
                h: 0,
                v: def.height as i64,
            };
            let mut resources = PdfResources::default();
            if is_vlist {
                self.vlist_out(def.box_node, &root, &mut builder, &mut cursor, &mut resources, -1)?;
            } else {
                self.hlist_out(def.box_node, &root, &mut builder, &mut cursor, &mut resources, -1)?;
            }
            builder.end_text();
            self.pdf_graphics
                .end_form()
                .map_err(|count| ShipoutError::UnmatchedPdfSaves { count, form: true })?;
            let local_pending = std::mem::take(&mut self.pdf_pending_objects);
            self.write_pending_raw_objects(&local_pending)?;
            Ok((builder.into_bytes(), resources))
        })();
        let leftover_pending = std::mem::take(&mut self.pdf_pending_objects);
        let _ = leftover_pending;
        self.pdf_pending_objects = saved_pending;
        let (content, resources) = outcome?;

        // `<Write out pending images>` then `<Write out pending forms>`, as in
        // `<Write out resource lists>`; the parent resources dictionary is
        // rendered afterwards.
        let pending_images = resources.images.clone();
        self.write_pending_images(&pending_images)?;
        let nested = resources.xforms.clone();
        self.write_pending_forms(&nested)?;

        let raw_resources = def
            .resources
            .as_ref()
            .map(|tokens| self.tokens_to_string(tokens));
        let nested_refs: Vec<(i32, PdfObjId)> = nested
            .iter()
            .filter_map(|object| {
                self.state
                    .pdf_objects
                    .form_info(*object)
                    .map(|info| (info, *object))
            })
            .collect();
        let image_refs: Vec<(i32, PdfObjId)> = resources
            .images
            .iter()
            .filter_map(|object| {
                self.state
                    .pdf_objects
                    .ximage_info(*object)
                    .map(|info| (info, *object))
            })
            .collect();
        let image_procset = self.image_procset(&resources.images);
        let resources_body = Self::resource_dict_body(
            raw_resources.as_deref(),
            &resources.fonts,
            &nested_refs,
            &image_refs,
            image_procset,
        );
        self.state
            .pdf_objects
            .put_level(resources_object, resources_body, 1);

        let mut header = b"/Type /XObject\n/Subtype /Form\n".to_vec();
        if let Some(attr) = attr {
            // `pdf_print_toks_ln`: empty rendered tokens print nothing.
            if !attr.is_empty() {
                header.extend_from_slice(&attr);
                header.push(b'\n');
            }
        }
        header.extend_from_slice(b"/BBox [0 0 ");
        header.extend_from_slice(content::format_bp(def.width, digits).as_bytes());
        header.push(b' ');
        header.extend_from_slice(content::format_bp(form_height, digits).as_bytes());
        header.extend_from_slice(b"]\n/FormType 1\n/Matrix [1 0 0 1 0 0]\n");
        header.extend_from_slice(format!("/Resources {} 0 R\n", resources_object.0).as_bytes());
        let body = self.compressed_stream(content, header, compress_level)?;
        self.state.pdf_objects.put_standalone_body(id, body);
        self.dead_cycles = 0;
        Ok(FormWriteOutcome::Written)
    }

    fn resource_dict_body(
        raw: Option<&[u8]>,
        fonts: &[(u32, PdfObjId)],
        xforms: &[(i32, PdfObjId)],
        images: &[(i32, PdfObjId)],
        image_procset: u8,
    ) -> Vec<u8> {
        let mut resources = b"<<".to_vec();
        if let Some(raw) = raw {
            // `pdf_print_toks_ln` only prints when tokens_to_string is
            // non-empty; a present-but-empty list emits no line at all.
            if !raw.is_empty() {
                resources.push(b'\n');
                resources.extend_from_slice(raw);
            }
        }
        if !fonts.is_empty() {
            resources.extend_from_slice(b"\n/Font <<");
            for (resource, object) in fonts {
                resources.extend_from_slice(format!(" /F{resource} {} 0 R", object.0).as_bytes());
            }
            resources.extend_from_slice(b" >>");
        }
        if !xforms.is_empty() || !images.is_empty() {
            resources.extend_from_slice(b"\n/XObject <<");
            for (info, object) in xforms {
                resources.extend_from_slice(format!(" /Fm{info} {} 0 R", object.0).as_bytes());
            }
            for (info, object) in images {
                resources.extend_from_slice(format!(" /Im{info} {} 0 R", object.0).as_bytes());
            }
            resources.extend_from_slice(b" >>");
        }
        resources.extend_from_slice(b"\n/ProcSet [ /PDF");
        if !fonts.is_empty() {
            resources.extend_from_slice(b" /Text");
        }
        if image_procset & crate::pdf::image::IMAGE_COLOR_B != 0 {
            resources.extend_from_slice(b" /ImageB");
        }
        if image_procset & crate::pdf::image::IMAGE_COLOR_C != 0 {
            resources.extend_from_slice(b" /ImageC");
        }
        if image_procset & crate::pdf::image::IMAGE_COLOR_I != 0 {
            resources.extend_from_slice(b" /ImageI");
        }
        resources.extend_from_slice(b" ]\n>>");
        resources
    }

    /// `out_form` (`pdftex.web:36761-36775`): end text, emit one `q`/`cm`/`Do`
    /// pair, and record the XObject in the current resource list.  Coordinates
    /// are `pdf_x`/`pdf_y` relative to the live CTM origin, and the object's
    /// own depth is added to the downward cursor before conversion.
    #[allow(clippy::too_many_arguments)]
    fn out_form(
        &mut self,
        at: NodeId,
        object: PdfObjId,
        content: &mut ContentBuilder,
        cursor: &Cursor,
        resources: &mut PdfResources,
    ) -> Result<(), ShipoutError> {
        let info = self
            .state
            .pdf_objects
            .form_info(object)
            .ok_or(ShipoutError::PdfError {
                primitive: "ext1",
                message: "cannot find referenced object",
            })?;
        let def = self
            .state
            .pdf_objects
            .form_def(object.0 as i32)
            .cloned()
            .ok_or(ShipoutError::PdfError {
                primitive: "ext1",
                message: "cannot find referenced object",
            })?;
        content.end_text();
        content.push_str("q\n");
        resources.add_xform(object);
        let (origin_h, origin_v) = content.origin();
        let x = i32::try_from(cursor.h - origin_h as i64)
            .map_err(|_| ShipoutError::DimensionOverflow { at })?;
        let y = i32::try_from(origin_v as i64 - (cursor.v + def.depth as i64))
            .map_err(|_| ShipoutError::DimensionOverflow { at })?;
        content.push_str("1 0 0 1 ");
        content.print_bp(x);
        content.push_str(" ");
        content.print_bp(y);
        content.push_str(" cm\n/Fm");
        content.push_str(&info.to_string());
        content.push_str(" Do\nQ\n");
        Ok(())
    }

    /// `out_image` (`pdftex.web:36776-36839`): end text, register the image
    /// resource, paint one `q`/`cm`/`Do`/`Q` block, and record the page group
    /// for the Page dictionary.
    fn out_image(
        &mut self,
        at: NodeId,
        object: PdfObjId,
        content: &mut ContentBuilder,
        cursor: &Cursor,
        resources: &mut PdfResources,
    ) -> Result<(), ShipoutError> {
        let info = self
            .state
            .pdf_objects
            .ximage_info(object)
            .ok_or(ShipoutError::PdfError {
                primitive: "ext1",
                message: "cannot find referenced object",
            })?;
        let def = self
            .state
            .pdf_objects
            .ximage_def(object.0 as i32)
            .cloned()
            .ok_or(ShipoutError::PdfError {
                primitive: "ext1",
                message: "cannot find referenced object",
            })?;
        let entry =
            self.state
                .pdf_images
                .get(def.image)
                .cloned()
                .ok_or(ShipoutError::PdfError {
                    primitive: "ext1",
                    message: "cannot find referenced object",
                })?;
        content.end_text();
        content.push_str("q\n");
        resources.add_image(object);
        let is_pdf = entry.kind == crate::pdf::image::PdfImageKind::Pdf;
        if is_pdf && entry.group_ref != 0 && self.pdf_page_group_val.is_none() {
            if entry.group_ref < 0 {
                let group = self
                    .state
                    .pdf_objects
                    .reserve(crate::pdf::PdfObjectKind::Other);
                if let Some(entry) = self.state.pdf_images.get_mut(def.image) {
                    entry.group_ref = group.number() as i32;
                }
                self.pdf_page_group_val = Some(group);
            } else {
                self.pdf_page_group_val = Some(PdfObjId(entry.group_ref as u32));
            }
        } else if !is_pdf && entry.group_ref > 0 && self.pdf_page_group_val.is_none() {
            self.pdf_page_group_val = Some(PdfObjId(entry.group_ref as u32));
        }
        let (origin_h, origin_v) = content.origin();
        let mut x = i32::try_from(cursor.h - origin_h as i64)
            .map_err(|_| ShipoutError::DimensionOverflow { at })?;
        let mut y = i32::try_from(origin_v as i64 - cursor.v)
            .map_err(|_| ShipoutError::DimensionOverflow { at })?;
        let total_height = def
            .height
            .checked_add(def.depth)
            .ok_or(ShipoutError::DimensionOverflow { at })?;
        let (width, height, precision) = if is_pdf {
            // `out_image`: 90/270 use the swapped natural dimensions in the
            // denominators; PDF placement uses six decimal digits.
            let (img_w, img_h) = if entry.rotate == 90 || entry.rotate == 270 {
                (entry.height, entry.width)
            } else {
                (entry.width, entry.height)
            };
            if img_w <= 0 || img_h <= 0 {
                return Err(ShipoutError::PdfError {
                    primitive: "ext1",
                    message: "invalid image dimensions",
                });
            }
            x = x
                .checked_sub(crate::arith::ext_xn_over_d(def.width, entry.orig_x, img_w))
                .ok_or(ShipoutError::DimensionOverflow { at })?;
            y = y
                .checked_sub(crate::arith::ext_xn_over_d(
                    total_height,
                    entry.orig_y,
                    img_h,
                ))
                .ok_or(ShipoutError::DimensionOverflow { at })?;
            (
                crate::arith::ext_xn_over_d(def.width, 1_000_000, img_w),
                crate::arith::ext_xn_over_d(total_height, 1_000_000, img_h),
                6,
            )
        } else {
            (
                crate::arith::ext_xn_over_d(def.width, 1_000_000, content::ONE_HUNDRED_BP),
                crate::arith::ext_xn_over_d(total_height, 1_000_000, content::ONE_HUNDRED_BP),
                4,
            )
        };
        content.print_real(width, precision);
        content.push_str(" 0 0 ");
        content.print_real(height, precision);
        content.push_str(" ");
        content.print_bp(x);
        content.push_str(" ");
        content.print_bp(y);
        content.push_str(" cm\n/Im");
        content.push_str(&info.to_string());
        content.push_str(" Do\nQ\n");
        Ok(())
    }

    /// `<Write out pending images>` (`pdftex.web:19574-19582`).  The source
    /// writes each page/form-local image object once, then closes the runtime
    /// image handle (`delete_image`).
    fn write_pending_images(&mut self, ids: &[PdfObjId]) -> Result<(), ShipoutError> {
        for &id in ids {
            self.write_image_object(id)?;
        }
        Ok(())
    }

    fn write_image_object(&mut self, id: PdfObjId) -> Result<(), ShipoutError> {
        if self.state.pdf_objects.ximage_is_written(id) {
            return Ok(());
        }
        let def = self
            .state
            .pdf_objects
            .ximage_def(id.0 as i32)
            .cloned()
            .ok_or(ShipoutError::PdfError {
                primitive: "ext1",
                message: "cannot find referenced object",
            })?;
        let entry =
            self.state
                .pdf_images
                .get(def.image)
                .cloned()
                .ok_or(ShipoutError::PdfError {
                    primitive: "ext1",
                    message: "cannot find referenced object",
                })?;
        if entry.kind == crate::pdf::image::PdfImageKind::Pdf {
            return self.write_pdf_page_object(id, &def, &entry);
        }
        let bytes = if let Some(bytes) = self.state.pdf_image_data.remove(&def.image) {
            bytes
        } else {
            let file = self
                .host
                .find_file_bytes_io(&entry.name, pdflatex_rs_kpse::Format::Tex)
                .ok_or(ShipoutError::PdfError {
                    primitive: "image",
                    message: "cannot find image file",
                })?;
            self.host
                .read_file_io(&file.0, crate::session::ReadMode::Whole)
                .ok_or(ShipoutError::PdfError {
                    primitive: "image",
                    message: "cannot find image file",
                })?
        };
        let parsed = crate::pdf::image::parse_image(&bytes, Some(entry.kind)).map_err(|error| {
            ShipoutError::PdfError {
                primitive: "image",
                message: error.message(),
            }
        })?;
        let config = self
            .pdf_image_config
            .unwrap_or_else(|| self.freeze_image_config());
        let compress_level = self.eqtb.int_par(PDF_COMPRESS_LEVEL_CODE);
        let attr = def
            .attr
            .as_ref()
            .map(|tokens| self.tokens_to_string(tokens));
        self.print_str(" <");
        self.print_bytes(&entry.name);
        let mut extra_objects = Vec::new();
        let (body, needs_group) = match parsed.kind {
            crate::pdf::image::PdfImageKind::Jpeg => (
                ObjectBody::Ready(self.jpeg_body(&parsed, &entry, attr.as_deref(), &bytes)?),
                false,
            ),
            crate::pdf::image::PdfImageKind::Pdf => unreachable!("handled above"),
            crate::pdf::image::PdfImageKind::Png => {
                let png = parsed
                    .png
                    .as_ref()
                    .expect("PNG parser always returns PngInfo");
                let options = crate::pdf::image::PngOptions {
                    major: config.major,
                    minor: config.minor,
                    // write_png forces hicolor off below PDF 1.5.
                    hicolor: config.hicolor && !(config.major == 1 && config.minor < 5),
                    apply_gamma: config.apply_gamma,
                };
                let (body, needs_group) = if crate::pdf::image::png_copy_allowed(png, &options) {
                    let copy = crate::pdf::image::png_copy(png);
                    self.print_str(" (PNG copy)");
                    let mut header = Self::image_header(&entry, attr.as_deref())?;
                    header.extend_from_slice(
                        format!(
                            "/Width {}\n/Height {}\n/BitsPerComponent {}\n/ColorSpace ",
                            png.width, png.height, png.bit_depth
                        )
                        .as_bytes(),
                    );
                    if entry.colorspace_ref != 0 {
                        header.extend_from_slice(
                            format!("{} 0 R\n", entry.colorspace_ref).as_bytes(),
                        );
                    } else if png.color_type == 2 {
                        header.extend_from_slice(b"/DeviceRGB\n");
                    } else {
                        header.extend_from_slice(b"/DeviceGray\n");
                    }
                    let filter = format!(
                        "/Filter/FlateDecode\n/DecodeParms<</Colors {}/Columns {}/BitsPerComponent {}/Predictor 10>>",
                        copy.colors, copy.columns, copy.bits_per_component
                    );
                    let body = crate::pdf::stream_body_with_header(&copy.idat, &filter, &header);
                    (ObjectBody::Ready(body), false)
                } else {
                    use crate::pdf::font::{
                        CachedPngColorSpace, PendingPngCacheCapture, PendingPngColorSpace,
                        PendingPngStream, PngEncodedCacheKey,
                    };
                    let resource_cache = self.host.pdf_resource_cache().cloned();
                    let normalized_level = if compress_level <= 0 {
                        0
                    } else {
                        compress_level.clamp(1, 9)
                    };
                    let png_cache_key = resource_cache.as_ref().map(|_| PngEncodedCacheKey {
                        png_sha256: crate::checkpoint::sha256(&bytes),
                        png_len: bytes.len() as u64,
                        major: options.major,
                        minor: options.minor,
                        hicolor: options.hicolor,
                        apply_gamma: options.apply_gamma,
                        compress_level: normalized_level,
                    });
                    let cached_png = match (&resource_cache, png_cache_key.as_ref()) {
                        (Some(handle), Some(key)) => {
                            handle.lock().ok().and_then(|mut c| c.get_png_encoded(key))
                        }
                        _ => None,
                    };
                    if let Some(cached) = cached_png {
                        let mut header = Self::image_header(&entry, attr.as_deref())?;
                        header.extend_from_slice(
                            format!(
                                "/Width {}\n/Height {}\n/BitsPerComponent {}\n",
                                cached.width, cached.height, cached.bits_per_component
                            )
                            .as_bytes(),
                        );
                        match &cached.colorspace {
                            CachedPngColorSpace::Gray => {
                                if entry.colorspace_ref != 0 {
                                    header.extend_from_slice(
                                        format!("/ColorSpace {} 0 R\n", entry.colorspace_ref)
                                            .as_bytes(),
                                    );
                                } else {
                                    header.extend_from_slice(b"/ColorSpace /DeviceGray\n");
                                }
                            }
                            CachedPngColorSpace::Rgb => {
                                if entry.colorspace_ref != 0 {
                                    header.extend_from_slice(
                                        format!("/ColorSpace {} 0 R\n", entry.colorspace_ref)
                                            .as_bytes(),
                                    );
                                } else {
                                    header.extend_from_slice(b"/ColorSpace /DeviceRGB\n");
                                }
                            }
                            CachedPngColorSpace::Indexed {
                                hival,
                                palette_payload,
                                palette_filter,
                            } => {
                                let palette_object =
                                    self.state.pdf_objects.reserve(PdfObjectKind::Other);
                                if entry.colorspace_ref != 0 {
                                    header.extend_from_slice(
                                        format!("/ColorSpace {} 0 R\n", entry.colorspace_ref)
                                            .as_bytes(),
                                    );
                                } else {
                                    header.extend_from_slice(
                                        format!(
                                            "/ColorSpace [/Indexed /DeviceRGB {} {} 0 R]\n",
                                            hival, palette_object.0
                                        )
                                        .as_bytes(),
                                    );
                                }
                                let palette_body = ObjectBody::shared_stream(
                                    &[],
                                    palette_filter,
                                    std::sync::Arc::clone(palette_payload),
                                );
                                extra_objects.push((palette_object, palette_body));
                            }
                        }
                        if let Some((smask_payload, smask_filter)) = &cached.smask {
                            let smask_object = self.state.pdf_objects.reserve(PdfObjectKind::Other);
                            header.extend_from_slice(
                                format!("/SMask {} 0 R\n", smask_object.0).as_bytes(),
                            );
                            let mut smask_header = b"/Type /XObject\n/Subtype /Image\n".to_vec();
                            smask_header.extend_from_slice(
                                format!(
                                    "/Width {}\n/Height {}\n/BitsPerComponent 8\n/ColorSpace /DeviceGray\n",
                                    cached.width, cached.height
                                )
                                .as_bytes(),
                            );
                            let smask_body = ObjectBody::shared_stream(
                                &smask_header,
                                smask_filter,
                                std::sync::Arc::clone(smask_payload),
                            );
                            extra_objects.push((smask_object, smask_body));
                        }
                        let body = ObjectBody::shared_stream(
                            &header,
                            cached.data_filter,
                            std::sync::Arc::clone(&cached.data_payload),
                        );
                        (body, cached.needs_group)
                    } else {
                        let output =
                            crate::pdf::image::png_output(png, &options).map_err(|error| {
                                ShipoutError::PdfError {
                                    primitive: "image",
                                    message: error.message(),
                                }
                            })?;
                        let stream_filter = if compress_level <= 0 {
                            ""
                        } else {
                            "/Filter /FlateDecode"
                        };
                        let stream_known_bytes = |body: &ObjectBody| -> usize {
                            match body {
                                ObjectBody::SharedStream(s) => s.payload_len(),
                                ObjectBody::Pending(d) => d.try_payload_len().unwrap_or(0),
                                ObjectBody::Ready(v) => v.len(),
                            }
                        };
                        let capture_stream = |body: &ObjectBody| -> Option<PendingPngStream> {
                            match body {
                                ObjectBody::SharedStream(s) => {
                                    Some(PendingPngStream::Ready(s.payload_arc()))
                                }
                                ObjectBody::Pending(deferred) => {
                                    Some(PendingPngStream::Deferred(std::sync::Arc::clone(deferred)))
                                }
                                ObjectBody::Ready(_) => None,
                            }
                        };
                        let should_capture = png_cache_key
                            .as_ref()
                            .is_some_and(|key| !self.pending_png_cache.contains_key(key));
                        let mut known_bytes = 0usize;
                        let mut header = Self::image_header(&entry, attr.as_deref())?;
                        header.extend_from_slice(
                            format!(
                                "/Width {}\n/Height {}\n/BitsPerComponent {}\n",
                                output.width, output.height, output.bits_per_component
                            )
                            .as_bytes(),
                        );
                        let mut palette_extra_idx: Option<(usize, u16)> = None;
                        let mut cs_kind = 0u8; // 0 = Gray, 1 = Rgb, 2 = Indexed
                        match output.colorspace {
                            crate::pdf::image::PngColorSpace::Gray => {
                                if entry.colorspace_ref != 0 {
                                    header.extend_from_slice(
                                        format!("/ColorSpace {} 0 R\n", entry.colorspace_ref)
                                            .as_bytes(),
                                    );
                                } else {
                                    header.extend_from_slice(b"/ColorSpace /DeviceGray\n");
                                }
                            }
                            crate::pdf::image::PngColorSpace::Rgb => {
                                cs_kind = 1;
                                if entry.colorspace_ref != 0 {
                                    header.extend_from_slice(
                                        format!("/ColorSpace {} 0 R\n", entry.colorspace_ref)
                                            .as_bytes(),
                                    );
                                } else {
                                    header.extend_from_slice(b"/ColorSpace /DeviceRGB\n");
                                }
                            }
                            crate::pdf::image::PngColorSpace::Indexed { hival, palette } => {
                                cs_kind = 2;
                                // Palette object is allocated even when an
                                // explicit colorspace ref makes it unreferenced,
                                // exactly as write_png_palette does.
                                let palette_object =
                                    self.state.pdf_objects.reserve(PdfObjectKind::Other);
                                if entry.colorspace_ref != 0 {
                                    header.extend_from_slice(
                                        format!("/ColorSpace {} 0 R\n", entry.colorspace_ref)
                                            .as_bytes(),
                                    );
                                } else {
                                    header.extend_from_slice(
                                        format!(
                                            "/ColorSpace [/Indexed /DeviceRGB {} {} 0 R]\n",
                                            hival, palette_object.0
                                        )
                                        .as_bytes(),
                                    );
                                }
                                let palette_body = self.compressed_stream_uncached(
                                    palette,
                                    Vec::new(),
                                    compress_level,
                                )?;
                                known_bytes =
                                    known_bytes.saturating_add(stream_known_bytes(&palette_body));
                                palette_extra_idx = Some((extra_objects.len(), hival));
                                extra_objects.push((palette_object, palette_body));
                            }
                        }
                        let mut smask_extra_idx: Option<usize> = None;
                        if let Some(smask) = output.smask {
                            let smask_object = self.state.pdf_objects.reserve(PdfObjectKind::Other);
                            header.extend_from_slice(
                                format!("/SMask {} 0 R\n", smask_object.0).as_bytes(),
                            );
                            let mut smask_header = b"/Type /XObject\n/Subtype /Image\n".to_vec();
                            smask_header.extend_from_slice(
                                format!(
                                    "/Width {}\n/Height {}\n/BitsPerComponent 8\n/ColorSpace /DeviceGray\n",
                                    output.width, output.height
                                )
                                .as_bytes(),
                            );
                            let smask_body = self.compressed_stream_uncached(
                                smask,
                                smask_header,
                                compress_level,
                            )?;
                            known_bytes =
                                known_bytes.saturating_add(stream_known_bytes(&smask_body));
                            smask_extra_idx = Some(extra_objects.len());
                            extra_objects.push((smask_object, smask_body));
                        }
                        let body = self.compressed_stream_uncached(
                            output.data,
                            header,
                            compress_level,
                        )?;
                        known_bytes = known_bytes.saturating_add(stream_known_bytes(&body));
                        // Pre-admission size gate: never clone handles or queue
                        // captures whose already-known bytes exceed the PNG cache cap.
                        if should_capture
                            && crate::pdf::font::png_entry_fits_cache(known_bytes)
                        {
                            if let (Some(handle), Some(key), Some(data_stream)) =
                                (resource_cache, png_cache_key, capture_stream(&body))
                            {
                                let pending_cs = match cs_kind {
                                    0 => Some(PendingPngColorSpace::Gray),
                                    1 => Some(PendingPngColorSpace::Rgb),
                                    _ => palette_extra_idx.and_then(|(idx, hival)| {
                                        capture_stream(&extra_objects[idx].1).map(
                                            |palette_stream| PendingPngColorSpace::Indexed {
                                                hival,
                                                palette_stream,
                                                palette_filter: stream_filter,
                                            },
                                        )
                                    }),
                                };
                                let pending_smask = match smask_extra_idx {
                                    None => Some(None),
                                    Some(idx) => capture_stream(&extra_objects[idx].1)
                                        .map(|s| Some((s, stream_filter))),
                                };
                                if let (Some(colorspace), Some(smask)) = (pending_cs, pending_smask)
                                {
                                    let all_ready =
                                        matches!(data_stream, PendingPngStream::Ready(_))
                                            && smask.as_ref().is_none_or(|(s, _)| {
                                                matches!(s, PendingPngStream::Ready(_))
                                            })
                                            && match &colorspace {
                                                PendingPngColorSpace::Indexed {
                                                    palette_stream,
                                                    ..
                                                } => matches!(
                                                    palette_stream,
                                                    PendingPngStream::Ready(_)
                                                ),
                                                _ => true,
                                            };
                                    let capture = PendingPngCacheCapture {
                                        key,
                                        width: output.width,
                                        height: output.height,
                                        bits_per_component: output.bits_per_component,
                                        needs_group: output.needs_group,
                                        colorspace,
                                        data_stream,
                                        data_filter: stream_filter,
                                        smask,
                                    };
                                    if all_ready {
                                        if let Some((k, encoded)) = capture.resolve() {
                                            if let Ok(mut c) = handle.lock() {
                                                c.insert_png_encoded(k, encoded);
                                            }
                                        }
                                    } else {
                                        self.pending_png_cache.push(capture);
                                    }
                                }
                            }
                        }
                        (body, output.needs_group)
                    }
                };
                (body, needs_group)
            }
        };
        self.state.pdf_objects.put_standalone_body(id, body);
        for (object, body) in extra_objects {
            self.state.pdf_objects.put_standalone_body(object, body);
        }
        if needs_group && entry.group_ref > 0 {
            // A format load restores the image table and the group object
            // number but not the C `transparent_page_group` global.
            let group = self
                .pdf_transparent_page_group
                .or_else(|| Some(PdfObjId(entry.group_ref as u32)));
            if let Some(group) = group {
                if !self.pdf_transparent_page_group_written {
                    self.pdf_transparent_page_group_written = true;
                    let mut body = Vec::new();
                    if compress_level == 0 {
                        body.extend_from_slice(b"%PTEX Group needed for transparent pngs\n");
                    }
                    body.extend_from_slice(
                        b"<</Type/Group /S/Transparency /CS/DeviceRGB /I true>>",
                    );
                    self.state.pdf_objects.put_level(group, body, 2);
                }
            }
        }
        self.print_str(">");
        Ok(())
    }

    /// `write_epdf` (`pdftoepdf.cc:854-1103`): emit the selected source page
    /// as a real Form XObject, copy every reachable resource/stream/object,
    /// then run the source `writeRefs` pass.  The source-object map is shared
    /// by the inclusions that are active together and is freed by
    /// `epdf_delete`'s `free_in_obj_list` after the last one is written (in
    /// non-INI runs); descriptor/program caches stay global.
    fn write_pdf_page_object(
        &mut self,
        id: PdfObjId,
        def: &crate::pdf::object::XImageDef,
        entry: &crate::pdf::image::ImageEntry,
    ) -> Result<(), ShipoutError> {
        use crate::pdf::import::{self, PageContents, SourceDocument, SourceEntry};
        let pdf = entry.pdf.as_ref().ok_or(ShipoutError::PdfError {
            primitive: "ext1",
            message: "PDF image metadata missing",
        })?;
        let mut source_entry = if let Some(source) = self.state.pdf_imports.take(&entry.name) {
            source
        } else {
            let bytes = self.state.pdf_image_data.get(&def.image).cloned().ok_or(
                ShipoutError::PdfError {
                    primitive: "image",
                    message: "cannot find image file",
                },
            )?;
            let path = self
                .host
                .find_file_bytes_io(&entry.name, pdflatex_rs_kpse::Format::Tex)
                .map(|(path, _display)| path);
            SourceEntry::open(
                SourceDocument::open(&bytes).map_err(|_error| ShipoutError::PdfError {
                    primitive: "image",
                    message: "xpdf: reading PDF image failed",
                })?,
                path,
                0,
            )
        };
        // `write_epdf` decrements the document's occurrence count before
        // copying the page.  `delete_image` runs after the Form is written.
        source_entry.occurrences -= 1;
        let mut source = source_entry.source;
        let config = self
            .pdf_image_config
            .unwrap_or_else(|| self.freeze_image_config());
        let (info, _) = source
            .page_info(
                None,
                pdf.selected_page,
                pdf.page_box,
                config.major,
                config.minor,
            )
            .map_err(|error| ShipoutError::PdfError {
                primitive: "image",
                message: Box::leak(
                    String::from_utf8_lossy(&error.message())
                        .into_owned()
                        .into_boxed_str(),
                ),
            })?;
        let page_id = *source
            .doc
            .get_pages()
            .get(&(pdf.selected_page as u32))
            .ok_or(ShipoutError::PdfError {
                primitive: "image",
                message: "PDF inclusion: required page does not exist",
            })?;
        let resources = import::page_resources(&source, page_id).cloned();
        let contents =
            import::page_contents(&source, page_id).map_err(|error| ShipoutError::PdfError {
                primitive: "image",
                message: Box::leak(
                    String::from_utf8_lossy(&error.message())
                        .into_owned()
                        .into_boxed_str(),
                ),
            })?;
        let group = import::page_group(&source, page_id).cloned();
        if entry.group_ref != 0 && group.is_none() {
            return Err(ShipoutError::PdfError {
                primitive: "image",
                message: "PDF inclusion: /Group dict missing",
            });
        }
        let page_keys = [
            b"LastModified".as_slice(),
            b"Metadata",
            b"PieceInfo",
            b"SeparationInfo",
        ];
        let mut copied_page_keys = Vec::new();
        let mut metadata_invalid = false;
        for key in page_keys {
            if let Some(value) = import::page_key_object(&source, page_id, key) {
                if !matches!(value, lopdf::Object::Null) {
                    copied_page_keys.push((key.to_vec(), value.clone()));
                    if key == b"Metadata" && !matches!(value, lopdf::Object::Reference(_)) {
                        metadata_invalid = true;
                    }
                }
            }
        }
        let info_ref = source
            .doc
            .trailer
            .get(b"Info")
            .ok()
            .and_then(|obj| obj.as_reference().ok());
        let suppress = self.eqtb.int_par(PDF_SUPPRESS_PTEX_INFO_CODE);
        let sep = if self.eqtb.int_par(PDF_PTEX_USE_UNDERSCORE_CODE) > 0 || config.major >= 2 {
            "_"
        } else {
            "."
        };
        let mut warnings: Vec<Vec<u8>> = Vec::new();
        // `pdf_write_image` renders the expanded `attr` tokens at the source
        // write point, before `write_image` starts with `/Type`.  graphicx
        // uses this for `/Group<</S/Transparency/K false/I false>>`.
        let mut body = Vec::new();
        if let Some(tokens) = &def.attr {
            let attr = self.tokens_to_string(tokens);
            if !attr.is_empty() {
                body.extend_from_slice(&attr);
                body.push(b'\n');
            }
        }
        body.extend_from_slice(b"/Type /XObject\n/Subtype /Form\n/FormType 1\n");
        if suppress & 2 == 0 {
            body.extend_from_slice(format!("/PTEX{sep}FileName (").as_bytes());
            body.extend_from_slice(&import::pdf_string(&entry.name));
            body.extend_from_slice(b")\n");
        }
        if suppress & 4 == 0 {
            body.extend_from_slice(
                format!("/PTEX{sep}PageNumber {}\n", info.page_number).as_bytes(),
            );
        }
        // `write_epdf` uses the current `pdfpagegroupval` when it is
        // nonzero, even for a later PDF whose own `group_ref` is still -1;
        // after writing the separate group object it resets that global.
        let separate_id = if entry.group_ref > 0 {
            Some(PdfObjId(entry.group_ref as u32))
        } else if entry.group_ref < 0 {
            self.pdf_page_group_val
        } else {
            None
        };
        let mut separate_group = None;
        let body = {
            if suppress & 8 == 0 {
                if let Some(info_ref) = info_ref {
                    let info_id = import::copy_reference(
                        &mut self.state.pdf_objects,
                        &mut source.map,
                        &mut source.queue,
                        info_ref,
                    );
                    body.extend_from_slice(
                        format!("/PTEX{sep}InfoDict {} 0 R\n", info_id.number()).as_bytes(),
                    );
                }
            }
            let rotate = info.rotate;
            if rotate != 0 && rotate % 90 == 0 {
                let scale = match rotate {
                    90 => Some((
                        0.0,
                        -1.0,
                        1.0,
                        0.0,
                        info.bbox[0] - info.bbox[1],
                        info.bbox[1] + info.bbox[2],
                    )),
                    180 => Some((
                        -1.0,
                        0.0,
                        0.0,
                        -1.0,
                        info.bbox[0] + info.bbox[2],
                        info.bbox[1] + info.bbox[3],
                    )),
                    270 => Some((
                        0.0,
                        1.0,
                        -1.0,
                        0.0,
                        info.bbox[0] + info.bbox[3],
                        info.bbox[1] - info.bbox[0],
                    )),
                    _ => None,
                };
                if let Some((a, b, c, d, e, f)) = scale {
                    self.print_str(", page is rotated ");
                    self.print_int(rotate);
                    self.print_str(" degrees");
                    let text = import::strip_zeros(format!(
                        "/Matrix [{a:.8} {b:.8} {c:.8} {d:.8} {e:.8} {f:.8}]\n"
                    ));
                    body.extend_from_slice(text.as_bytes());
                }
            }
            let bbox = import::strip_zeros(format!(
                "/BBox [{:.8} {:.8} {:.8} {:.8}]\n",
                info.bbox[0], info.bbox[1], info.bbox[2], info.bbox[3]
            ));
            body.extend_from_slice(bbox.as_bytes());
            for (key, value) in &copied_page_keys {
                body.push(b'\n');
                body.push(b'/');
                body.extend_from_slice(key);
                body.push(b' ');
                let text = import::copy_object(
                    &source.doc,
                    &mut self.state.pdf_objects,
                    &mut source.map,
                    &mut source.queue,
                    value,
                )
                .map_err(|_error| ShipoutError::PdfError {
                    primitive: "image",
                    message: "PDF inclusion: cannot copy page dictionary",
                })?;
                body.extend_from_slice(&text);
            }
            if let Some(group_dict) = &group {
                if let Some(group_id) = separate_id {
                    separate_group = Some(group_dict.clone());
                    body.extend_from_slice(
                        format!("/Group {} 0 R\n", group_id.number()).as_bytes(),
                    );
                } else if entry.group_ref != 0 {
                    if self.eqtb.int_par(PDF_SUPPRESS_WARNING_PAGE_GROUP_CODE) == 0 {
                        self.pdftex_warn_file(
                            &entry.name,
                            b"PDF inclusion: multiple pdfs with page group included in a single page",
                        );
                    }
                    body.extend_from_slice(b"/Group ");
                    let text = import::copy_direct_dictionary(
                        &source.doc,
                        &mut self.state.pdf_objects,
                        &mut source.map,
                        &mut source.queue,
                        group_dict,
                    )
                    .map_err(|_| ShipoutError::PdfError {
                        primitive: "image",
                        message: "PDF inclusion: /Group dict missing",
                    })?;
                    body.extend_from_slice(&text);
                    body.push(b'\n');
                }
            }
            if let Some(resources) = &resources {
                let text = import::write_page_resources(
                    &mut source,
                    &mut self.state.pdf_objects,
                    resources,
                    &mut self.pdf_font_cache,
                    &mut self.host,
                    config.copy_fonts,
                    &mut warnings,
                )
                .map_err(|error| ShipoutError::PdfError {
                    primitive: "image",
                    message: Box::leak(
                        String::from_utf8_lossy(&error.message())
                            .into_owned()
                            .into_boxed_str(),
                    ),
                })?;
                body.extend_from_slice(&text);
            } else {
                warnings.push(
                    b"PDF inclusion: /Resources missing. 'This practice is not recommended' (PDF Ref)"
                        .to_vec(),
                );
            }
            let compress_level = self.eqtb.int_par(PDF_COMPRESS_LEVEL_CODE);
            match contents {
                PageContents::Single(stream) => {
                    body.splice(..0, *b"<<\n");
                    let length = stream
                        .dict
                        .get(b"Length")
                        .ok()
                        .cloned()
                        .unwrap_or(lopdf::Object::Integer(stream.content.len() as i64));
                    let length = import::resolve_in(&source.doc, &length)
                        .cloned()
                        .unwrap_or(length);
                    body.extend_from_slice(b"/Length ");
                    let text = import::copy_object(
                        &source.doc,
                        &mut self.state.pdf_objects,
                        &mut source.map,
                        &mut source.queue,
                        &length,
                    )
                    .map_err(|_| ShipoutError::PdfError {
                        primitive: "image",
                        message: "PDF inclusion: invalid stream length",
                    })?;
                    body.extend_from_slice(&text);
                    body.push(b'\n');
                    if let Ok(filter) = stream.dict.get(b"Filter") {
                        if !matches!(filter, lopdf::Object::Null) {
                            let filter = import::resolve_in(&source.doc, filter)
                                .cloned()
                                .unwrap_or_else(|| filter.clone());
                            body.extend_from_slice(b"/Filter ");
                            let text = import::copy_object(
                                &source.doc,
                                &mut self.state.pdf_objects,
                                &mut source.map,
                                &mut source.queue,
                                &filter,
                            )
                            .map_err(|_| ShipoutError::PdfError {
                                primitive: "image",
                                message: "PDF inclusion: invalid stream filter",
                            })?;
                            body.extend_from_slice(&text);
                            body.push(b'\n');
                            if let Ok(params) = stream.dict.get(b"DecodeParms") {
                                if !matches!(params, lopdf::Object::Null) {
                                    let params = import::resolve_in(&source.doc, params)
                                        .cloned()
                                        .unwrap_or_else(|| params.clone());
                                    body.extend_from_slice(b"/DecodeParms ");
                                    let text = import::copy_object(
                                        &source.doc,
                                        &mut self.state.pdf_objects,
                                        &mut source.map,
                                        &mut source.queue,
                                        &params,
                                    )
                                    .map_err(|_| {
                                        ShipoutError::PdfError {
                                            primitive: "image",
                                            message: "PDF inclusion: invalid decode parameters",
                                        }
                                    })?;
                                    body.extend_from_slice(&text);
                                    body.push(b'\n');
                                }
                            }
                        }
                    }
                    body.extend_from_slice(b">>\nstream\n");
                    body.extend_from_slice(&stream.content);
                    body.extend_from_slice(b"\nendstream");
                    ObjectBody::Ready(body)
                }
                PageContents::Decoded(payload) => self.compressed_stream(payload, body, compress_level)?,
            }
        };
        self.state.pdf_objects.put_standalone_body(id, body);
        for warning in warnings {
            self.pdftex_warn_file(&entry.name, &warning);
        }
        if metadata_invalid {
            self.pdftex_warn_file(
                &entry.name,
                b"PDF inclusion: /Metadata must be indirect object",
            );
        }
        if separate_id.is_some() {
            self.pdf_page_group_val = None;
        }
        if let (Some(group_id), Some(group_dict)) = (separate_id, separate_group) {
            let group_body;
            {
                group_body = import::copy_direct_dictionary(
                    &source.doc,
                    &mut self.state.pdf_objects,
                    &mut source.map,
                    &mut source.queue,
                    &group_dict,
                )
                .map_err(|_| ShipoutError::PdfError {
                    primitive: "image",
                    message: "PDF inclusion: /Group dict missing",
                })?;
            }
            self.state.pdf_objects.put_level(group_id, group_body, 2);
        }
        import::write_references(&mut source, &mut self.state.pdf_objects).map_err(|error| {
            ShipoutError::PdfError {
                primitive: "image",
                message: Box::leak(
                    String::from_utf8_lossy(&error.message())
                        .into_owned()
                        .into_boxed_str(),
                ),
            }
        })?;
        // `delete_image` runs after `write_epdf`.  In INI mode the source
        // returns before `epdf_delete`, so the map survives to the dump; in
        // an ordinary run `epdf_delete` frees it once the occurrence count
        // goes negative, while a still-positive cycle keeps it for later
        // inclusions.  The parsed document may be retained as the single
        // released record, but its copied-object identity map is empty.
        source_entry.source = source;
        let stat = source_entry
            .path
            .clone()
            .and_then(|path| self.host.source_file_stat_io(&path));
        self.state.pdf_imports.finish_write_with_stat(
            entry.name.clone(),
            source_entry,
            self.ini,
            stat,
        );
        Ok(())
    }

    fn image_procset(&self, images: &[PdfObjId]) -> u8 {
        let mut flags = 0u8;
        for id in images {
            if let Some(def) = self.state.pdf_objects.ximage_def(id.0 as i32) {
                if let Some(entry) = self.state.pdf_images.get(def.image) {
                    flags |= entry.color;
                }
            }
        }
        flags
    }

    fn image_header(
        entry: &crate::pdf::image::ImageEntry,
        attr: Option<&[u8]>,
    ) -> Result<Vec<u8>, ShipoutError> {
        let mut header = b"/Type /XObject\n/Subtype /Image\n".to_vec();
        if let Some(attr) = attr {
            if !attr.is_empty() {
                // `pdf_write_image`: attr is rendered at the source write
                // point, before write_image's /Type line.
                let mut with_attr = Vec::new();
                with_attr.extend_from_slice(attr);
                with_attr.push(b'\n');
                with_attr.extend_from_slice(&header);
                header = with_attr;
            }
        }
        if entry.width <= 0 || entry.height <= 0 {
            return Err(ShipoutError::PdfError {
                primitive: "ext1",
                message: "invalid image dimensions",
            });
        }
        Ok(header)
    }

    fn jpeg_body(
        &mut self,
        parsed: &crate::pdf::image::ParsedImage,
        entry: &crate::pdf::image::ImageEntry,
        attr: Option<&[u8]>,
        bytes: &[u8],
    ) -> Result<Vec<u8>, ShipoutError> {
        let jpeg = parsed.jpeg.as_ref().ok_or(ShipoutError::PdfError {
            primitive: "image",
            message: "reading JPEG image failed",
        })?;
        let mut body = b"<<\n".to_vec();
        if let Some(attr) = attr {
            if !attr.is_empty() {
                body.extend_from_slice(attr);
                body.push(b'\n');
            }
        }
        body.extend_from_slice(b"/Type /XObject\n/Subtype /Image\n");
        body.extend_from_slice(
            format!(
                "/Width {}\n/Height {}\n/BitsPerComponent {}\n/Length {}\n",
                jpeg.width, jpeg.height, jpeg.bits_per_component, jpeg.length
            )
            .as_bytes(),
        );
        body.extend_from_slice(b"/ColorSpace ");
        if entry.colorspace_ref != 0 {
            body.extend_from_slice(format!("{} 0 R\n", entry.colorspace_ref).as_bytes());
        } else {
            match jpeg.color_space {
                1 => body.extend_from_slice(b"/DeviceGray\n"),
                3 => body.extend_from_slice(b"/DeviceRGB\n"),
                4 => body.extend_from_slice(b"/DeviceCMYK\n/Decode [1 0 1 0 1 0 1 0]\n"),
                other => {
                    return Err(ShipoutError::PdfError {
                        primitive: "image",
                        message: match other {
                            0 => "Unsupported color space 0",
                            _ => "Unsupported color space",
                        },
                    });
                }
            }
        }
        body.extend_from_slice(b"/Filter /DCTDecode\n>>\nstream\n");
        if bytes.len() < jpeg.length {
            return Err(ShipoutError::PdfError {
                primitive: "image",
                message: "reading JPEG image failed (premature file end)",
            });
        }
        body.extend_from_slice(&bytes[..jpeg.length]);
        body.extend_from_slice(b"\nendstream");
        Ok(body)
    }

    /// `<Write out pending raw objects>` (`pdftex.web:19512`).  Objects are
    /// written once even when `\pdfrefobj` appears repeatedly (including
    /// inside leader replicas).
    fn write_pending_raw_objects(&mut self, ids: &[i32]) -> Result<(), ShipoutError> {
        for &id in ids {
            self.write_raw_object(id)?;
        }
        Ok(())
    }

    /// `pdf_write_obj` (`pdftex.web:19451`).  Token rendering happens here,
    /// at the source write point; a file payload is read here too.  The
    /// source's `pdf_begin_stream` (`:15574`) reads the live
    /// `\pdfcompresslevel` for every raw stream, so page-level freezing must
    /// not leak into this primitive.
    fn write_raw_object(&mut self, id: i32) -> Result<(), ShipoutError> {
        if self.state.pdf_objects.raw_is_written(id) {
            return Ok(());
        }
        let Some(def) = self.state.pdf_objects.raw_def(id).cloned() else {
            return Err(ShipoutError::UnresolvedRawObject(id));
        };
        let compress_level = self.eqtb.int_par(PDF_COMPRESS_LEVEL_CODE);
        self.state
            .pdf_objects
            .set_stream_compress_level(compress_level);
        // `s := tokens_to_string(obj_obj_data(n)); delete_toks(...)`
        // (`pdftex.web:19451-19456`).  Rendering happens now, with the live
        // `\escapechar` and printer state; the definition kept tokens.
        let data = self.tokens_to_string(&def.data);
        let attr = if def.stream {
            def.attr
                .as_ref()
                .map(|tokens| self.tokens_to_string(tokens))
        } else {
            None
        };
        let mut data = if def.file {
            let Some((path, _)) = self
                .host
                .find_file_bytes_io(&data, pdflatex_rs_kpse::Format::Tex)
            else {
                self.print_nl("! ");
                self.print_bytes(&data);
                self.print_str(" not found.");
                return Err(ShipoutError::PdfError {
                    primitive: "ext5",
                    message: "cannot open file for embedding",
                });
            };
            let Some(bytes) = self
                .host
                .read_file_io(&path, crate::session::ReadMode::Whole)
            else {
                self.print_nl("! ");
                self.print_bytes(&data);
                self.print_str(" not found.");
                return Err(ShipoutError::PdfError {
                    primitive: "ext5",
                    message: "cannot open file for embedding",
                });
            };
            // The source prints `<<name>>` to the log/terminal, not the PDF.
            self.print_str("<<");
            self.print_bytes(&data);
            self.print_str(">>");
            bytes
        } else {
            data
        };
        let body = if def.stream {
            let mut header = attr.unwrap_or_default();
            if !header.is_empty() {
                header.push(b'\n');
            }
            self.compressed_stream(data, header, compress_level)?
        } else {
            if !def.file || (!data.is_empty() && data.last() != Some(&b'\n')) {
                data.push(b'\n');
            }
            ObjectBody::Ready(data)
        };
        if !self.state.pdf_objects.mark_raw_body_written(id, body) {
            return Err(ShipoutError::UnresolvedRawObject(id));
        }
        Ok(())
    }

    fn compressed_stream(
        &self,
        data: Vec<u8>,
        header: Vec<u8>,
        level: i32,
    ) -> Result<ObjectBody, ShipoutError> {
        ObjectBody::stream_with_cache(
            Cow::Owned(data),
            header,
            level,
            Some(&self.pdf_workers),
            self.host.pdf_resource_cache(),
        )
        .map_err(ShipoutError::Io)
    }

    fn compressed_stream_uncached(
        &self,
        data: Vec<u8>,
        header: Vec<u8>,
        level: i32,
    ) -> Result<ObjectBody, ShipoutError> {
        ObjectBody::stream(Cow::Owned(data), header, level, Some(&self.pdf_workers))
            .map_err(ShipoutError::Io)
    }

    /// Called by `\immediate\pdfobj`: the source's `pdf_begin_obj` runs
    /// `check_pdfversion`/`ensure_pdf_open` first, so an immediate object can
    /// start the PDF file before the first page.
    pub(crate) fn write_raw_object_immediate(&mut self, id: i32) -> Result<(), ShipoutError> {
        self.start_pdf_output()?;
        self.write_raw_object(id)
    }

    fn pdf_raw_page_attr(&mut self) -> Option<Vec<u8>> {
        let list = self.eqtb.toks_par(PDF_PAGE_ATTR_LOC);
        if list.is_empty() {
            return None;
        }
        let bytes = self.tokens_to_string(&list);
        if bytes.is_empty() { None } else { Some(bytes) }
    }

    fn pdf_raw_page_resources(&mut self) -> Option<Vec<u8>> {
        let list = self.eqtb.toks_par(PDF_PAGE_RESOURCES_LOC);
        if list.is_empty() {
            return None;
        }
        let bytes = self.tokens_to_string(&list);
        if bytes.is_empty() { None } else { Some(bytes) }
    }

    fn out_whatsit(
        &mut self,
        id: NodeId,
        w: Whatsit,
        content: &mut ContentBuilder,
        cursor: &Cursor,
        resources: &mut PdfResources,
        level: i32,
        parent_box: &BoxNode,
        anchor: MarkAnchor,
    ) -> Result<(), ShipoutError> {
        match w {
            Whatsit::Open { .. } | Whatsit::Write { .. } | Whatsit::Close { .. } => {
                // `pdftex.web:36179-36198`: deferred file operations are not
                // implemented inside leader replicas.  Immediate operations
                // during construction still run through `out_what` directly.
                if !self.doing_leaders {
                    self.out_what(id);
                }
                Ok(())
            }
            Whatsit::Language { .. } => Ok(()),
            Whatsit::Special { late, tokens } => {
                self.out_special(id, &tokens, late, content, cursor)
            }
            Whatsit::Pdf(p) => {
                self.out_pdf_whatsit(id, p, content, cursor, resources, level, parent_box, anchor)
            }
        }
    }

    /// `pdf_special` (`pdftex.web:18704-18730`): render the token list at its
    /// list position, then apply the source `literal(s, scan_special, true)`
    /// filter.  Only a leading `PDF:`/`pdf:` payload reaches the content
    /// stream; empty, `SRC:`/`src:` and other ordinary specials are ignored,
    /// the latter with the source's exact warning.  `\special shipout`
    /// expands its stored tokens here rather than at construction.
    fn out_special(
        &mut self,
        id: NodeId,
        tokens: &TokenList,
        late: bool,
        content: &mut ContentBuilder,
        cursor: &Cursor,
    ) -> Result<(), ShipoutError> {
        let expanded = if late {
            self.expand_write_list(tokens)
        } else {
            tokens.clone()
        };
        let data = self.tokens_to_string(&expanded);
        let is_pdf = data.starts_with(b"PDF:") || data.starts_with(b"pdf:");
        if !is_pdf {
            let silent = data.is_empty() || data.starts_with(b"SRC:") || data.starts_with(b"src:");
            if !silent {
                self.print_nl("Non-PDF special ignored!");
                self.print_nl("<special> ");
                self.slow_print_substr(&data, 64);
                self.print_ln();
            }
            return Ok(());
        }
        let (mode, start) = if data[4..].starts_with(b"direct:") {
            (crate::nodes::LiteralMode::DirectAlways, 4 + 7)
        } else if data[4..].starts_with(b"page:") {
            (crate::nodes::LiteralMode::DirectPage, 4 + 5)
        } else {
            (crate::nodes::LiteralMode::SetOrigin, 4)
        };
        content
            .literal(&data[start..], mode, cursor.h, cursor.v)
            .map_err(|_| ShipoutError::DimensionOverflow { at: id })
    }

    /// `slow_print_substr` (`pdftex.web:16427-16439`): its loop prints
    /// `max_len+1` characters before appending the ellipsis.
    fn slow_print_substr(&mut self, data: &[u8], max_len: usize) {
        let shown = data.len().min(max_len.saturating_add(1));
        for &b in &data[..shown] {
            self.print_char(b as i32);
        }
        if shown < data.len() {
            self.print_str("...");
        }
    }

    /// `pdf_out_literal` (`pdftex.web:18575`), `pdf_out_colorstack`
    /// (`:18599`), and the page-mark branches of `pdf_hlist_out`/
    /// `pdf_vlist_out`.  Everything runs at the exact list position.
    fn out_pdf_whatsit(
        &mut self,
        id: NodeId,
        whatsit: PdfWhatsit,
        content: &mut ContentBuilder,
        cursor: &Cursor,
        resources: &mut PdfResources,
        level: i32,
        parent_box: &BoxNode,
        anchor: MarkAnchor,
    ) -> Result<(), ShipoutError> {
        match whatsit {
            PdfWhatsit::Literal { late, mode, tokens } => {
                let list = if late {
                    self.expand_write_list(&tokens)
                } else {
                    tokens
                };
                let data = self.tokens_to_string(&list);
                content
                    .literal(&data, mode, cursor.h, cursor.v)
                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                Ok(())
            }
            PdfWhatsit::ColorStack {
                stack,
                command,
                tokens,
            } => {
                if stack >= self.pdf_color.used() as i32 {
                    self.print_nl("");
                    self.print_str("Color stack ");
                    self.print_int(stack);
                    self.print_str(" is not initialized for use!");
                    self.print_nl("");
                    return Ok(());
                }
                let data = tokens.as_ref().map(|tokens| {
                    let list = tokens.clone();
                    self.tokens_to_string(&list)
                });
                match command {
                    ColorStackCommand::Set => {
                        let value = data.unwrap_or_default();
                        let mode = self.pdf_color.set(stack, value.clone());
                        if !value.is_empty() {
                            content
                                .literal(&value, mode, cursor.h, cursor.v)
                                .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                        }
                    }
                    ColorStackCommand::Push => {
                        let value = data.unwrap_or_default();
                        let mode = self.pdf_color.push(stack, value.clone());
                        if !value.is_empty() {
                            content
                                .literal(&value, mode, cursor.h, cursor.v)
                                .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                        }
                    }
                    ColorStackCommand::Pop => {
                        let (mode, data, warned) = self.pdf_color.pop(stack);
                        if warned {
                            self.pdftex_warn(
                                format!("pop empty color page stack {stack}").as_bytes(),
                            );
                        }
                        if let Some(data) = data {
                            if !data.is_empty() {
                                content
                                    .literal(&data, mode, cursor.h, cursor.v)
                                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                            }
                        }
                    }
                    ColorStackCommand::Current => {
                        let (mode, data) = self.pdf_color.current(stack);
                        if let Some(data) = data {
                            if !data.is_empty() {
                                content
                                    .literal(&data, mode, cursor.h, cursor.v)
                                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                            }
                        }
                    }
                }
                Ok(())
            }
            PdfWhatsit::SetMatrix { tokens } => {
                let data = self.tokens_to_string(&tokens);
                let mut literal = data;
                // `pdfsetmatrix` (`utils.c:1406`): form mode returns success
                // without parsing, so a malformed matrix inside an XForm is
                // emitted literally and is not a pdfTeX error.
                if self.pdf_shipping_page {
                    let Some((a, b, c, d)) = parse_matrix(&literal) else {
                        return Err(ShipoutError::PdfError {
                            primitive: "\\pdfsetmatrix",
                            message: "Unrecognized format.",
                        });
                    };
                    let h = i32::try_from(cursor.h)
                        .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                    let v = i32::try_from(cursor.v)
                        .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                    self.pdf_graphics.set_matrix(h, v, a, b, c, d);
                }
                // `pdf_out_setmatrix` (`pdftex.web:18666`): append exactly
                // " 0 0 cm" to the rendered token list, with set_origin.
                literal.extend_from_slice(b" 0 0 cm");
                content
                    .literal(
                        &literal,
                        crate::nodes::LiteralMode::SetOrigin,
                        cursor.h,
                        cursor.v,
                    )
                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                Ok(())
            }
            PdfWhatsit::Save => {
                let h = i32::try_from(cursor.h)
                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                let v = i32::try_from(cursor.v)
                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                self.pdf_graphics.save(h, v);
                content
                    .literal(
                        b"q",
                        crate::nodes::LiteralMode::SetOrigin,
                        cursor.h,
                        cursor.v,
                    )
                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                Ok(())
            }
            PdfWhatsit::Restore => {
                let h = i32::try_from(cursor.h)
                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                let v = i32::try_from(cursor.v)
                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                if let Some((diff_h, diff_v)) = self.pdf_graphics.restore(h, v) {
                    // `checkpdfrestore` warns only for a nonzero difference.
                    if diff_h != 0 || diff_v != 0 {
                        self.pdftex_warn(
                            format!("Misplaced \\pdfrestore by ({diff_h}sp, {diff_v}sp)")
                                .as_bytes(),
                        );
                    }
                } else {
                    self.pdftex_warn(b"\\pdfrestore: missing \\pdfsave");
                }
                // The source emits `Q` even when the position stack
                // underflowed; `checkpdfrestore` only returned early.
                content
                    .literal(
                        b"Q",
                        crate::nodes::LiteralMode::SetOrigin,
                        cursor.h,
                        cursor.v,
                    )
                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                Ok(())
            }
            PdfWhatsit::SavePos => {
                // `@<Save current position to |pdf_last_x_pos|,
                // |pdf_last_y_pos|@>` (`pdftex.web:37061`), used from both
                // hlist and vlist traversal and also inside leader replicas.
                // `cur_h` is already relative to the page's lower-left
                // origin; vertical is measured down from `cur_page_height`.
                let h = i32::try_from(cursor.h)
                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                let v = i32::try_from(cursor.v)
                    .map_err(|_| ShipoutError::DimensionOverflow { at: id })?;
                self.pdf_last_x_pos = h;
                // pdfTeX stores the integer result with 32-bit wraparound.
                self.pdf_last_y_pos = content.page_height().wrapping_sub(v);
                Ok(())
            }
            PdfWhatsit::RefObj { object } => {
                // `pdf_refobj_node` appends the object number to the
                // page-local `pdf_obj_list`; it never moves the cursor.
                self.pdf_pending_objects.push(object.number() as i32);
                Ok(())
            }
            PdfWhatsit::RefXform {
                object,
                width: _,
                height: _,
                depth: _,
            } => {
                // Handled in the hlist/vlist output branches so the correct
                // axis advance is applied.  Keep an exhaustive defensive arm.
                self.out_form(id, object, content, cursor, resources)
            }
            PdfWhatsit::RefXimage {
                object,
                width: _,
                height: _,
                depth: _,
            } => {
                // Handled in the hlist/vlist branches for source axis
                // advance; keep the exhaustive defensive path.
                self.out_image(id, object, content, cursor, resources)
            }
            PdfWhatsit::Annot { data, .. } => {
                // The live geometry/object words are read from the node in
                // the arena, not from this temporary clone: leader replicas
                // revisit the same source node.
                self.do_annot(id, data, cursor, parent_box, anchor)
            }
            PdfWhatsit::StartLink { attr, action, .. } => {
                self.do_link(id, attr, action, level, cursor, parent_box, anchor)
            }
            PdfWhatsit::EndLink => self.end_link(level, cursor, content.page_height()),
            PdfWhatsit::Dest {
                id,
                dest_type,
                zoom,
                width,
                height,
                depth,
            } => self.do_dest(
                id,
                dest_type,
                zoom,
                width,
                height,
                depth,
                cursor,
                parent_box,
                anchor,
                content.page_height(),
            ),
            PdfWhatsit::Other { .. } => Err(ShipoutError::UnsupportedWhatsit {
                node: "pdf whatsit",
                at: id,
            }),
        }
    }

    fn mark_dimension(value: i64) -> Result<i32, ShipoutError> {
        i32::try_from(value).map_err(|_| ShipoutError::DimensionOverflow { at: NodeId(0) })
    }

    /// `set_rect_dimens` (`pdftex.web:36434-36462`).
    #[allow(clippy::too_many_arguments)]
    fn set_rect_dimens(
        &mut self,
        parent_box: &BoxNode,
        x: i64,
        y: i64,
        w: i32,
        h: i32,
        d: i32,
        margin: i32,
        cursor: &Cursor,
        page_height: i32,
    ) -> Result<PdfRect, ShipoutError> {
        let running = |value: i32| value == NULL_FLAG;
        let left = cursor.h;
        let right = if running(w) {
            x + parent_box.width as i64
        } else {
            cursor.h + w as i64
        };
        let top = if running(h) {
            y - parent_box.height as i64
        } else {
            cursor.v - h as i64
        };
        let bottom = if running(d) {
            y + parent_box.depth as i64
        } else {
            cursor.v + d as i64
        };
        let mut left = Self::mark_dimension(left)?;
        let mut right = Self::mark_dimension(right)?;
        let mut top = Self::mark_dimension(top)?;
        let mut bottom = Self::mark_dimension(bottom)?;
        if self.pdf_graphics.matrix_used() {
            let (llx, lly, urx, ury) = self.pdf_graphics.transform_rect(
                left,
                page_height.wrapping_sub(bottom),
                right,
                page_height.wrapping_sub(top),
            );
            left = llx;
            bottom = page_height.wrapping_sub(lly);
            right = urx;
            top = page_height.wrapping_sub(ury);
        }
        let margin = margin as i64;
        Ok(PdfRect {
            left: Self::mark_dimension(left as i64 - margin)?,
            top: Self::mark_dimension(top as i64 - margin)?,
            right: Self::mark_dimension(right as i64 + margin)?,
            bottom: Self::mark_dimension(bottom as i64 + margin)?,
        })
    }

    /// `set_rect_dimens` only for the destination types that use it.
    #[allow(clippy::too_many_arguments)]
    fn dest_rect(
        &mut self,
        dest_type: PdfDestType,
        width: i32,
        height: i32,
        depth: i32,
        parent_box: &BoxNode,
        anchor: MarkAnchor,
        cursor: &Cursor,
        page_height: i32,
    ) -> Result<PdfRect, ShipoutError> {
        let margin = self.eqtb.dimen_par(PDF_DEST_MARGIN_CODE);
        let uses_rect = match dest_type {
            PdfDestType::Xyz
            | PdfDestType::FitH
            | PdfDestType::FitV
            | PdfDestType::FitBH
            | PdfDestType::FitBV
            | PdfDestType::FitR => self.pdf_graphics.matrix_used(),
            PdfDestType::Fit | PdfDestType::FitB => false,
        };
        if uses_rect || dest_type == PdfDestType::FitR {
            let (w, h, d) = if dest_type == PdfDestType::FitR {
                (width, height, depth)
            } else {
                (0, 0, 0)
            };
            return self.set_rect_dimens(
                parent_box,
                anchor.left_edge,
                anchor.y,
                w,
                h,
                d,
                margin,
                cursor,
                page_height,
            );
        }
        let mut rect = PdfRect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        match dest_type {
            PdfDestType::Xyz => {
                rect.left = Self::mark_dimension(cursor.h)?;
                rect.top = Self::mark_dimension(cursor.v)?;
            }
            PdfDestType::FitH | PdfDestType::FitBH => {
                rect.top = Self::mark_dimension(cursor.v)?;
            }
            PdfDestType::FitV | PdfDestType::FitBV => {
                rect.left = Self::mark_dimension(cursor.h)?;
            }
            PdfDestType::Fit | PdfDestType::FitB | PdfDestType::FitR => {}
        }
        Ok(rect)
    }

    /// Read the live four words and object number of a source link/annotation
    /// whatsit node.  pdfTeX keeps both in `mem[p+1..p+4]`/`mem[p+6]`.
    fn mark_node_fields(&self, id: NodeId) -> Result<(PdfObjId, PdfMarkGeometry), ShipoutError> {
        match self.nodes.get(id) {
            Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::StartLink {
                object, geometry, ..
            })))
            | Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Annot {
                object, geometry, ..
            }))) => Ok((*object, *geometry)),
            _ => Err(ShipoutError::UnsupportedWhatsit {
                node: "link/annotation marker",
                at: id,
            }),
        }
    }

    /// Replace the live words/object number of a source marker node.
    fn set_mark_node_fields(
        &mut self,
        id: NodeId,
        object: PdfObjId,
        geometry: PdfMarkGeometry,
    ) -> Result<(), ShipoutError> {
        match self.nodes.get_mut(id) {
            Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::StartLink {
                object: node_object,
                geometry: node_geometry,
                ..
            })))
            | Some(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::Annot {
                object: node_object,
                geometry: node_geometry,
                ..
            }))) => {
                *node_object = object;
                *node_geometry = geometry;
            }
            _ => {
                return Err(ShipoutError::UnsupportedWhatsit {
                    node: "link/annotation marker",
                    at: id,
                });
            }
        }
        Ok(())
    }

    /// Read or initialize the page-local live `(object, geometry)` slot for a
    /// visited link/annotation whatsit node.  Keying by `(shared_box_path, id)`
    /// keeps CoW box copies independent while preserving pdfTeX's in-place
    /// mutation semantics across leader replicas of the same box instance.
    fn mark_node_visit_slot(
        &mut self,
        id: NodeId,
    ) -> Result<(MarkNodeRef, PdfObjId, PdfMarkGeometry), ShipoutError> {
        if self.pdf_marks.shared_box_path.is_empty() {
            let (object, geometry) = self.mark_node_fields(id)?;
            return Ok((MarkNodeRef::Whatsit(id), object, geometry));
        }
        let key: (Box<[NodeId]>, NodeId) = (
            self.pdf_marks.shared_box_path.as_slice().into(),
            id,
        );
        if let Some(&slot) = self.pdf_marks.whatsit_index.get(&key) {
            let (object, geometry) = self.pdf_marks.whatsit_states[slot];
            return Ok((MarkNodeRef::Shared(slot), object, geometry));
        }
        let (object, geometry) = self.mark_node_fields(id)?;
        let slot = self.pdf_marks.whatsit_states.len();
        self.pdf_marks.whatsit_states.push((object, geometry));
        self.pdf_marks.whatsit_index.insert(key, slot);
        Ok((MarkNodeRef::Shared(slot), object, geometry))
    }

    fn set_mark_slot_fields(
        &mut self,
        node: MarkNodeRef,
        object: PdfObjId,
        geometry: PdfMarkGeometry,
    ) -> Result<(), ShipoutError> {
        match node {
            MarkNodeRef::Whatsit(id) => self.set_mark_node_fields(id, object, geometry),
            MarkNodeRef::Shared(slot) => {
                self.pdf_marks.whatsit_states[slot] = (object, geometry);
                Ok(())
            }
            MarkNodeRef::Appended(_) => unreachable!("appended links have no source whatsit"),
        }
    }

    /// Write-time read of the rectangle fields (`obj_annot_ptr(i)` in
    /// `<Write out PDF annotations>`/`<Write out PDF link annotations>`).
    fn mark_geometry(&self, node: MarkNodeRef) -> Result<PdfMarkGeometry, ShipoutError> {
        match node {
            MarkNodeRef::Whatsit(id) => Ok(self.mark_node_fields(id)?.1),
            MarkNodeRef::Shared(slot) => self
                .pdf_marks
                .whatsit_states
                .get(slot)
                .map(|(_, geometry)| *geometry)
                .ok_or(ShipoutError::UnsupportedWhatsit {
                    node: "link/annotation marker",
                    at: NodeId(0),
                }),
            MarkNodeRef::Appended(index) => self.pdf_marks.appended.get(index).copied().ok_or(
                ShipoutError::UnsupportedWhatsit {
                    node: "appended running link node",
                    at: NodeId(0),
                },
            ),
        }
    }

    /// `end_link` writes `pdf_right`, or all four rectangle words after a
    /// matrix recalculation, on the last running-link node.
    fn set_mark_geometry(&mut self, node: MarkNodeRef, geometry: PdfMarkGeometry) {
        match node {
            MarkNodeRef::Whatsit(id) => {
                if let Ok((object, _)) = self.mark_node_fields(id) {
                    let _ = self.set_mark_node_fields(id, object, geometry);
                }
            }
            MarkNodeRef::Shared(slot) => {
                if let Some((_, stored)) = self.pdf_marks.whatsit_states.get_mut(slot) {
                    *stored = geometry;
                }
            }
            MarkNodeRef::Appended(index) => {
                if let Some(slot) = self.pdf_marks.appended.get_mut(index) {
                    *slot = geometry;
                }
            }
        }
    }

    fn set_mark_right(&mut self, node: MarkNodeRef, right: i32) {
        let mut geometry = match self.mark_geometry(node) {
            Ok(geometry) => geometry,
            Err(_) => return,
        };
        geometry.words[2] = right;
        self.set_mark_geometry(node, geometry);
    }

    /// `<Create link annotations for the current hbox if needed>`
    /// (`pdftex.web:18790-18797`).
    fn append_running_links(
        &mut self,
        level: i32,
        parent_box: &BoxNode,
        left_edge: i64,
        base_line: i64,
        page_height: i32,
    ) -> Result<(), ShipoutError> {
        let generation = self.pdf_marks.generation;
        let margin = self.eqtb.dimen_par(PDF_LINK_MARGIN_CODE);
        for index in 0..self.pdf_marks.link_stack.len() {
            if self.pdf_marks.link_stack[index].nesting_level != level {
                continue;
            }
            // `append_link`: copy the source push-time node, run
            // `set_rect_dimens` on that copy, then create a new object.
            let snapshot = self.pdf_marks.link_stack[index].snapshot;
            let rect = self.set_rect_dimens(
                parent_box,
                left_edge,
                base_line,
                snapshot.words[0],
                snapshot.words[1],
                snapshot.words[2],
                margin,
                &Cursor {
                    h: left_edge,
                    v: base_line,
                },
                page_height,
            )?;
            let appended = self.pdf_marks.appended.len();
            let geometry = PdfMarkGeometry::from_rect(rect);
            self.pdf_marks.appended.push(geometry);
            let object = self.state.pdf_objects.reserve(PdfObjectKind::Other);
            let link = self.pdf_marks.link_stack[index].link.clone();
            self.pdf_marks.links.push(PageLink {
                object,
                attr: link.attr.clone(),
                action: link.action.clone(),
                node: MarkNodeRef::Appended(appended),
            });
            let stack = &mut self.pdf_marks.link_stack[index];
            stack.reference = Some(MarkNodeRef::Appended(appended));
            stack.reference_page = generation;
        }
        Ok(())
    }

    /// `do_annot` (`pdftex.web:36464-36476`).
    #[allow(clippy::too_many_arguments)]
    fn do_annot(
        &mut self,
        id: NodeId,
        data: TokenList,
        cursor: &Cursor,
        parent_box: &BoxNode,
        anchor: MarkAnchor,
    ) -> Result<(), ShipoutError> {
        if !self.pdf_shipping_page {
            return Err(ShipoutError::PdfError {
                primitive: "ext4",
                message: "annotations cannot be inside an XForm",
            });
        }
        if self.doing_leaders {
            return Ok(());
        }
        let (slot, object, geometry) = self.mark_node_visit_slot(id)?;
        let object = if self.state.pdf_objects.is_scheduled(object) {
            self.state.pdf_objects.reserve(PdfObjectKind::Other)
        } else {
            object
        };
        self.state.pdf_objects.mark_scheduled(object);
        self.state.pdf_objects.mark_annot(object);
        let rect = self.set_rect_dimens(
            parent_box,
            anchor.left_edge,
            anchor.y,
            geometry.words[0],
            geometry.words[1],
            geometry.words[2],
            0,
            cursor,
            self.pdf_graphics_page_height(),
        )?;
        self.set_mark_slot_fields(slot, object, PdfMarkGeometry::from_rect(rect))?;
        self.pdf_marks.annots.push(PageAnnot {
            object,
            data,
            node: slot,
        });
        Ok(())
    }

    /// `do_link` (`pdftex.web:36522-36537`).
    #[allow(clippy::too_many_arguments)]
    fn do_link(
        &mut self,
        id: NodeId,
        attr: Option<TokenList>,
        action: PdfAction,
        level: i32,
        cursor: &Cursor,
        parent_box: &BoxNode,
        anchor: MarkAnchor,
    ) -> Result<(), ShipoutError> {
        if !self.pdf_shipping_page {
            return Err(ShipoutError::PdfError {
                primitive: "ext4",
                message: "link annotations cannot be inside an XForm",
            });
        }
        let (slot, mut object, geometry) = self.mark_node_visit_slot(id)?;
        if self.state.pdf_objects.is_scheduled(object) {
            object = self.state.pdf_objects.reserve(PdfObjectKind::Other);
        }
        if self.pdf_marks.link_stack.len() >= 10 {
            return Err(ShipoutError::LinkStackOverflow(10));
        }
        self.state.pdf_objects.mark_scheduled(object);
        self.state.pdf_objects.mark_annot(object);
        // `push_link_level` copies the node *before* `set_rect_dimens`
        // mutates it, so a later leader replica snapshots the previous
        // rectangle as its dimensions.
        let snapshot = geometry;
        let link = PdfLinkData {
            object,
            width: snapshot.words[0],
            height: snapshot.words[1],
            depth: snapshot.words[2],
            attr: attr.clone(),
            action: action.clone(),
        };
        let margin = self.eqtb.dimen_par(PDF_LINK_MARGIN_CODE);
        let rect = self.set_rect_dimens(
            parent_box,
            anchor.left_edge,
            anchor.y,
            snapshot.words[0],
            snapshot.words[1],
            snapshot.words[2],
            margin,
            cursor,
            self.pdf_graphics_page_height(),
        )?;
        self.set_mark_slot_fields(slot, object, PdfMarkGeometry::from_rect(rect))?;
        let generation = self.pdf_marks.generation;
        self.pdf_marks.link_stack.push(LinkLevel {
            nesting_level: level,
            link,
            snapshot,
            reference: Some(slot),
            reference_page: generation,
        });
        self.pdf_marks.links.push(PageLink {
            object,
            attr,
            action,
            node: slot,
        });
        Ok(())
    }

    /// `end_link` (`pdftex.web:36539-36561`).
    fn end_link(
        &mut self,
        level: i32,
        cursor: &Cursor,
        _page_height: i32,
    ) -> Result<(), ShipoutError> {
        let Some(entry) = self.pdf_marks.link_stack.pop() else {
            return Err(ShipoutError::PdfError {
                primitive: "ext4",
                message: "pdf_link_stack empty, \\pdfendlink used without \\pdfstartlink?",
            });
        };
        if entry.nesting_level != level {
            self.pdf_warning_web(
                "",
                b"\\pdfendlink ended up in different nesting level than \\pdfstartlink",
                true,
                true,
            );
        }
        // The running test is on the push-time copy (`link_node`), not on
        // the live node that `set_rect_dimens` already rewrote.
        if entry.snapshot.is_running() && entry.reference_page == self.pdf_marks.generation {
            if let Some(node) = entry.reference {
                let margin = self.eqtb.dimen_par(PDF_LINK_MARGIN_CODE);
                if self.pdf_graphics.matrix_used() {
                    let target = Self::mark_dimension(cursor.h + margin as i64)?;
                    let (llx, lly, urx, ury) = self.pdf_graphics.recalculate_rect(target);
                    let page_height = self.pdf_graphics_page_height();
                    let geometry = PdfMarkGeometry {
                        words: [
                            llx.wrapping_sub(margin),
                            page_height.wrapping_sub(ury).wrapping_sub(margin),
                            urx.wrapping_add(margin),
                            page_height.wrapping_sub(lly).wrapping_add(margin),
                        ],
                    };
                    self.set_mark_geometry(node, geometry);
                } else {
                    let right = Self::mark_dimension(cursor.h + margin as i64)?;
                    self.set_mark_right(node, right);
                }
            }
        }
        Ok(())
    }

    /// `do_dest` (`pdftex.web:36704-36758`).
    #[allow(clippy::too_many_arguments)]
    fn do_dest(
        &mut self,
        id: PdfDestId,
        dest_type: PdfDestType,
        zoom: Option<i32>,
        width: i32,
        height: i32,
        depth: i32,
        cursor: &Cursor,
        parent_box: &BoxNode,
        anchor: MarkAnchor,
        page_height: i32,
    ) -> Result<(), ShipoutError> {
        if !self.pdf_shipping_page {
            return Err(ShipoutError::PdfError {
                primitive: "ext4",
                message: "destinations cannot be inside an XForm",
            });
        }
        if self.doing_leaders {
            return Ok(());
        }
        let object = match &id {
            PdfDestId::Num(number) => self.state.pdf_objects.get_or_create_num_dest(*number),
            PdfDestId::Name(tokens) => {
                let name = self.tokens_to_string(tokens);
                self.state.pdf_objects.get_or_create_named_dest(name)
            }
        };
        if self.state.pdf_objects.is_defined(object) {
            self.warn_dest_dup(&id, "has been already used, duplicate ignored");
            return Ok(());
        }
        self.state.pdf_objects.mark_defined(object);
        let rect = self.dest_rect(
            dest_type,
            width,
            height,
            depth,
            parent_box,
            anchor,
            cursor,
            page_height,
        )?;
        self.pdf_marks.dests.push(PageDest {
            object,
            dest_type,
            zoom,
            rect,
        });
        Ok(())
    }

    fn pdf_graphics_page_height(&self) -> i32 {
        // `GraphicsState::begin_page` records the media height; content
        // traversal uses the same value.
        self.pdf_graphics.page_height_value()
    }

    /// `<Check for non-existing pages>` and
    /// `<Check for non-existing destinations>` (`pdftex.web:20013-20058`).
    /// Forward page references that never became pages warn and stay free;
    /// unresolved destination objects are replaced by `[first-page /Fit]`,
    /// exactly as `pdf_fix_dest`.
    pub(crate) fn fix_missing_pdf_marks(&mut self, first_page: PdfObjId) {
        let mut pages: Vec<(i32, PdfObjId, bool)> = self
            .state
            .pdf_objects
            .objects_of_kind(PdfObjectKind::Page)
            .into_iter()
            .filter_map(|(id, ident, defined)| match ident {
                Some(crate::pdf::object::PdfObjIdentifier::Num(n)) => Some((*n, id, defined)),
                _ => None,
            })
            .collect();
        // `head_tab[obj_type_page]` is sorted by descending page number.
        pages.sort_by(|a, b| b.0.cmp(&a.0));
        for (number, _, defined) in pages {
            if !defined {
                let mut message = b"Page ".to_vec();
                message.extend_from_slice(number.to_string().as_bytes());
                message.extend_from_slice(b" has been referenced but does not exist!");
                self.pdf_warning_web("dest", &message, true, false);
                self.print_ln();
                self.print_ln();
            }
        }

        // `head_tab[obj_type_dest]` is a prepend list: reverse creation order.
        let mut dests: Vec<(PdfObjId, Option<crate::pdf::object::PdfObjIdentifier>, bool)> = self
            .state
            .pdf_objects
            .objects_of_kind(PdfObjectKind::Dest)
            .into_iter()
            .map(|(id, ident, defined)| (id, ident.cloned(), defined))
            .collect();
        dests.sort_by(|a, b| b.0.cmp(&a.0));
        for (id, ident, defined) in dests {
            if defined {
                continue;
            }
            let mut message = match ident {
                Some(crate::pdf::object::PdfObjIdentifier::Name(name)) => {
                    let mut out = b"name{".to_vec();
                    out.extend_from_slice(&name);
                    out.push(b'}');
                    out
                }
                Some(crate::pdf::object::PdfObjIdentifier::Num(number)) => {
                    format!("num{number}").into_bytes()
                }
                None => b"num0".to_vec(),
            };
            message.extend_from_slice(
                b" has been referenced but does not exist, replaced by a fixed one",
            );
            self.pdf_warning_web("dest", &message, true, false);
            self.print_ln();
            self.print_ln();
            let body = format!("[{} 0 R /Fit]", first_page.0).into_bytes();
            self.state.pdf_objects.put_level(id, body, 1);
            self.state.pdf_objects.mark_defined(id);
        }
    }

    /// `<Write out pending PDF marks>` (`pdftex.web:19586-19605`): general
    /// annotations, then link annotations, then destination objects.  This
    /// runs after the Page/Pages allocation and before the resources
    /// dictionary; expanded token lists are rendered here.
    fn finalize_page_marks(
        &mut self,
        page: PdfObjId,
        page_height: i32,
    ) -> Result<(Vec<PdfObjId>, Vec<(PdfObjId, Vec<u8>)>), ShipoutError> {
        let annots = std::mem::take(&mut self.pdf_marks.annots);
        let links = std::mem::take(&mut self.pdf_marks.links);
        let dests = std::mem::take(&mut self.pdf_marks.dests);
        let mut refs = Vec::with_capacity(annots.len() + links.len());
        let mut bodies = Vec::with_capacity(annots.len() + links.len() + dests.len());
        let config = *self.pdf_doc.as_ref().expect("initialized").config();

        for annot in annots {
            let data = self.tokens_to_string(&annot.data);
            let rect = self.mark_geometry(annot.node)?.rect();
            let mut body = b"<<\n/Type /Annot\n".to_vec();
            if !data.is_empty() {
                body.extend_from_slice(&data);
                body.push(b'\n');
            }
            Self::push_rect(&mut body, rect, page_height, &config);
            body.extend_from_slice(b">>");
            bodies.push((annot.object, body));
            refs.push(annot.object);
        }

        for link in links {
            // `<Write out PDF link annotations>` reads the live node through
            // `obj_annot_ptr` here, i.e. after all leader replicas have
            // mutated it.
            let rect = self.mark_geometry(link.node)?.rect();
            let mut body = b"<<\n/Type /Annot\n".to_vec();
            let user_action = matches!(link.action.kind, PdfActionKind::User { .. });
            if !user_action {
                body.extend_from_slice(b"/Subtype /Link\n");
            }
            if let Some(attr) = &link.attr {
                let attr = self.tokens_to_string(attr);
                if !attr.is_empty() {
                    body.extend_from_slice(&attr);
                    body.push(b'\n');
                }
            }
            Self::push_rect(&mut body, rect, page_height, &config);
            let action = self.write_action(&link.action)?;
            if user_action {
                if !action.is_empty() {
                    body.extend_from_slice(&action);
                    if !action.ends_with(b"\n") {
                        body.push(b'\n');
                    }
                }
            } else {
                body.extend_from_slice(b"/A ");
                body.extend_from_slice(&action);
                if !action.ends_with(b"\n") {
                    body.push(b'\n');
                }
            }
            body.extend_from_slice(b">>");
            bodies.push((link.object, body));
            refs.push(link.object);
        }

        for dest in dests {
            let body = self.dest_object_body(&dest, page, page_height, &config);
            bodies.push((dest.object, body));
        }
        self.pdf_marks.clear_page_whatsits();
        Ok((refs, bodies))
    }

    fn push_mag_bp(out: &mut Vec<u8>, value: i32, config: &PdfConfig) {
        out.extend_from_slice(format_mag_bp(value, config.mag, config.decimal_digits).as_bytes());
    }

    /// `pdf_rectangle` (`pdftex.web:16406-16414`).
    fn push_rect(out: &mut Vec<u8>, rect: PdfRect, page_height: i32, config: &PdfConfig) {
        out.extend_from_slice(b"/Rect [");
        Self::push_mag_bp(out, rect.left, config);
        out.push(b' ');
        Self::push_mag_bp(out, page_height.wrapping_sub(rect.bottom), config);
        out.push(b' ');
        Self::push_mag_bp(out, rect.right, config);
        out.push(b' ');
        Self::push_mag_bp(out, page_height.wrapping_sub(rect.top), config);
        out.extend_from_slice(b"]\n");
    }

    fn push_rect_spec(out: &mut Vec<u8>, rect: PdfRect, page_height: i32, config: &PdfConfig) {
        Self::push_mag_bp(out, rect.left, config);
        out.push(b' ');
        Self::push_mag_bp(out, page_height.wrapping_sub(rect.bottom), config);
        out.push(b' ');
        Self::push_mag_bp(out, rect.right, config);
        out.push(b' ');
        Self::push_mag_bp(out, page_height.wrapping_sub(rect.top), config);
    }

    /// `<Write out PDF mark destinations@>` (`pdftex.web:19638-19700`).
    fn dest_object_body(
        &self,
        dest: &PageDest,
        page: PdfObjId,
        page_height: i32,
        config: &PdfConfig,
    ) -> Vec<u8> {
        let named = self
            .state
            .pdf_objects
            .objects_of_kind(PdfObjectKind::Dest)
            .into_iter()
            .find(|(id, _, _)| *id == dest.object)
            .and_then(|(_, ident, _)| ident)
            .is_some_and(|ident| matches!(ident, crate::pdf::object::PdfObjIdentifier::Name(_)));
        let mut out = if named {
            b"<<\n/D [".to_vec()
        } else {
            b"[".to_vec()
        };
        out.extend_from_slice(format!("{} 0 R ", page.0).as_bytes());
        match dest.dest_type {
            PdfDestType::Xyz => {
                out.extend_from_slice(b"/XYZ ");
                Self::push_mag_bp(&mut out, dest.rect.left, config);
                out.push(b' ');
                Self::push_mag_bp(&mut out, page_height.wrapping_sub(dest.rect.top), config);
                out.push(b' ');
                match dest.zoom {
                    None => out.extend_from_slice(b"null"),
                    Some(zoom) => {
                        // Pascal `div`/`mod`: truncation toward zero.
                        out.extend_from_slice(
                            format!("{}.{}", zoom / 1000, zoom % 1000).as_bytes(),
                        );
                    }
                }
            }
            PdfDestType::Fit => out.extend_from_slice(b"/Fit"),
            PdfDestType::FitH => {
                out.extend_from_slice(b"/FitH ");
                Self::push_mag_bp(&mut out, page_height.wrapping_sub(dest.rect.top), config);
            }
            PdfDestType::FitV => {
                out.extend_from_slice(b"/FitV ");
                Self::push_mag_bp(&mut out, dest.rect.left, config);
            }
            PdfDestType::FitB => out.extend_from_slice(b"/FitB"),
            PdfDestType::FitBH => {
                out.extend_from_slice(b"/FitBH ");
                Self::push_mag_bp(&mut out, page_height.wrapping_sub(dest.rect.top), config);
            }
            PdfDestType::FitBV => {
                out.extend_from_slice(b"/FitBV ");
                Self::push_mag_bp(&mut out, dest.rect.left, config);
            }
            PdfDestType::FitR => {
                out.extend_from_slice(b"/FitR ");
                Self::push_rect_spec(&mut out, dest.rect, page_height, config);
            }
        }
        if named {
            out.extend_from_slice(b"]\n>>");
        } else {
            out.extend_from_slice(b"]");
        }
        out
    }

    /// `write_action` (`pdftex.web:36290-36431`).  Token lists are rendered
    /// here, at the mark write point, with the live escape/printer state.
    pub(crate) fn write_action(&mut self, action: &PdfAction) -> Result<Vec<u8>, ShipoutError> {
        let mut out = Vec::new();
        if let PdfActionKind::User { tokens } = &action.kind {
            let data = self.tokens_to_string(tokens);
            if !data.is_empty() {
                out.extend_from_slice(&data);
                out.push(b'\n');
            }
            return Ok(out);
        }
        out.extend_from_slice(b"<< ");
        if let Some(file) = &action.file {
            let file = self.tokens_to_string(file);
            out.extend_from_slice(b"/F ");
            crate::pdf::link::push_pdf_string(&mut out, &file);
            out.push(b' ');
            if action.new_window > 0 {
                out.extend_from_slice(if action.new_window == 1 {
                    b"/NewWindow true "
                } else {
                    b"/NewWindow false "
                });
            }
        }
        match &action.kind {
            PdfActionKind::Page { page, tokens } => {
                if action.file.is_none() {
                    let object = self.state.pdf_objects.get_or_create_page(*page);
                    out.extend_from_slice(format!("/S /GoTo /D [{} 0 R ", object.0).as_bytes());
                } else {
                    out.extend_from_slice(format!("/S /GoToR /D [{} ", page - 1).as_bytes());
                }
                let tokens = self.tokens_to_string(tokens);
                out.extend_from_slice(&tokens);
                out.extend_from_slice(b"]");
            }
            PdfActionKind::Goto { named, num } => {
                let d = if action.file.is_none() {
                    out.extend_from_slice(b"/S /GoTo ");
                    match named {
                        None => Some(
                            self.state
                                .pdf_objects
                                .get_or_create_num_dest(num.unwrap_or(0)),
                        ),
                        Some(_) => None,
                    }
                } else {
                    out.extend_from_slice(b"/S /GoToR ");
                    None
                };
                if let Some(named) = named {
                    let name = self.tokens_to_string(named);
                    // Even a remote/named action creates the local
                    // destination object for a local GoTo (`get_obj` is
                    // called before the named branch).  Above, `d` is None
                    // for named; create it now for the local case.
                    if action.file.is_none() {
                        self.state
                            .pdf_objects
                            .get_or_create_named_dest(name.clone());
                    }
                    out.extend_from_slice(b"/D ");
                    crate::pdf::link::push_pdf_string(&mut out, &name);
                } else if action.file.is_none() {
                    out.extend_from_slice(format!("/D {} 0 R", d.expect("created").0).as_bytes());
                } else {
                    return Err(ShipoutError::PdfError {
                        primitive: "ext4",
                        message: "`goto' option cannot be used with both `file' and `num'",
                    });
                }
            }
            PdfActionKind::Thread { named, num } => {
                let named_bytes = named.as_ref().map(|name| self.tokens_to_string(name));
                let d = if action.file.is_none() {
                    out.extend_from_slice(b"/S /Thread ");
                    Some(match &named_bytes {
                        Some(name) => self
                            .state
                            .pdf_objects
                            .get_or_create_thread(Some(name.clone()), None),
                        None => self.state.pdf_objects.get_or_create_thread(None, *num),
                    })
                } else {
                    out.extend_from_slice(b"/S /Thread ");
                    None
                };
                if let Some(name) = &named_bytes {
                    out.extend_from_slice(b"/D ");
                    crate::pdf::link::push_pdf_string(&mut out, name);
                } else if action.file.is_none() {
                    out.extend_from_slice(format!("/D {} 0 R", d.expect("created").0).as_bytes());
                } else {
                    out.extend_from_slice(format!("/D {}", num.unwrap_or(0)).as_bytes());
                }
            }
            PdfActionKind::User { .. } => unreachable!("handled above"),
        }
        out.extend_from_slice(b" >>\n");
        Ok(out)
    }
}

/// `round_glue`'s cumulative per-list update (`pdftex.web:18775-18877`).
fn effective_glue(
    spec: &GlueSpec,
    g_sign: u8,
    g_order: u8,
    glue_set: f64,
    cur_glue: &mut f64,
    cur_g: &mut i32,
) -> i64 {
    let old = *cur_g;
    if g_sign == crate::nodes::STRETCHING && spec.stretch_order == g_order {
        *cur_glue += spec.stretch as f64;
        *cur_g = content::zround(content::vet_glue(glue_set * *cur_glue));
    } else if g_sign == crate::nodes::SHRINKING && spec.shrink_order == g_order {
        *cur_glue -= spec.shrink as f64;
        *cur_g = content::zround(content::vet_glue(glue_set * *cur_glue));
    }
    spec.width as i64 - old as i64 + *cur_g as i64
}

fn node_name(nodes: &crate::nodes::NodeArena, id: NodeId) -> &'static str {
    match nodes.get(id) {
        Some(Node::Char { .. }) => "character",
        Some(Node::HList(_)) => "hlist",
        Some(Node::VList(_)) => "vlist",
        Some(Node::Rule { .. }) => "rule",
        Some(Node::Ins { .. }) => "insertion",
        Some(Node::Mark { .. }) => "mark",
        Some(Node::Adjust(_)) => "adjust",
        Some(Node::Ligature { .. }) => "ligature",
        Some(Node::Disc { .. }) => "discretionary",
        Some(Node::Whatsit(_)) => "whatsit",
        Some(Node::Math { .. }) => "math",
        Some(Node::Noad(_)) => "noad",
        Some(Node::Style { .. }) => "style",
        Some(Node::Choice { .. }) => "choice",
        Some(Node::Glue { .. }) => "glue",
        Some(Node::Kern { .. }) => "kern",
        Some(Node::MarginKern { .. }) => "margin kern",
        Some(Node::Penalty { .. }) => "penalty",
        Some(Node::Unset(_)) => "unset",
        Some(Node::Span { .. }) => "span",
        None => "missing node",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cumulative_glue_uses_rounded_deltas_not_per_node_rounding() {
        // Four 1.111pt stretch steps at glue_set ~ 0.225: each individual
        // rounding differs from the rounded cumulative position.
        let spec = GlueSpec {
            width: 0,
            stretch: 72_877, // 1.111pt in sp
            shrink: 0,
            stretch_order: 1,
            shrink_order: 0,
            shared_zero: false,
        };
        let mut glue = 0.0;
        let mut cur_g = 0;
        let mut positions = Vec::new();
        let mut x = 0i64;
        for _ in 0..4 {
            x += effective_glue(
                &spec,
                crate::nodes::STRETCHING,
                1,
                0.225,
                &mut glue,
                &mut cur_g,
            );
            positions.push(x);
        }
        // Rounded cumulative totals, not round(0.225*72877) per node.
        assert_eq!(cur_g, 65_589);
        assert_eq!(positions, vec![16_397, 32_795, 49_192, 65_589]);
    }

    #[test]
    fn negative_ties_go_away_from_zero_in_glue() {
        assert_eq!(content::zround(-0.5), -1);
        assert_eq!(content::zround(-1.5), -2);
        assert_eq!(content::zround(-2.5), -3);
    }

    #[test]
    fn a_huge_form_rejection_flushes_its_owned_box_once_and_retires_the_definition() {
        let mut vm = crate::Vm::new(crate::cmd::BATCH_MODE, true).unwrap();
        vm.assign_int_par(PDF_OUTPUT_CODE, 1, true);
        vm.assign_dimen_par(H_OFFSET_CODE, 1000 * 65536, true);
        vm.start_pdf_output().expect("start PDF output");
        let child = vm.nodes.alloc(Node::Rule {
            width: 7 * 65536,
            height: 8 * 65536,
            depth: 0,
        });
        let mut body = BoxNode::empty(16000 * 65536);
        body.height = 8 * 65536;
        body.list = Some(child);
        let box_node = vm.nodes.alloc(Node::HList(body));
        let form = vm.state.pdf_objects.reserve_form();
        assert!(vm.state.pdf_objects.set_form_def(
            form,
            crate::pdf::object::FormDef {
                width: 16000 * 65536,
                height: 8 * 65536,
                depth: 0,
                box_node,
                attr: None,
                resources: None,
            }
        ));
        let live_before = vm.nodes.live_count();
        let outcome = vm.write_form_object(form).unwrap();
        assert_eq!(
            outcome,
            FormWriteOutcome::Rejected {
                reason: RejectReason::HugePage
            }
        );
        assert!(vm.state.pdf_objects.form_is_rejected(form));
        assert!(
            vm.state
                .pdf_objects
                .form_def(form.number() as i32)
                .is_none()
        );
        assert!(!vm.state.pdf_objects.form_is_written(form));
        assert_eq!(vm.state.pdf_objects.form_info(form), Some(1));
        assert_eq!(vm.nodes.live_count(), live_before - 2);
        assert!(vm.nodes.get(box_node).is_none());
        assert!(vm.nodes.get(child).is_none());
        // A second queued reference observes the retired definition and does
        // not flush freed/reused arena slots again.
        assert_eq!(
            vm.write_form_object(form).unwrap(),
            FormWriteOutcome::Rejected {
                reason: RejectReason::HugePage
            }
        );
        assert_eq!(vm.nodes.live_count(), live_before - 2);
    }

    #[test]
    fn a_corrupt_self_referencing_form_is_a_typed_error_not_unbounded_recursion() {
        // Legal TeX cannot create this: \pdfrefxform only accepts an already
        // defined form.  A corrupted internal/format graph must still not
        // recurse forever; the source has no guard and would overflow.
        let mut vm = crate::Vm::new(crate::cmd::BATCH_MODE, true).unwrap();
        vm.assign_int_par(PDF_OUTPUT_CODE, 1, true);
        vm.start_pdf_output().expect("start PDF output");
        let form = vm.state.pdf_objects.reserve_form();
        let reference = vm
            .nodes
            .alloc(Node::Whatsit(Whatsit::Pdf(PdfWhatsit::RefXform {
                object: form,
                width: 10,
                height: 10,
                depth: 0,
            })));
        let mut body = BoxNode::empty(0);
        body.width = 10;
        body.height = 10;
        body.depth = 0;
        body.list = Some(reference);
        let box_node = vm.nodes.alloc(Node::HList(body));
        assert!(vm.state.pdf_objects.set_form_def(
            form,
            crate::pdf::object::FormDef {
                width: 10,
                height: 10,
                depth: 0,
                box_node,
                attr: None,
                resources: None,
            }
        ));
        let error = vm.write_form_object(form).unwrap_err();
        match error {
            ShipoutError::PdfError { primitive, message } => {
                assert_eq!(primitive, "ext1");
                assert_eq!(message, "form XObject cycle detected");
            }
            other => panic!("unexpected form cycle error: {other:?}"),
        }
        assert!(vm.state.pdf_objects.form_is_written(form) == false);
    }

    #[test]
    fn fast_shipout_font_cache_bitmap_and_content_arithmetic_match_reference() {
        // 1. Exhaustive boundary parity for single-division `divide_scaled`
        //    against the reference base-10 long-division loop.
        fn reference_divide_scaled(s: i32, m: i32, dd: u32) -> (i32, i32) {
            let sign = if s < 0 { -1i64 } else { 1i64 };
            let s_abs = (s as i64).abs();
            let m64 = m as i64;
            let mut q = s_abs / m64;
            let mut r = s_abs % m64;
            for _ in 0..dd {
                q = 10 * q + (10 * r) / m64;
                r = (10 * r) % m64;
            }
            if 2 * r >= m64 {
                q += 1;
                r -= m64;
            }
            let ten_pow = 10i64.pow(dd);
            let scaled_out = sign * (s_abs - r / ten_pow);
            ((sign * q) as i32, scaled_out as i32)
        }

        let dividends = [
            0,
            1,
            -1,
            2,
            -2,
            65_536,
            -65_536,
            491_520,
            -491_520,
            655_360,
            -655_360,
            6_578_176,
            -6_578_176,
            21_474_836,
            -21_474_836,
            i32::MAX,
            i32::MIN,
            i32::MIN + 1,
        ];
        let divisors = [1, 2, 3, 7, 1000, 655_360, 652_897, content::ONE_HUNDRED_BP, i32::MAX];
        for dd in 0..=9u32 {
            for &s in &dividends {
                for &m in &divisors {
                    assert_eq!(
                        content::divide_scaled(s, m, dd),
                        reference_divide_scaled(s, m, dd),
                        "divide_scaled mismatch for s={s} m={m} dd={dd}"
                    );
                }
            }
        }

        // 2. Zero-allocation `ContentBuilder::print_char` octal escaping matches
        //    `format!("\\{c:03o}")` for all 256 bytes, and `format_real` matches
        //    decimal edge cases.
        let mut cb = ContentBuilder::new(4, 6_553_600);
        for c in 0u8..=255 {
            cb.print_char(c);
        }
        let mut expected = Vec::new();
        for c in 0u8..=255 {
            if c <= 32 || c == 92 || c == 40 || c == 41 || c > 127 {
                expected.extend_from_slice(format!("\\{c:03o}").as_bytes());
            } else {
                expected.push(c);
            }
        }
        assert_eq!(cb.into_bytes(), expected);
        assert_eq!(content::format_real(0, 4), "0");
        assert_eq!(content::format_real(-50, 4), "-0.005");
        assert_eq!(content::format_real(12_340, 4), "1.234");
        assert_eq!(content::format_real(i32::MIN, 0), "-2147483648");

        // 3. `CharBitmap` reproduces `BTreeSet<u8>` across all 4 u64 words.
        let mut bitmap = crate::pdf::CharBitmap::default();
        let mut expected_set = std::collections::BTreeSet::new();
        for c in [0u8, 1, 31, 63, 64, 65, 127, 128, 191, 192, 254, 255] {
            bitmap.insert(c);
            expected_set.insert(c);
        }
        assert_eq!(bitmap.to_btree_set(), expected_set);

        // 4. Per-shipout `ResolvedShipoutFont` cache (`Real` + `SimpleVf`),
        //    `FontCache::faces_by_slot`, and `VfStore::real_names` keep
        //    distinct `FontId`s (even when sharing one TFM name at different
        //    sizes) separate across multiple pages and record every painted
        //    glyph in `CharBitmap`.
        let mut vm = crate::Vm::new(crate::cmd::BATCH_MODE, true).unwrap();
        vm.init_primitives();
        vm.history = crate::cmd::SPOTLESS;
        vm.selector = crate::NO_PRINT;
        vm.job_name = "shipout-fast-reg".to_string();
        vm.eqtb.set_code(CodeKind::Cat, b'{', 1);
        vm.eqtb.set_code(CodeKind::Cat, b'}', 2);
        vm.assign_int_par(PDF_OUTPUT_CODE, 1, true);
        vm.assign_int_par(PDF_COMPRESS_LEVEL_CODE, 0, true);
        vm.assign_int_par(PDF_OBJCOMPRESSLEVEL_CODE, 0, true);
        let has_ptmr7t = vm
            .host
            .find_file_io("ptmr7t.vf", pdflatex_rs_kpse::Format::Vf)
            .is_some();
        let src: &[u8] = if has_ptmr7t {
            b"\\font\\a=cmr10 at 10pt\n\
            \\font\\b=cmr10 at 20pt\n\
            \\font\\va=ptmr7t at 10pt\n\
            \\font\\vb=ptmr7t at 14pt\n\
            \\shipout\\vbox{\\hbox{\\a !Hello World \\b Big \\a Again \\va abcde \\vb fghij}}\n\
            \\shipout\\vbox{\\hbox{\\b Second \\a Page~ \\va klmno \\vb pqrst}}\n\
            \\end\n"
        } else {
            b"\\font\\a=cmr10 at 10pt\n\
            \\font\\b=cmr10 at 20pt\n\
            \\shipout\\vbox{\\hbox{\\a !Hello World \\b Big \\a Again}}\n\
            \\shipout\\vbox{\\hbox{\\b Second \\a Page~}}\n\
            \\end\n"
        };
        let f = crate::FileData {
            name: "shipout-fast-reg".to_string(),
            display: "shipout-fast-reg.tex".to_string(),
            lines: src.split(|&b| b == b'\n').map(|l| l.to_vec()).collect(),
            next: 0,
        };
        vm.files.push(f);
        vm.begin_file_reading(0);
        vm.cur_input_mut().state = crate::LexState::NewLine;
        let first_line = vm.files[0].lines[0].clone();
        vm.files[0].next = 1;
        vm.store_line(&first_line);
        vm.cur_input_mut().line = 1;
        vm.main_control();
        assert!(
            !vm.exit_failure(),
            "unexpected TeX failure: history={} fatal={} pdf_aborted={}",
            vm.history,
            vm.fatal,
            vm.pdf_aborted
        );
        assert_eq!(vm.total_pages, 2);
        let doc = vm.pdf_doc.take().expect("pdf_doc");
        let expected_canonicals = if has_ptmr7t { 2 } else { 1 };
        assert_eq!(
            doc.font_canonicals().len(),
            expected_canonicals,
            "shared TFM sizes must collapse to one canonical resource per TFM name"
        );
        assert!(vm.pdf_vf.is_known_real_name("cmr10"));
        let metadata = crate::pdf::meta::PdfMetaRender {
            info_custom: None,
            omit_info: true,
            omit_date: true,
            suppress_ptex: 0,
            ptex_underscore: false,
            creation_date: String::new(),
            catalog_toks: None,
            names_toks: None,
            openaction: None,
            outline: None,
            trailer_toks: None,
            trailer_id: None,
        };
        let map = vm.state.pdf.glyph_to_unicode.clone();
        let finished = doc
            .finish(
                &mut vm.state.pdf_objects,
                false,
                &map,
                None,
                metadata,
                &mut vm.pdf_font_cache,
                &vm.pdf_font_attrs,
                false,
            )
            .expect("finish pdf");
        let pdf_text = String::from_utf8_lossy(&finished.bytes);
        // Both sizes share one canonical `/F` resource yet emit distinct `Tf` sizes on both pages.
        let expected_10pt = if has_ptmr7t { 5 } else { 3 };
        assert_eq!(
            pdf_text.matches("9.9626 Tf").count(),
            expected_10pt,
            "expected 10pt Tf switches: {pdf_text}"
        );
        assert_eq!(
            pdf_text.matches("19.9253 Tf").count(),
            2,
            "expected 20pt Tf switches: {pdf_text}"
        );
        assert!(pdf_text.contains("(!Hello)"), "page 1 text missing");
        assert!(pdf_text.contains("(Second)"), "page 2 text missing");
        if has_ptmr7t {
            assert_eq!(
                pdf_text.matches("13.9477 Tf").count(),
                2,
                "expected 14pt VF local Tf switches: {pdf_text}"
            );
            assert!(pdf_text.contains("(abcde)"), "page 1 VF text missing: {pdf_text}");
            assert!(pdf_text.contains("(klmno)"), "page 2 VF text missing: {pdf_text}");
        }
        // `!` (33) on page 1 and `~` (126) on page 2 must both be marked in `CharBitmap`.
        assert!(
            pdf_text.contains("/FirstChar 33\n"),
            "FirstChar must reflect page 1 `!`"
        );
        assert!(
            pdf_text.contains("/LastChar 126\n"),
            "LastChar must reflect page 2 `~`"
        );
    }

    #[test]
    fn huge_font_free_rejected_shipout_freezes_pk_resolution_and_refuses_shell_snapshot() {
        let mut vm = crate::Vm::new(crate::cmd::BATCH_MODE, true).unwrap();
        vm.assign_int_par(PDF_OUTPUT_CODE, 1, true);
        vm.assign_int_par(PDF_PK_RESOLUTION_CODE, 600, true);
        vm.assign_dimen_par(H_OFFSET_CODE, 1000 * 65536, true);
        let child = vm.nodes.alloc(Node::Rule {
            width: 7 * 65536,
            height: 8 * 65536,
            depth: 0,
        });
        let mut body = BoxNode::empty(16000 * 65536);
        body.height = 8 * 65536;
        body.list = Some(child);
        let box_node = vm.nodes.alloc(Node::HList(body));
        let outcome = vm
            .ship_out_inner(&ShipoutBox::new(box_node), ShipoutSource::Explicit)
            .expect("huge page is recoverable rejection");
        assert_eq!(
            outcome,
            ShipoutOutcome::Rejected {
                reason: RejectReason::HugePage
            }
        );

        // Mutating \pdfpkresolution afterwards must neither overwrite the
        // frozen PK resolution nor allow pre-first-shipout shell snapshotting
        // to silently drop it.
        vm.assign_int_par(PDF_PK_RESOLUTION_CODE, 300, true);
        let doc = vm.pdf_doc.as_ref().expect("pdf_doc started");
        assert_eq!(doc.page_count(), 0);
        assert!(!doc.has_fonts());
        assert!(doc.digits_frozen());
        assert!(doc.page_settings_frozen());
        assert_eq!(doc.pk_resolution_or(300), 600);
        let err = doc
            .capture_shell_snapshot()
            .expect_err("frozen post-shipout shell must refuse pre-first-shipout capture");
        assert!(err.contains("page_settings_frozen=true"), "{err}");
        assert!(err.contains("pk_resolution=600"), "{err}");
    }

    #[test]
    fn immediate_form_before_page_freezes_mag_and_pk_resolution_after_prior_pdf_start() {
        let mut vm = crate::Vm::new(crate::cmd::BATCH_MODE, true).unwrap();
        vm.assign_int_par(PDF_OUTPUT_CODE, 1, true);
        vm.assign_int_par(PDF_DECIMAL_DIGITS_CODE, 3, true);
        // Simulate an earlier `\immediate\pdfobj` opening the PDF without
        // freezing shipout settings.
        vm.start_pdf_output().expect("start PDF output");
        assert!(!vm.pdf_doc.as_ref().unwrap().digits_frozen());
        assert!(!vm.pdf_doc.as_ref().unwrap().page_settings_frozen());

        vm.assign_int_par(PDF_DECIMAL_DIGITS_CODE, 2, true);
        vm.assign_int_par(MAG_CODE, 2000, true);
        vm.assign_int_par(PDF_PK_RESOLUTION_CODE, 600, true);
        vm.assign_int_par(PDF_COMPRESS_LEVEL_CODE, 9, true);
        let child = vm.nodes.alloc(Node::Rule {
            width: 5 * 65536,
            height: 5 * 65536,
            depth: 0,
        });
        let mut body = BoxNode::empty(5 * 65536);
        body.height = 5 * 65536;
        body.list = Some(child);
        let box_node = vm.nodes.alloc(Node::HList(body));
        let form = vm.state.pdf_objects.reserve_form();
        assert!(vm.state.pdf_objects.set_form_def(
            form,
            crate::pdf::object::FormDef {
                width: 5 * 65536,
                height: 5 * 65536,
                depth: 0,
                box_node,
                attr: None,
                resources: None,
            }
        ));
        vm.write_form_object_immediate(form.number() as i32)
            .expect("immediate form succeeds");
        {
            let doc = vm.pdf_doc.as_ref().unwrap();
            assert!(doc.digits_frozen());
            assert!(!doc.page_settings_frozen());
            assert_eq!(doc.config().decimal_digits, 2);
            assert_eq!(doc.config().mag, 2000);
            assert_eq!(doc.pk_resolution_or(300), 600);
            assert!(doc.capture_shell_snapshot().is_err());
        }

        // First page shipout freezes page compression without altering the
        // output digits, magnification, or PK resolution frozen by the form.
        vm.assign_int_par(PDF_DECIMAL_DIGITS_CODE, 4, true);
        vm.assign_int_par(PDF_PK_RESOLUTION_CODE, 300, true);
        vm.assign_int_par(PDF_COMPRESS_LEVEL_CODE, 0, true);
        vm.init_pdf_document().expect("init first page");
        let doc = vm.pdf_doc.as_ref().unwrap();
        assert!(doc.page_settings_frozen());
        assert_eq!(doc.config().compress_level, 0);
        assert_eq!(doc.config().decimal_digits, 2);
        assert_eq!(doc.config().mag, 2000);
        assert_eq!(doc.pk_resolution_or(72), 600);
    }
}
