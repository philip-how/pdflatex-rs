//! pdfTeX's non-backend expandable primitives and utilities.
//!
//! String conversions are implemented in `pdfutil`; this module registers
//! them, the random-number and timer commands, and `\pdfprimitive`.

use crate::RawFileObservation;
use crate::Vm;
use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::nodes::{MarginSide, Node};
use crate::registry::Registry;
use crate::token::*;

// `last_item` codes (`pdftex.web` §51).
pub const PDFTEX_VERSION_CODE: i32 = 6;
/// `pdf_last_obj_code` (`pdftex.web:9821`): read-only object number of the
/// most recently created/reused raw object.
pub const PDF_LAST_OBJ_CODE: i32 = 7;
/// `pdf_last_xform_code` (`pdftex.web:9822`): read-only `pdf_last_xform`.
pub const PDF_LAST_XFORM_CODE: i32 = 8;
/// `pdf_last_ximage_code` (`pdftex.web:9823`): read-only `pdf_last_ximage`.
pub const PDF_LAST_XIMAGE_CODE: i32 = 9;
/// `pdf_last_ximage_pages_code` (`pdftex.web:9824`).
pub const PDF_LAST_XIMAGE_PAGES_CODE: i32 = 10;
/// `pdf_last_ximage_colordepth_code` (`pdftex.web:9829`).
pub const PDF_LAST_XIMAGE_COLORDEPTH_CODE: i32 = 15;
/// `pdf_last_annot_code`/`pdf_last_link_code` (`pdftex.web:9825`, `:9833`):
/// the most recent annotation/start-link object number.
pub const PDF_LAST_ANNOT_CODE: i32 = 11;
pub const PDF_LAST_X_POS_CODE: i32 = 12;
pub const PDF_LAST_Y_POS_CODE: i32 = 13;
pub const PDF_RETVAL_CODE: i32 = 14;
pub const PDF_LAST_LINK_CODE: i32 = 19;
pub const ELAPSED_TIME_CODE: i32 = 16;
pub const PDF_SHELL_ESCAPE_CODE: i32 = 17;
pub const RANDOM_SEED_CODE: i32 = 18;

// `convert` codes (`pdftex.web` §50).
pub const PDFTEX_REVISION_CODE: i32 = 7;
pub const PDFTEX_BANNER_CODE: i32 = 8;
/// `left_margin_kern_code`/`right_margin_kern_code` (`pdftex.web:10822-10823`):
/// `pdftex_first_expand_code + 9/10`.
pub const LEFT_MARGIN_KERN_CODE: i32 = 16;
pub const RIGHT_MARGIN_KERN_CODE: i32 = 17;
/// `pdf_xform_name_code` (`pdftex.web:10819`): `pdftex_first_expand_code + 6`.
pub const PDF_XFORM_NAME_CODE: i32 = 13;
pub const PDF_ESCAPE_STRING_CODE: i32 = 14;
pub const PDF_ESCAPE_NAME_CODE: i32 = 15;
pub const PDF_STRCMP_CODE: i32 = 18;
/// `pdf_colorstack_init_code` (`pdftex.web:10825`).
pub const PDF_COLORSTACK_INIT_CODE: i32 = 19;
pub const PDF_ESCAPE_HEX_CODE: i32 = 20;
pub const PDF_UNESCAPE_HEX_CODE: i32 = 21;
/// `pdf_ximage_bbox_code` (`pdftex.web:10838`): convert code 25.
pub const PDF_XIMAGE_BBOX_CODE: i32 = 32;
pub const PDF_CREATION_DATE_CODE: i32 = 22;
pub const PDF_FILE_MOD_DATE_CODE: i32 = 23;
pub const PDF_FILE_SIZE_CODE: i32 = 24;
pub const PDF_MD5_SUM_CODE: i32 = 25;
pub const PDF_FILE_DUMP_CODE: i32 = 26;
/// `pdf_match_code` (`pdftex.web:10833`): `pdftex_first_expand_code + 20`.
pub const PDF_MATCH_CODE: i32 = 27;
/// `pdf_last_match_code` (`pdftex.web:10834`): `pdftex_first_expand_code + 21`.
pub const PDF_LAST_MATCH_CODE: i32 = 28;
pub const UNIFORM_DEVIATE_CODE: i32 = 29;
pub const NORMAL_DEVIATE_CODE: i32 = 30;

// `extension` codes (`pdftex.web` §51).
pub const PDF_LITERAL_NODE: i32 = 7; // pdftex_first_extension_code + 0
/// `pdf_obj_code` (`pdftex.web:33772`): `pdftex_first_extension_code + 2`.
pub const PDF_OBJ_CODE: i32 = 9;
/// `pdf_refobj_node` (`pdftex.web:33773`): `pdftex_first_extension_code + 3`.
pub const PDF_REFOBJ_NODE: i32 = 10;
/// `pdf_xform_code`/`pdf_refxform_node` (`pdftex.web:33774-33775`):
/// extension codes 11/12.
pub const PDF_XFORM_CODE: i32 = 11;
pub const PDF_REFXFORM_NODE: i32 = 12;
/// `pdf_ximage_code`/`pdf_refximage_node` (`pdftex.web:33776-33777`):
/// extension codes 13/14.
pub const PDF_XIMAGE_CODE: i32 = 13;
pub const PDF_REFXIMAGE_NODE: i32 = 14;
/// `pdf_annot_node`/`pdf_start_link_node`/`pdf_end_link_node`
/// (`pdftex.web:33778-33780`): extension codes 15/16/17.
pub const PDF_ANNOT_NODE: i32 = 15;
pub const PDF_START_LINK_NODE: i32 = 16;
pub const PDF_END_LINK_NODE: i32 = 17;
/// `pdf_dest_node` (`pdftex.web:33782`): extension code 19.
pub const PDF_DEST_NODE: i32 = 19;
/// `pdf_outline_code` (`pdftex.web:33781`): extension code 18.
pub const PDF_OUTLINE_CODE: i32 = 18;
/// `pdf_save_pos_node` (`pdftex.web:33786`): `pdftex_first_extension_code+16`.
pub const PDF_SAVE_POS_NODE: i32 = 23;
/// `pdf_map_file_code`/`pdf_map_line_code` (`pdftex.web:33790-33791`):
/// extension codes 29/30.
pub const PDF_MAP_FILE_CODE: i32 = 29;
pub const PDF_MAP_LINE_CODE: i32 = 30;
/// `pdf_info_code`/`pdf_catalog_code`/`pdf_names_code` (`pdftex.web:33787-33789`):
/// extension codes 24/25/26.
pub const PDF_INFO_CODE: i32 = 24;
pub const PDF_CATALOG_CODE: i32 = 25;
pub const PDF_NAMES_CODE: i32 = 26;
/// `pdf_trailer_code`/`pdf_trailer_id_code` (`pdftex.web:33793-33794`):
/// extension codes 31/32.
pub const PDF_TRAILER_CODE: i32 = 31;
pub const PDF_TRAILER_ID_CODE: i32 = 32;
pub const RESET_TIMER_CODE: i32 = 33;
/// `pdf_font_expand_code` (`pdftex.web:33796`): extension code
/// `pdftex_first_extension_code+27`.
pub const PDF_FONT_EXPAND_CODE: i32 = 34;
/// `pdf_font_attr_code` (`pdftex.web:33790`):
/// `pdftex_first_extension_code + 20`.
pub const PDF_FONT_ATTR_CODE: i32 = 27;
pub const SET_RANDOM_SEED_CODE: i32 = 35;
/// `pdf_glyph_to_unicode_code` (`pdftex.web` §51, 33802).
pub const PDF_GLYPH_TO_UNICODE_CODE: i32 = 39;
/// pdftex manual §partokenname (1.40.24).  The source defines the color
/// stack node at extension code 40, `\pdfsetmatrix` at 41, `\pdfsave` at 42
/// and `\pdfrestore` at 43; this engine follows those source numbers and
/// gives the non-pdfTeX e-TeX `\partokenname` the next free modifier.  The
/// numeric extension modifier is part of a primitive's serialized meaning;
/// preserve allocated values so dumped aliases keep their dispatch.
pub const PDF_COLORSTACK_NODE: i32 = 40;
pub const PDF_SETMATRIX_NODE: i32 = 41;
pub const PDF_SAVE_NODE: i32 = 42;
pub const PDF_RESTORE_NODE: i32 = 43;
/// `pdf_nobuiltin_tounicode_code` (`pdftex.web:33807`):
/// `pdftex_first_extension_code + 37` (44).  The pre-existing native
/// `\partokenname` already owns extension modifier 44.  pdfTeX's numeric
/// modifier is stored in primitive and let-alias meanings, so the existing
/// allocation must remain stable. `\pdfnobuiltintounicode` takes the next
/// free modifier. Old formats therefore keep their `\partokenname`
/// dispatch, while a fresh format registers the new primitive by name.
pub const PDF_NOBUILTIN_TOUNICODE_CODE: i32 = 45;
pub const PART_TOKEN_NAME_CODE: i32 = 44;

impl Vm {
    /// The permanent meaning of a primitive named like `cs` (`prim_lookup`).
    pub(crate) fn primitive_meaning(&self, cs: CsId) -> Option<(u16, i32)> {
        let name = self.cs_display_name(cs);
        self.eqtb.primitives.get(&name).copied()
    }

    /// The scanner-side form of the internalised `\pdfprimitive` marker:
    /// read the next token and replace `cur_cmd`/`cur_chr` by its primitive
    /// meaning (`pdftex.web` §51).
    pub(crate) fn resolve_primitive_token(&mut self) {
        let save = self.scanner_status;
        self.scanner_status = crate::NORMAL;
        self.get_next();
        self.scanner_status = save;
        if let Some((cmd, value)) = self.primitive_meaning(self.cur_cs) {
            self.cur_cmd = cmd;
            self.cur_chr = value;
            self.primitive_payload = Some(Payload::for_command(cmd, value));
        } else {
            self.cur_cmd = RELAX;
            self.cur_chr = 0;
        }
    }

    /// `@<Implement \\pdfprimitive@>` (`pdftex.web` §28).
    pub(crate) fn do_pdfprimitive(&mut self) {
        let save = self.scanner_status;
        self.scanner_status = crate::NORMAL;
        self.get_token();
        self.scanner_status = save;
        let Some((cmd, value)) = self.primitive_meaning(self.cur_cs) else {
            // An unknown name behaves like \relax (`pdftex.web` §51).
            return;
        };
        if cmd > MAX_COMMAND {
            self.cur_cmd = cmd;
            self.cur_chr = value;
            self.primitive_payload = Some(Payload::for_command(cmd, value));
            self.expand_reswitch();
        } else {
            // Push the token back and sneak the internal marker in front of
            // it, so scanner and main loop can substitute the primitive.
            self.back_input();
            self.back_list(vec![Token::cs(CsId(FROZEN_PRIMITIVE as u32))]);
        }
    }

    /// A pdfTeX `new_param_glue` inserted for `\leftskip`/`\rightskip`
    /// carries subtype `left_skip_code+1`/`right_skip_code+1`
    /// (`pdftex.web:11375`, `:11390`, `:25999`, `:25927`).
    fn is_skip_glue(&self, id: NodeId, skip_code: usize) -> bool {
        matches!(
            self.nodes.get(id),
            Some(Node::Glue { subtype, .. }) if *subtype == skip_code as u8 + 1
        )
    }

    /// `left_margin_kern_code`/`right_margin_kern_code` result selection
    /// (`pdftex.web:11371-11400`).  The query is read-only: it walks the box
    /// register's hlist but never changes links, nodes or register state.
    fn margin_kern_query(&self, list: Option<NodeId>, side: MarginSide) -> Option<i32> {
        let p = match side {
            MarginSide::Left => {
                let mut p = list;
                while let Some(id) = p {
                    if self.nodes.cp_skipable(Some(id)) || self.is_skip_glue(id, LEFT_SKIP_CODE) {
                        p = self.nodes.link(id);
                    } else {
                        break;
                    }
                }
                p
            }
            MarginSide::Right => {
                let q = list;
                let mut p = self.nodes.prev_rightmost(q, None);
                while let Some(id) = p {
                    if self.nodes.cp_skipable(Some(id)) || self.is_skip_glue(id, RIGHT_SKIP_CODE) {
                        p = self.nodes.prev_rightmost(q, Some(id));
                    } else {
                        break;
                    }
                }
                p
            }
        };
        match p.and_then(|id| self.nodes.get(id)) {
            Some(Node::MarginKern {
                width,
                side: node_side,
                ..
            }) if *node_side == side => Some(*width),
            _ => None,
        }
    }

    /// Scan the argument of a `convert` command and return its result bytes
    /// (`pdftex.web` §50 `conv_toks`).
    pub(crate) fn pdf_convert_bytes(&mut self, c: i32) -> Vec<u8> {
        use crate::pdfutil;
        match c {
            PDFTEX_REVISION_CODE => pdfutil::PDFTEX_REVISION.as_bytes().to_vec(),
            PDFTEX_BANNER_CODE => pdfutil::PDFTEX_BANNER.as_bytes().to_vec(),
            LEFT_MARGIN_KERN_CODE | RIGHT_MARGIN_KERN_CODE => {
                // `pdftex.web:11026-11030`: scan the box register and fail on
                // a void register or a non-hlist.  Printing then walks the
                // hlist (`:11371-11400`); `format_scaled` matches
                // `print_scaled`, while the no-margin branch is the literal
                // `0pt` printed by the source rather than `0.0pt`.
                self.scan_register_num();
                let register = self.cur_val.int() as u16;
                let Some(box_id) = self.eqtb.box_regs.get(register) else {
                    self.pdf_error_scan("marginkern", "a non-empty hbox expected");
                    return Vec::new();
                };
                let Some(Node::HList(boxed)) = self.nodes.get(box_id) else {
                    self.pdf_error_scan("marginkern", "a non-empty hbox expected");
                    return Vec::new();
                };
                let list = boxed.list;
                let side = if c == LEFT_MARGIN_KERN_CODE {
                    MarginSide::Left
                } else {
                    MarginSide::Right
                };
                match self.margin_kern_query(list, side) {
                    Some(width) => {
                        let mut bytes = crate::print::format_scaled(width);
                        bytes.extend_from_slice(b"pt");
                        bytes
                    }
                    None => b"0pt".to_vec(),
                }
            }
            PDF_XFORM_NAME_CODE => {
                // `pdf_xform_name_code` (`pdftex.web:11032`):
                // scan_int; pdf_check_obj(obj_type_xform, cur_val), then the
                // result is print_int(obj_info(cur_val)) = pdf_xform_count.
                // A recoverable huge rejection retires only the box definition;
                // source keeps the xform slot/counter and `\pdfxformname`
                // still succeeds, so use the persistent object identity rather
                // than `is_form`'s live-box test.
                self.scan_int();
                let id = self.cur_val.int();
                let object = crate::pdf::PdfObjId(id as u32);
                let number = self.state.pdf_objects.form_info(object).filter(|_| {
                    id > 0
                        && (self.state.pdf_objects.is_form(id)
                            || self.state.pdf_objects.form_is_rejected(object))
                });
                let Some(number) = number else {
                    self.pdf_error_scan("ext1", "cannot find referenced object");
                    return Vec::new();
                };
                self.cur_val = crate::scan::ScannedValue::Int(number);
                number.to_string().into_bytes()
            }
            PDF_ESCAPE_STRING_CODE => {
                let list = TokenList::new(self.scan_toks(false, true));
                let s = self.tokens_to_string(&list);
                pdfutil::escape_string(&s)
            }
            PDF_ESCAPE_NAME_CODE => {
                let list = TokenList::new(self.scan_toks(false, true));
                let s = self.tokens_to_string(&list);
                pdfutil::escape_name(&s)
            }
            PDF_ESCAPE_HEX_CODE => {
                let list = TokenList::new(self.scan_toks(false, true));
                let s = self.tokens_to_string(&list);
                pdfutil::escape_hex(&s)
            }
            PDF_UNESCAPE_HEX_CODE => {
                let list = TokenList::new(self.scan_toks(false, true));
                let s = self.tokens_to_string(&list);
                pdfutil::unescape_hex(&s)
            }
            PDF_STRCMP_CODE => {
                let l1 = TokenList::new(self.scan_toks(false, true));
                let s1 = self.tokens_to_string(&l1);
                let l2 = TokenList::new(self.scan_toks(false, true));
                let s2 = self.tokens_to_string(&l2);
                let v = match s1.cmp(&s2) {
                    std::cmp::Ordering::Less => -1,
                    std::cmp::Ordering::Equal => 0,
                    std::cmp::Ordering::Greater => 1,
                };
                self.cur_val = crate::scan::ScannedValue::Int(v);
                v.to_string().into_bytes()
            }
            PDF_COLORSTACK_INIT_CODE => {
                let page_start = self.scan_keyword("page");
                let mode = if self.scan_keyword("direct") {
                    crate::nodes::LiteralMode::DirectAlways
                } else if self.scan_keyword("page") {
                    crate::nodes::LiteralMode::DirectPage
                } else {
                    crate::nodes::LiteralMode::SetOrigin
                };
                let list = TokenList::new(self.scan_toks(false, true));
                let initial = self.tokens_to_string(&list);
                let v = match self.pdf_color.new_stack(initial, mode, page_start) {
                    Some(v) => v,
                    None => {
                        self.print_err("Too many color stacks");
                        self.help(&[
                            "The number of color stacks is limited to 32768.",
                            "I'll use the default color stack 0 here.",
                        ]);
                        self.error();
                        0
                    }
                };
                self.cur_val = crate::scan::ScannedValue::Int(v);
                v.to_string().into_bytes()
            }
            PDF_XIMAGE_BBOX_CODE => {
                // `pdf_ximage_bbox_code` (`pdftex.web:11332-11339`,
                // `:11416-11424`): scan the object and the 1..4 parameter.
                self.scan_int();
                let id = self.cur_val.int();
                if !self.state.pdf_objects.is_ximage(id) {
                    self.pdf_error_scan("ext1", "cannot find referenced object");
                    return Vec::new();
                }
                self.scan_int();
                let param = self.cur_val.int();
                if !(1..=4).contains(&param) {
                    self.pdf_error_scan("pdfximagebbox", "invalid parameter");
                    return Vec::new();
                }
                // `is_pdf_image` prints the selected page-box origin and
                // extent in sp; rasters print `0.0pt` for all four.
                let mut value = 0;
                if let Some(def) = self.state.pdf_objects.ximage_def(id) {
                    if let Some(entry) = self.state.pdf_images.get(def.image) {
                        if entry.kind == crate::pdf::image::PdfImageKind::Pdf {
                            value = match param {
                                1 => entry.orig_x,
                                2 => entry.orig_y,
                                3 => entry.orig_x.saturating_add(entry.width),
                                4 => entry.orig_y.saturating_add(entry.height),
                                _ => 0,
                            };
                        }
                    }
                }
                let mut bytes = crate::print::format_scaled(value);
                bytes.extend_from_slice(b"pt");
                bytes
            }
            PDF_CREATION_DATE_CODE => pdfutil::creation_date(&self.pdf, &self.host).into_bytes(),
            PDF_FILE_MOD_DATE_CODE => {
                let list = TokenList::new(self.scan_toks(false, true));
                let s = self.tokens_to_string(&list);
                let name = String::from_utf8_lossy(&s).into_owned();
                let path = pdfutil::find_input_io(&mut self.host, &name);
                let fallback_epoch = self.pdf.start_epoch;
                let result = match &path {
                    Some(path) => {
                        pdfutil::file_mod_date_observed(&mut self.host, path, fallback_epoch)
                            .into_bytes()
                    }
                    None => Vec::new(),
                };
                if self.tracks_loaded_any() {
                    let (target, role) = crate::classify_raw_file_observation(
                        &self.state.job_name,
                        &name,
                        path.as_deref(),
                        self.tracks_second_output(),
                    );
                    self.note_raw_file_observation(RawFileObservation::new(
                        crate::RawFileUtility::FileModDate,
                        &name,
                        target,
                        role,
                        0,
                        0,
                        &result,
                    ));
                }
                result
            }
            PDF_FILE_SIZE_CODE => {
                let list = TokenList::new(self.scan_toks(false, true));
                let s = self.tokens_to_string(&list);
                let name = String::from_utf8_lossy(&s).into_owned();
                let (path, size) = pdfutil::file_size_observed_io(&mut self.host, &name);
                let result = size.map(|n| n.to_string().into_bytes()).unwrap_or_default();
                if self.tracks_loaded_any() {
                    let (target, role) = crate::classify_raw_file_observation(
                        &self.state.job_name,
                        &name,
                        path.as_deref(),
                        self.tracks_second_output(),
                    );
                    self.note_raw_file_observation(RawFileObservation::new(
                        crate::RawFileUtility::FileSize,
                        &name,
                        target,
                        role,
                        0,
                        0,
                        &result,
                    ));
                }
                result
            }
            PDF_MD5_SUM_CODE => {
                let file = self.scan_keyword("file");
                let list = TokenList::new(self.scan_toks(false, true));
                let s = self.tokens_to_string(&list);
                if file {
                    let name = String::from_utf8_lossy(&s).into_owned();
                    let (path, digest) = pdfutil::md5_file_io(&mut self.host, &name);
                    let result = digest.unwrap_or_default();
                    if self.tracks_loaded_any() {
                        let (target, role) = crate::classify_raw_file_observation(
                            &self.state.job_name,
                            &name,
                            path.as_deref(),
                            self.tracks_second_output(),
                        );
                        self.note_raw_file_observation(RawFileObservation::new(
                            crate::RawFileUtility::Md5File,
                            &name,
                            target,
                            role,
                            0,
                            0,
                            &result,
                        ));
                    }
                    result
                } else {
                    pdfutil::md5_hex(&s)
                }
            }
            PDF_FILE_DUMP_CODE => {
                let mut offset = 0usize;
                if self.scan_keyword("offset") {
                    self.scan_int();
                    let v = self.cur_val.int();
                    if v < 0 {
                        self.print_err("Bad file offset");
                        self.help(&[
                            "A file offset must be between 0 and 2^{31}-1,",
                            "I changed this one to zero.",
                        ]);
                        self.int_error(v);
                    } else {
                        offset = v as usize;
                    }
                }
                let mut length = 0usize;
                if self.scan_keyword("length") {
                    self.scan_int();
                    let v = self.cur_val.int();
                    if v < 0 {
                        self.print_err("Bad dump length");
                        self.help(&[
                            "A dump length must be between 0 and 2^{31}-1,",
                            "I changed this one to zero.",
                        ]);
                        self.int_error(v);
                    } else {
                        length = v as usize;
                    }
                }
                let list = TokenList::new(self.scan_toks(false, true));
                let s = self.tokens_to_string(&list);
                let name = String::from_utf8_lossy(&s).into_owned();
                if length == 0 {
                    // pdfTeX returns an empty result without resolving or
                    // reading a file, so there is no raw observation to bind.
                    Vec::new()
                } else {
                    let (path, dump) = pdfutil::file_dump_io(&mut self.host, &name, offset, length);
                    let result = dump.unwrap_or_default();
                    if self.tracks_loaded_any() {
                        let (target, role) = crate::classify_raw_file_observation(
                            &self.state.job_name,
                            &name,
                            path.as_deref(),
                            self.tracks_second_output(),
                        );
                        self.note_raw_file_observation(RawFileObservation::new(
                            crate::RawFileUtility::FileDump,
                            &name,
                            target,
                            role,
                            offset,
                            length,
                            &result,
                        ));
                    }
                    result
                }
            }
            PDF_MATCH_CODE => {
                // `pdftex.web:11234-11268`: options are scanned before the
                // two expanded token lists (pattern, then string).
                let icase = self.scan_keyword("icase");
                let mut subcount = -1;
                if self.scan_keyword("subcount") {
                    self.scan_int();
                    subcount = self.cur_val.int();
                }
                let pattern_list = TokenList::new(self.scan_toks(false, true));
                let pattern = self.tokens_to_string(&pattern_list);
                let string_list = TokenList::new(self.scan_toks(false, true));
                let text = self.tokens_to_string(&string_list);
                let (result, warning) = self
                    .pdf_regex
                    .match_strings(&pattern, &text, subcount, icase);
                if let Some(warning) = warning {
                    self.pdftex_warn(&warning);
                }
                result
            }
            PDF_LAST_MATCH_CODE => {
                // `pdftex.web:11266-11280`.
                self.scan_int();
                let mut index = self.cur_val.int();
                if index < 0 {
                    self.print_err("Bad match number");
                    self.help(&[
                        "Since I expected zero or a positive number,",
                        "I changed this one to zero.",
                    ]);
                    self.int_error(index);
                    index = 0;
                }
                self.pdf_regex.getmatch(index)
            }
            UNIFORM_DEVIATE_CODE => {
                self.scan_int();
                let x = self.cur_val.int();
                let v = self.pdf.unif_rand(x);
                self.cur_val = crate::scan::ScannedValue::Int(v);
                v.to_string().into_bytes()
            }
            NORMAL_DEVIATE_CODE => {
                let v = self.pdf.norm_rand();
                self.cur_val = crate::scan::ScannedValue::Int(v);
                v.to_string().into_bytes()
            }
            _ => Vec::new(),
        }
    }

    /// `check_pdfoutput` (`pdftex.web:34148-34157`).  `is_error` is true for
    /// backend primitives that cannot be ignored; `\pdfinfo`/`\pdfcatalog`/
    /// trailer primitives only warn and leave their state alone in DVI mode.
    fn check_pdfoutput(&mut self, name: &str) {
        self.check_pdfoutput_mode(name, true);
    }

    fn check_pdfoutput_mode(&mut self, name: &str, is_error: bool) {
        if self.eqtb.int_par(PDF_OUTPUT_CODE) > 0 {
            return;
        }
        if is_error {
            self.normalize_selector();
            self.print_err("pdfTeX error (");
            self.print_str(name);
            self.print_str("): not allowed in DVI mode (\\pdfoutput <= 0)");
            self.succumb();
        } else {
            if self.interaction == crate::cmd::ERROR_STOP_MODE {
                self.host.flush_term();
            }
            self.print_ln();
            self.print_str("pdfTeX warning (");
            self.print_str(name);
            self.print_str("): not allowed in DVI mode (\\pdfoutput <= 0); ignoring it");
            self.print_ln();
            if self.history == crate::cmd::SPOTLESS {
                self.history = crate::cmd::WARNING_ISSUED;
            }
        }
    }

    /// `pdf_warning(t, p, true, true)` (`pdftex.web:15640`): the tagged
    /// warning used by `\pdfobj useobjnum`.
    fn pdf_warning_tagged(&mut self, tag: &str, message: &str) {
        if self.interaction == crate::cmd::ERROR_STOP_MODE {
            self.host.flush_term();
        }
        self.print_ln();
        self.print_str("pdfTeX warning");
        if !tag.is_empty() {
            self.print_str(" (");
            self.print_str(tag);
            self.print_str(")");
        }
        self.print_str(": ");
        self.print_str(message);
        self.print_ln();
        if self.history == crate::cmd::SPOTLESS {
            self.history = crate::cmd::WARNING_ISSUED;
        }
    }

    /// `pdf_error` (`pdftex.web:15627`) at scan time.  The in-progress PDF is
    /// removed and no normal `No pages of output.` postlude is printed.
    pub(crate) fn pdf_error_scan(&mut self, tag: &str, message: &str) {
        self.normalize_selector();
        self.print_err("pdfTeX error");
        if !tag.is_empty() {
            self.print_str(" (");
            self.print_str(tag);
            self.print_str(")");
        }
        self.print_str(": ");
        self.print_str(message);
        self.clear_help();
        self.error();
        self.print_nl("!  ==> Fatal error occurred, no output PDF file produced!");
        self.print_ln();
        self.history = crate::cmd::FATAL_ERROR_STOP;
        self.done = true;
        self.fatal = true;
        self.pdf_aborted = true;
        self.pdf_doc = None;
    }

    /// `@<Implement \\pdfobj@>` (`pdftex.web:34318`).  `reserveobjnum` and
    /// `useobjnum` are the only keywords; `direct` is not a `\pdfobj` form in
    /// the source.  Data and stream attributes expand at definition time.
    pub(crate) fn do_pdfobj(&mut self) {
        self.check_pdfoutput("\\pdfobj");
        if self.done {
            return;
        }
        if self.scan_keyword("reserveobjnum") {
            self.scan_optional_space();
            self.state.pdf_objects.reserve_raw();
            return;
        }
        let mut target = None;
        if self.scan_keyword("useobjnum") {
            self.scan_int();
            let k = self.cur_val.int();
            if self.state.pdf_objects.raw_slot_available(k) {
                target = Some(k);
            } else {
                self.pdf_warning_tagged("\\pdfobj", "invalid object number being ignored");
                self.pdf_retval = -1;
            }
        }
        let id = match target {
            Some(k) => crate::pdf::PdfObjId(k as u32),
            None => self.state.pdf_objects.reserve_raw(),
        };
        let stream = self.scan_keyword("stream");
        // `scan_pdf_ext_toks` expands macros here (`pdftex.web:34347-34360`)
        // but the source keeps `def_ref`; it does not call `tokens_to_string`
        // until `pdf_write_obj` (`:19451`).  Preserve the expanded tokens and
        // their control-sequence identities for the write point.
        let attr = if stream && self.scan_keyword("attr") {
            Some(TokenList::new(self.scan_toks(false, true)))
        } else {
            None
        };
        let file = self.scan_keyword("file");
        let data = TokenList::new(self.scan_toks(false, true));
        let def = crate::pdf::object::RawObjectDef {
            stream,
            attr,
            file,
            data,
        };
        if !self.state.pdf_objects.set_raw_def(id, def) {
            // The slot was validated above; this is an internal invariant.
            self.pdf_error_scan("ext1", "invalid object number being ignored");
            return;
        }
        self.state.pdf_objects.set_last_obj(id.0 as i32);
    }

    /// `@<Implement \\pdfrefobj@>` (`pdftex.web:34394`): only a raw object in
    /// the source's `obj_type_obj` list is referenceable; the object number is
    /// stored in a typed whatsit and appended to the page list at shipout.
    fn do_pdfrefobj(&mut self) {
        self.check_pdfoutput("\\pdfrefobj");
        if self.done {
            return;
        }
        self.scan_int();
        let id = self.cur_val.int();
        if !self.state.pdf_objects.is_raw(id) {
            self.pdf_error_scan("ext1", "cannot find referenced object");
            return;
        }
        self.append_whatsit(crate::nodes::Whatsit::Pdf(
            crate::nodes::PdfWhatsit::RefObj {
                object: crate::pdf::PdfObjId(id as u32),
            },
        ));
    }

    /// `@<Implement \\pdfxform@>` (`pdftex.web:34410-34439`).
    ///
    /// The form object number is allocated before `attr`/`resources`/the box
    /// register are scanned, exactly like `incr(pdf_xform_count);
    /// pdf_create_obj(...)`.  `fetch_box(p)` is followed by
    /// `change_box(null)`: the box register becomes void and the object table
    /// owns the box node from then on.
    pub(crate) fn do_pdfxform(&mut self) {
        self.check_pdfoutput("\\pdfxform");
        if self.done {
            return;
        }
        let object = self.state.pdf_objects.reserve_form();
        let attr = if self.scan_keyword("attr") {
            Some(TokenList::new(self.scan_toks(false, true)))
        } else {
            None
        };
        let resources = if self.scan_keyword("resources") {
            Some(TokenList::new(self.scan_toks(false, true)))
        } else {
            None
        };
        self.scan_register_num();
        let register = self.cur_val.int() as u16;
        let Some(box_node) = self.eqtb.box_regs.get(register) else {
            self.pdf_error_scan("ext1", "\\pdfxform cannot be used with a void box");
            return;
        };
        let Some((width, height, depth)) = (match self.nodes.get(box_node) {
            Some(crate::nodes::Node::HList(b)) | Some(crate::nodes::Node::VList(b)) => {
                Some((b.width, b.height, b.depth))
            }
            _ => None,
        }) else {
            // Box registers cannot hold a non-box through the public TeX
            // language; this is typed handling for a corrupted state.
            self.pdf_error_scan("ext1", "\\pdfxform cannot be used with a void box");
            return;
        };
        // `change_box(null)`: the register becomes void at the same level and
        // the node is not flushed; it now belongs to the form definition.
        self.eqtb.void_box_reg(register);
        let def = crate::pdf::object::FormDef {
            width,
            height,
            depth,
            box_node,
            attr,
            resources,
        };
        if !self.state.pdf_objects.set_form_def(object, def) {
            self.pdf_error_scan("ext1", "invalid object number being ignored");
            return;
        }
        self.state.pdf_objects.set_last_xform(object);
    }

    /// `check_pdfversion`'s image knobs (`pdftex.web:15463-15488`): the first
    /// PDF object or image freezes major/minor and the four `fixed_*image*`
    /// globals.  A later image uses the frozen values.
    fn check_pdfversion_image(&mut self) {
        if self.pdf_image_config.is_none() {
            self.freeze_image_config();
        }
    }

    pub(crate) fn freeze_image_config(&mut self) -> crate::pdf::image::ImageConfig {
        let config = crate::pdf::image::ImageConfig {
            major: self.eqtb.int_par(PDF_MAJOR_VERSION_CODE),
            minor: self.eqtb.int_par(PDF_MINOR_VERSION_CODE),
            gamma: self.eqtb.int_par(PDF_GAMMA_CODE),
            image_gamma: self.eqtb.int_par(PDF_IMAGE_GAMMA_CODE),
            hicolor: self.eqtb.int_par(PDF_IMAGE_HICOLOR_CODE) != 0,
            apply_gamma: self.eqtb.int_par(PDF_IMAGE_APPLY_GAMMA_CODE) != 0,
            copy_fonts: self.eqtb.int_par(PDF_INCLUSION_COPY_FONT_CODE) != 0,
        };
        self.pdf_image_config = Some(config);
        config
    }

    /// Source C `pdftex_fail` formatting at scan time: no `pdfTeX error
    /// (tag)` wrapper, the invocation name is part of the message, and the
    /// process stops without the normal TeX postlude.
    fn pdftex_fail_scan(&mut self, message: &[u8]) {
        self.normalize_selector();
        self.print_nl("");
        self.print_str("!pdfTeX error: ");
        self.print_str(crate::host::invocation_name());
        self.print_str(": ");
        self.print_bytes(&message[..message.len().min(1023)]);
        self.print_ln();
        self.print_str(" ==> Fatal error occurred, no output PDF file produced!");
        self.print_ln();
        self.history = crate::cmd::FATAL_ERROR_STOP;
        self.done = true;
        self.fatal = true;
        self.pdf_aborted = true;
        self.pdf_doc = None;
    }

    fn image_failed(&mut self, name: &[u8], error: crate::pdf::image::ImageError) {
        let mut message = error.message_bytes();
        if matches!(error, crate::pdf::image::ImageError::NotFound) {
            message.push(b' ');
            message.extend_from_slice(name);
        }
        self.pdftex_fail_scan(&message);
    }

    fn ensure_transparent_page_group(&mut self) -> crate::pdf::PdfObjId {
        if let Some(group) = self.pdf_transparent_page_group {
            return group;
        }
        let group = self
            .state
            .pdf_objects
            .reserve(crate::pdf::PdfObjectKind::Other);
        self.pdf_transparent_page_group = Some(group);
        group
    }

    /// `scan_pdf_box_spec` (`pdftex.web:34576-34590`).
    fn scan_pdf_box_spec(&mut self) -> i32 {
        if self.scan_keyword("mediabox") {
            crate::pdf::import::BOX_SPEC_MEDIA
        } else if self.scan_keyword("cropbox") {
            crate::pdf::import::BOX_SPEC_CROP
        } else if self.scan_keyword("bleedbox") {
            crate::pdf::import::BOX_SPEC_BLEED
        } else if self.scan_keyword("trimbox") {
            crate::pdf::import::BOX_SPEC_TRIM
        } else if self.scan_keyword("artbox") {
            crate::pdf::import::BOX_SPEC_ART
        } else {
            0
        }
    }

    /// `@<Implement \\pdfximage@>` (`pdftex.web:34693-34699`) and
    /// `scan_image` (`:34617-34691`).  `attr`, `named`, `page`, `colorspace`
    /// and pagebox keywords are parsed in source order; PDF pages are a real
    /// Form XObject (see `pdf/import.rs`), not an external renderer.
    pub(crate) fn do_pdfximage(&mut self) {
        self.check_pdfoutput("\\pdfximage");
        if self.done {
            return;
        }
        self.check_pdfversion_image();
        let (width, height, depth) = self.scan_alt_rule();
        let attr = if self.scan_keyword("attr") {
            Some(TokenList::new(self.scan_toks(false, true)))
        } else {
            None
        };
        let mut named = None;
        let mut page = 1;
        if self.scan_keyword("named") {
            let list = TokenList::new(self.scan_toks(false, true));
            named = Some(self.tokens_to_string(&list));
        } else if self.scan_keyword("page") {
            self.scan_int();
            page = self.cur_val.int();
        }
        let colorspace = if self.scan_keyword("colorspace") {
            self.scan_int();
            self.cur_val.int()
        } else {
            0
        };
        let mut pagebox = self.scan_pdf_box_spec();
        if pagebox == 0 {
            pagebox = self.eqtb.int_par(PDF_PAGEBOX_CODE);
        }
        if self.eqtb.int_par(PDF_OPTION_ALWAYS_USE_PDFPAGEBOX_CODE) != 0 {
            self.pdf_warning_web(
                "PDF inclusion",
                b"Primitive \\pdfoptionalwaysusepdfpagebox is obsolete; use \\pdfpagebox instead.",
                true,
                true,
            );
            let value = self.eqtb.int_par(PDF_OPTION_ALWAYS_USE_PDFPAGEBOX_CODE);
            self.eqtb.set_int_par(PDF_FORCE_PAGEBOX_CODE, value);
            self.eqtb
                .set_int_par(PDF_OPTION_ALWAYS_USE_PDFPAGEBOX_CODE, 0);
            self.pdf_warn_pagebox = false;
        }
        if self.eqtb.int_par(PDF_OPTION_PDF_INCLUSION_ERRORLEVEL_CODE) != 0 {
            self.pdf_warning_web(
                "PDF inclusion",
                b"Primitive \\pdfoptionpdfinclusionerrorlevel is obsolete; use \\pdfinclusionerrorlevel instead.",
                true,
                true,
            );
            let value = self.eqtb.int_par(PDF_OPTION_PDF_INCLUSION_ERRORLEVEL_CODE);
            self.eqtb.set_int_par(PDF_INCLUSION_ERRORLEVEL_CODE, value);
            self.eqtb
                .set_int_par(PDF_OPTION_PDF_INCLUSION_ERRORLEVEL_CODE, 0);
        }
        let force = self.eqtb.int_par(PDF_FORCE_PAGEBOX_CODE);
        if force > 0 {
            if self.pdf_warn_pagebox {
                self.pdf_warning_web(
                    "PDF inclusion",
                    b"Primitive \\pdfforcepagebox is obsolete; use \\pdfpagebox instead.",
                    true,
                    true,
                );
                self.pdf_warn_pagebox = false;
            }
            pagebox = force;
        }
        if pagebox == 0 {
            pagebox = crate::pdf::import::BOX_SPEC_CROP;
        }
        let name_tokens = TokenList::new(self.scan_toks(false, true));
        let name = self.tokens_to_string(&name_tokens);
        let config = self
            .pdf_image_config
            .expect("frozen by check_pdfversion_image");
        let Some((path, _display)) = self
            .host
            .find_file_bytes_io(&name, pdflatex_rs_kpse::Format::Tex)
        else {
            self.image_failed(&name, crate::pdf::image::ImageError::NotFound);
            return;
        };
        // pdfTeX stores the resolved file name in `image_array`, and undump
        // reopens exactly those bytes.
        let name = crate::pdf::image::display_name(&path);
        let Some(bytes) = self
            .host
            .read_file_io(&path, crate::session::ReadMode::Whole)
        else {
            self.image_failed(&name, crate::pdf::image::ImageError::NotFound);
            return;
        };
        let info = self.state.pdf_images.count() + 1;
        let object = self.state.pdf_objects.reserve_ximage(info);
        // `checktypebyheader` runs before `checktypebyextension`; only a
        // header that matched nothing falls back to the suffix.
        let lower: Vec<u8> = name.iter().map(|b| b.to_ascii_lowercase()).collect();
        let header_pdf = bytes.starts_with(b"%PDF-1.");
        let header_jbig2 = bytes.starts_with(b"\x97\x4A\x42\x32\x0D\x0A\x1A\x0A");
        let extension_pdf = lower.ends_with(b".pdf");
        let is_pdf = header_pdf
            || (!header_jbig2
                && !bytes.starts_with(b"\x89PNG\r\n\x1A\n")
                && !bytes.starts_with(b"\xFF\xD8")
                && extension_pdf);
        if is_pdf {
            // `find_add_document` reuses an open document and its copied
            // object identity map, or a released record only when the file
            // stat is unchanged.  The read itself is one occurrence; the
            // subsequent Form write decrements it.
            let errorlevel = self.eqtb.int_par(PDF_INCLUSION_ERRORLEVEL_CODE);
            let stat = self.host.source_file_stat_io(&path);
            let page_result = self
                .state
                .pdf_imports
                .find_add_with_stat(name.clone(), Some(path.clone()), &bytes, stat)
                .and_then(|entry| {
                    entry.source.page_info(
                        named.as_deref(),
                        page,
                        pagebox,
                        config.major,
                        config.minor,
                    )
                });
            let (page_info, warnings) = match page_result {
                Ok(value) => value,
                Err(error) => {
                    self.image_failed(
                        &name,
                        crate::pdf::image::ImageError::Import(error.message()),
                    );
                    return;
                }
            };
            for warning in warnings {
                if errorlevel < 0 {
                    continue;
                }
                if errorlevel > 0 {
                    self.image_failed(
                        &name,
                        crate::pdf::image::ImageError::Import(warning.message()),
                    );
                    return;
                }
                self.pdftex_warn_file(&name, &warning.message());
            }
            let parsed = crate::pdf::image::ParsedImage {
                kind: crate::pdf::image::PdfImageKind::Pdf,
                width: page_info.width,
                height: page_info.height,
                x_res: 0,
                y_res: 0,
                color: 0,
                pages: page_info.pages,
                rotate: page_info.rotate,
                orig_x: page_info.orig_x,
                orig_y: page_info.orig_y,
                has_page_group: page_info.has_group,
                pdf: Some(crate::pdf::image::PdfImageMeta {
                    page_box: pagebox,
                    selected_page: page_info.page_number,
                }),
                colordepth: 0,
                has_alpha_channel: false,
                png: None,
                jpeg: None,
            };
            let default_res = self.eqtb.int_par(PDF_IMAGE_RESOLUTION_CODE);
            let ((width, height, depth), _) =
                match crate::pdf::image::scale_image(width, height, depth, &parsed, default_res) {
                    Ok(scaled) => scaled,
                    Err(error) => {
                        self.image_failed(&name, error);
                        return;
                    }
                };
            let group_ref = if page_info.has_group { -1 } else { 0 };
            let entry = crate::pdf::image::ImageEntry {
                name: name.clone(),
                kind: parsed.kind,
                color: parsed.color,
                width: parsed.width,
                height: parsed.height,
                x_res: parsed.x_res,
                y_res: parsed.y_res,
                pages: parsed.pages,
                colorspace_ref: colorspace,
                group_ref,
                rotate: parsed.rotate,
                orig_x: parsed.orig_x,
                orig_y: parsed.orig_y,
                pdf: parsed.pdf.clone(),
            };
            let index = self.state.pdf_images.push(entry);
            let def = crate::pdf::object::XImageDef {
                image: index,
                width,
                height,
                depth,
                attr,
            };
            if !self.state.pdf_objects.set_ximage_def(object, def) {
                self.pdf_error_scan("ext1", "invalid object number being ignored");
                return;
            }
            self.state.pdf_images.set_last(object.number() as i32);
            self.pdf_last_ximage_pages = parsed.pages;
            self.pdf_last_ximage_colordepth = 0;
            self.pdf_image_data.insert(index, bytes);
            return;
        }
        let extension_kind =
            if header_jbig2 || lower.ends_with(b".jb2") || lower.ends_with(b".jbig2") {
                self.image_failed(&name, crate::pdf::image::ImageError::UnsupportedJbig2);
                return;
            } else if lower.ends_with(b".png") {
                Some(crate::pdf::image::PdfImageKind::Png)
            } else if lower.ends_with(b".jpg") || lower.ends_with(b".jpeg") {
                Some(crate::pdf::image::PdfImageKind::Jpeg)
            } else {
                None
            };
        // `read_jpg_info` rejects progressive DCT at PDF <= 1.2.
        let parsed = match crate::pdf::image::parse_initial_image(&bytes, extension_kind) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.image_failed(&name, error);
                return;
            }
        };
        if let Some(jpeg) = &parsed.jpeg {
            if jpeg.progressive && config.major == 1 && config.minor <= 2 {
                self.image_failed(
                    &name,
                    crate::pdf::image::ImageError::Unsupported(
                        "cannot use progressive DCT with PDF-1.2",
                    ),
                );
                return;
            }
        }
        // `read_png_info` allocates the shared transparent page-group object
        // for an explicit alpha channel (PDF >= 1.4).
        let default_res = self.eqtb.int_par(PDF_IMAGE_RESOLUTION_CODE);
        let ((width, height, depth), warnings) =
            match crate::pdf::image::scale_image(width, height, depth, &parsed, default_res) {
                Ok(scaled) => scaled,
                Err(error) => {
                    self.image_failed(&name, error);
                    return;
                }
            };
        for warning in warnings {
            let message = match warning {
                crate::pdf::image::ImageScaleWarning::TooLargeResolution => {
                    b"too large image resolution ignored".as_slice()
                }
                crate::pdf::image::ImageScaleWarning::TooSmallResolution => {
                    b"too small image resolution ignored".as_slice()
                }
            };
            self.pdf_warning_web("ext1", message, true, true);
        }
        let needs_group = parsed.kind == crate::pdf::image::PdfImageKind::Png
            && parsed.has_alpha_channel
            && (config.major > 1 || config.minor >= 4);
        let group_ref = if needs_group {
            self.ensure_transparent_page_group().number() as i32
        } else {
            0
        };
        let entry = crate::pdf::image::ImageEntry {
            name,
            kind: parsed.kind,
            color: parsed.color,
            width: parsed.width,
            height: parsed.height,
            x_res: parsed.x_res,
            y_res: parsed.y_res,
            pages: parsed.pages,
            colorspace_ref: colorspace,
            group_ref,
            rotate: parsed.rotate,
            orig_x: parsed.orig_x,
            orig_y: parsed.orig_y,
            pdf: parsed.pdf.clone(),
        };
        let index = self.state.pdf_images.push(entry);
        let def = crate::pdf::object::XImageDef {
            image: index,
            width,
            height,
            depth,
            attr,
        };
        if !self.state.pdf_objects.set_ximage_def(object, def) {
            self.pdf_error_scan("ext1", "invalid object number being ignored");
            return;
        }
        self.state.pdf_images.set_last(object.number() as i32);
        self.pdf_last_ximage_pages = parsed.pages;
        self.pdf_last_ximage_colordepth = parsed.colordepth;
        self.pdf_image_data.insert(index, bytes);
    }

    /// `@<Implement \\pdfrefximage@>` (`pdftex.web:34701-34709`).
    fn do_pdfrefximage(&mut self) {
        self.check_pdfoutput("\\pdfrefximage");
        if self.done {
            return;
        }
        self.scan_int();
        let id = self.cur_val.int();
        let def = self.state.pdf_objects.ximage_def(id).cloned();
        let Some(def) = def else {
            self.pdf_error_scan("ext1", "cannot find referenced object");
            return;
        };
        self.append_whatsit(crate::nodes::Whatsit::Pdf(
            crate::nodes::PdfWhatsit::RefXimage {
                object: crate::pdf::PdfObjId(id as u32),
                width: def.width,
                height: def.height,
                depth: def.depth,
            },
        ));
    }

    /// `@<Implement \\pdfrefxform@>` (`pdftex.web:34441-34451`).
    fn do_pdfrefxform(&mut self) {
        self.check_pdfoutput("\\pdfrefxform");
        if self.done {
            return;
        }
        self.scan_int();
        let id = self.cur_val.int();
        if !self.state.pdf_objects.is_form(id) {
            self.pdf_error_scan("ext1", "cannot find referenced object");
            return;
        }
        let def = self
            .state
            .pdf_objects
            .form_def(id)
            .expect("checked above")
            .clone();
        self.append_whatsit(crate::nodes::Whatsit::Pdf(
            crate::nodes::PdfWhatsit::RefXform {
                object: crate::pdf::PdfObjId(id as u32),
                width: def.width,
                height: def.height,
                depth: def.depth,
            },
        ));
    }

    /// `scan_alt_rule` (`pdftex.web:34591`): `width`/`height`/`depth` in any
    /// order; absent fields are `null_flag` ("running").
    fn scan_alt_rule(&mut self) -> (i32, i32, i32) {
        let mut width = crate::nodes::NULL_FLAG;
        let mut height = crate::nodes::NULL_FLAG;
        let mut depth = crate::nodes::NULL_FLAG;
        loop {
            if self.scan_keyword("width") {
                self.scan_normal_dimen();
                width = self.cur_val.int();
            } else if self.scan_keyword("height") {
                self.scan_normal_dimen();
                height = self.cur_val.int();
            } else if self.scan_keyword("depth") {
                self.scan_normal_dimen();
                depth = self.cur_val.int();
            } else {
                break;
            }
        }
        (width, height, depth)
    }

    /// `scan_action` (`pdftex.web:34774-34868`).  Structure destinations are a
    /// visible first-slice boundary; the other source forms are parsed fully.
    fn scan_action(&mut self) -> Option<crate::pdf::link::PdfAction> {
        use crate::pdf::link::{PdfAction, PdfActionKind};
        let kind: Option<bool> = if self.scan_keyword("user") {
            let tokens = TokenList::new(self.scan_toks(false, true));
            return Some(PdfAction {
                file: None,
                new_window: 0,
                kind: PdfActionKind::User { tokens },
            });
        } else if self.scan_keyword("goto") {
            None
        } else if self.scan_keyword("thread") {
            self.pdf_error_scan(
                "ext1",
                "article-thread actions are not implemented in this links slice",
            );
            return None;
        } else {
            self.pdf_error_scan("ext1", "action type missing");
            return None;
        };
        let is_thread = kind.is_some();
        let mut action = PdfAction {
            file: None,
            new_window: 0,
            kind: PdfActionKind::Goto {
                named: None,
                num: None,
            },
        };
        if self.scan_keyword("file") {
            action.file = Some(TokenList::new(self.scan_toks(false, true)));
        }
        if self.scan_keyword("struct") {
            self.pdf_error_scan(
                "ext1",
                "structure destinations are not implemented in this links slice",
            );
            return None;
        }
        if self.scan_keyword("page") {
            if is_thread {
                self.pdf_error_scan("ext1", "only GoTo action can be used with `page'");
                return None;
            }
            self.scan_int();
            let page = self.cur_val.int();
            if page <= 0 {
                self.pdf_error_scan("ext1", "page number must be positive");
                return None;
            }
            let tokens = TokenList::new(self.scan_toks(false, true));
            action.kind = PdfActionKind::Page { page, tokens };
        } else if self.scan_keyword("name") {
            let tokens = TokenList::new(self.scan_toks(false, true));
            action.kind = if is_thread {
                PdfActionKind::Thread {
                    named: Some(tokens),
                    num: None,
                }
            } else {
                PdfActionKind::Goto {
                    named: Some(tokens),
                    num: None,
                }
            };
        } else if self.scan_keyword("num") {
            if !is_thread && action.file.is_some() {
                self.pdf_error_scan(
                    "ext1",
                    "`goto' option cannot be used with both `file' and `num'",
                );
                return None;
            }
            self.scan_int();
            let num = self.cur_val.int();
            if num <= 0 {
                self.pdf_error_scan("ext1", "num identifier must be positive");
                return None;
            }
            action.kind = if is_thread {
                PdfActionKind::Thread {
                    named: None,
                    num: Some(num),
                }
            } else {
                PdfActionKind::Goto {
                    named: None,
                    num: Some(num),
                }
            };
        } else {
            self.pdf_error_scan("ext1", "identifier type missing");
            return None;
        }
        if self.scan_keyword("newwindow") {
            action.new_window = 1;
            self.scan_optional_space();
        } else if self.scan_keyword("nonewwindow") {
            action.new_window = 2;
            self.scan_optional_space();
        }
        if action.new_window > 0
            && (matches!(action.kind, PdfActionKind::Thread { .. }) || action.file.is_none())
        {
            self.pdf_error_scan(
                "ext1",
                "`newwindow'/`nonewwindow' must be used with `goto' and `file' option",
            );
            return None;
        }
        Some(action)
    }

    /// Allocate and immediately write one action object
    /// (`pdf_new_obj(obj_type_others, 0, 1); write_action(p); pdf_end_obj`).
    /// The object number exists before `write_action` allocates any
    /// destination/page objects it references, exactly as the source order.
    fn write_action_object(
        &mut self,
        action: &crate::pdf::link::PdfAction,
    ) -> Option<crate::pdf::PdfObjId> {
        // `pdf_new_obj` begins with `check_pdfversion`/`ensure_pdf_open`
        // (`pdftex.web:16906`, `:16935`): metadata objects written immediately
        // start the PDF and freeze the major/minor version at this point,
        // before the first shipout freezes page-level settings.
        if let Err(error) = self.start_pdf_output() {
            self.report_pdf_error(&error);
            return None;
        }
        let object = self
            .state
            .pdf_objects
            .reserve(crate::pdf::PdfObjectKind::Other);
        match self.write_action(action) {
            Ok(body) => {
                self.state.pdf_objects.put_level(object, body, 1);
                Some(object)
            }
            Err(crate::pdf::ShipoutError::PdfError { primitive, message }) => {
                self.pdf_error_scan(&primitive, &message);
                None
            }
            Err(_) => {
                self.pdf_error_scan("ext1", "action could not be written");
                None
            }
        }
    }

    /// `@<Implement \\pdfinfo@>` (`pdftex.web:35254-35260`): expanded tokens
    /// are concatenated; they are rendered only by `pdf_print_info` at
    /// document finalization.
    fn do_pdfinfo(&mut self) {
        self.check_pdfoutput_mode("\\pdfinfo", false);
        if self.done {
            return;
        }
        let tokens = TokenList::new(self.scan_toks(false, true));
        if self.eqtb.int_par(PDF_OUTPUT_CODE) > 0 {
            crate::pdf::meta::concat_tokens(&mut self.pdf_meta.info_toks, tokens);
        }
    }

    /// `@<Implement \\pdfcatalog@>` (`pdftex.web:35262-35281`).  The optional
    /// `openaction` action is scanned after the general text and written
    /// immediately; its action object owns any destination/page objects it
    /// creates.
    fn do_pdfcatalog(&mut self) {
        self.check_pdfoutput_mode("\\pdfcatalog", false);
        if self.done {
            return;
        }
        let tokens = TokenList::new(self.scan_toks(false, true));
        if self.eqtb.int_par(PDF_OUTPUT_CODE) > 0 {
            crate::pdf::meta::concat_tokens(&mut self.pdf_meta.catalog_toks, tokens);
        }
        if self.scan_keyword("openaction") {
            if self.pdf_meta.catalog_openaction.is_some() {
                self.pdf_error_scan("ext1", "duplicate of openaction");
                return;
            }
            let Some(action) = self.scan_action() else {
                return;
            };
            if let Some(object) = self.write_action_object(&action) {
                if self.eqtb.int_par(PDF_OUTPUT_CODE) > 0 {
                    self.pdf_meta.catalog_openaction = Some(object);
                }
            }
        }
    }

    /// `@<Implement \\pdfnames@>` (`pdftex.web:35283-35288`).
    fn do_pdfnames(&mut self) {
        self.check_pdfoutput("\\pdfnames");
        if self.done {
            return;
        }
        let tokens = TokenList::new(self.scan_toks(false, true));
        crate::pdf::meta::concat_tokens(&mut self.pdf_meta.names_toks, tokens);
    }

    /// `@<Implement \\pdftrailer@>` (`pdftex.web:35290-35296`).
    fn do_pdftrailer(&mut self) {
        self.check_pdfoutput_mode("\\pdftrailer", false);
        if self.done {
            return;
        }
        let tokens = TokenList::new(self.scan_toks(false, true));
        if self.eqtb.int_par(PDF_OUTPUT_CODE) > 0 {
            crate::pdf::meta::concat_tokens(&mut self.pdf_meta.trailer_toks, tokens);
        }
    }

    /// `@<Implement \\pdftrailerid@>` (`pdftex.web:35298-35304`).
    fn do_pdftrailerid(&mut self) {
        self.check_pdfoutput_mode("\\pdftrailerid", false);
        if self.done {
            return;
        }
        let tokens = TokenList::new(self.scan_toks(false, true));
        if self.eqtb.int_par(PDF_OUTPUT_CODE) > 0 {
            crate::pdf::meta::concat_tokens(&mut self.pdf_meta.trailer_id_toks, tokens);
        }
    }

    /// `@<Implement \\pdfoutline@>` (`pdftex.web:34959-35031`).  Every entry
    /// allocates its action object, title object and outline entry object
    /// immediately; the linked list/counts are finalized at document end.
    fn do_pdfoutline(&mut self) {
        self.check_pdfoutput("\\pdfoutline");
        if self.done {
            return;
        }
        let attr = if self.scan_keyword("attr") {
            Some(TokenList::new(self.scan_toks(false, true)))
        } else {
            None
        };
        let Some(action) = self.scan_action() else {
            return;
        };
        let count = if self.scan_keyword("count") {
            self.scan_int();
            self.cur_val.int()
        } else {
            0
        };
        let title = TokenList::new(self.scan_toks(false, true));

        let Some(action_object) = self.write_action_object(&action) else {
            return;
        };
        let object = self
            .state
            .pdf_objects
            .reserve(crate::pdf::PdfObjectKind::Outline);
        let title_object = self
            .state
            .pdf_objects
            .reserve(crate::pdf::PdfObjectKind::Other);
        let title_bytes = self.tokens_to_string(&title);
        let mut title_body = Vec::new();
        crate::pdf::meta::push_pdf_string(&mut title_body, &title_bytes);
        title_body.push(b'\n');
        self.state
            .pdf_objects
            .put_level(title_object, title_body, 1);

        self.pdf_meta.outlines.insert(
            object,
            crate::pdf::meta::OutlineEntry {
                object,
                action: action_object,
                title: title_object,
                count,
                parent: self.pdf_meta.parent_outline,
                prev: None,
                next: None,
                first: None,
                last: None,
                attr,
            },
        );
        self.pdf_meta.add_outline(object);
    }

    /// `@<Implement \\pdfannot@>` (`pdftex.web:34903-34922`).
    fn do_pdfannot(&mut self) {
        use crate::nodes::{PdfWhatsit, Whatsit};
        self.check_pdfoutput("\\pdfannot");
        if self.done {
            return;
        }
        if self.scan_keyword("reserveobjnum") {
            let id = self
                .state
                .pdf_objects
                .reserve(crate::pdf::PdfObjectKind::Other);
            self.pdf_last_annot = id.number() as i32;
            self.scan_optional_space();
            return;
        }
        let object = if self.scan_keyword("useobjnum") {
            self.scan_int();
            let k = self.cur_val.int();
            if !self.state.pdf_objects.annot_available(k) {
                self.pdf_error_scan("ext1", "invalid object number");
                return;
            }
            crate::pdf::PdfObjId(k as u32)
        } else {
            self.state
                .pdf_objects
                .reserve(crate::pdf::PdfObjectKind::Other)
        };
        let (width, height, depth) = self.scan_alt_rule();
        let data = TokenList::new(self.scan_toks(false, true));
        self.pdf_last_annot = object.number() as i32;
        self.append_whatsit(Whatsit::Pdf(PdfWhatsit::Annot {
            object,
            width,
            height,
            depth,
            data,
            geometry: crate::pdf::link::PdfMarkGeometry::dimensions(width, height, depth),
        }));
    }

    /// `@<Implement \\pdfstartlink@>` (`pdftex.web:34924-34936`).
    fn do_pdfstartlink(&mut self) {
        use crate::nodes::{PdfWhatsit, Whatsit};
        self.check_pdfoutput("\\pdfstartlink");
        if self.done {
            return;
        }
        if self.mode.abs() == crate::cmd::VMODE {
            self.pdf_error_scan("ext1", "\\pdfstartlink cannot be used in vertical mode");
            return;
        }
        let object = self
            .state
            .pdf_objects
            .reserve(crate::pdf::PdfObjectKind::Other);
        let (width, height, depth) = self.scan_alt_rule();
        let attr = if self.scan_keyword("attr") {
            Some(TokenList::new(self.scan_toks(false, true)))
        } else {
            None
        };
        let Some(action) = self.scan_action() else {
            return;
        };
        self.pdf_last_link = object.number() as i32;
        self.append_whatsit(Whatsit::Pdf(PdfWhatsit::StartLink {
            object,
            width,
            height,
            depth,
            attr,
            action,
            geometry: crate::pdf::link::PdfMarkGeometry::dimensions(width, height, depth),
        }));
    }

    /// `@<Implement \\pdfendlink@>` (`pdftex.web:34938-34945`).
    fn do_pdfendlink(&mut self) {
        use crate::nodes::{PdfWhatsit, Whatsit};
        self.check_pdfoutput("\\pdfendlink");
        if self.done {
            return;
        }
        if self.mode.abs() == crate::cmd::VMODE {
            self.pdf_error_scan("ext1", "\\pdfendlink cannot be used in vertical mode");
            return;
        }
        self.append_whatsit(Whatsit::Pdf(PdfWhatsit::EndLink));
    }

    /// The identifier as `warn_dest_dup`/`print_cmd_chr` show it.
    fn pdf_dest_identifier(&mut self, id: &crate::pdf::link::PdfDestId) -> Vec<u8> {
        match id {
            crate::pdf::link::PdfDestId::Num(n) => format!("num{n}").into_bytes(),
            crate::pdf::link::PdfDestId::Name(tokens) => {
                let mut out = b"name{".to_vec();
                out.extend_from_slice(&self.tokens_to_string(tokens));
                out.push(b'}');
                out
            }
        }
    }

    /// `warn_dest_dup` (`pdftex.web:35036-35053`).
    pub(crate) fn warn_dest_dup(&mut self, id: &crate::pdf::link::PdfDestId, suffix: &str) {
        if self.eqtb.int_par(PDF_SUPPRESS_WARNING_DUP_DEST_CODE) > 0 {
            return;
        }
        let ident = self.pdf_dest_identifier(id);
        let mut message = b"destination with the same identifier (".to_vec();
        message.extend_from_slice(&ident);
        message.extend_from_slice(b") ");
        message.extend_from_slice(suffix.as_bytes());
        self.pdf_warning_web("ext4", &message, true, false);
        self.print_ln();
        self.show_context();
    }

    /// `@<Implement \\pdfdest@>` (`pdftex.web:35061-35135`).  No object is
    /// allocated while scanning: `find_obj` only performs the duplicate check.
    fn do_pdfdest(&mut self) {
        use crate::nodes::{PdfWhatsit, Whatsit};
        use crate::pdf::link::{PdfDestId, PdfDestType};
        self.check_pdfoutput("\\pdfdest");
        if self.done {
            return;
        }
        if self.scan_keyword("struct") {
            self.scan_int();
            if self.cur_val.int() <= 0 {
                self.pdf_error_scan("ext1", "struct identifier must be positive");
                return;
            }
            self.pdf_error_scan(
                "ext1",
                "structure destinations are not implemented in this links slice",
            );
            return;
        }
        let id = if self.scan_keyword("num") {
            self.scan_int();
            let number = self.cur_val.int();
            if number <= 0 {
                self.pdf_error_scan("ext1", "num identifier must be positive");
                return;
            }
            if number > 65_535 {
                self.pdf_error_scan("ext1", "number too big");
                return;
            }
            PdfDestId::Num(number)
        } else if self.scan_keyword("name") {
            PdfDestId::Name(TokenList::new(self.scan_toks(false, true)))
        } else {
            self.pdf_error_scan("ext1", "identifier type missing");
            return;
        };
        let (dest_type, zoom) = if self.scan_keyword("xyz") {
            let zoom = if self.scan_keyword("zoom") {
                self.scan_int();
                let zoom = self.cur_val.int();
                if zoom > 65_535 {
                    self.pdf_error_scan("ext1", "number too big");
                    return;
                }
                Some(zoom)
            } else {
                None
            };
            (PdfDestType::Xyz, zoom)
        } else if self.scan_keyword("fitbh") {
            (PdfDestType::FitBH, None)
        } else if self.scan_keyword("fitbv") {
            (PdfDestType::FitBV, None)
        } else if self.scan_keyword("fitb") {
            (PdfDestType::FitB, None)
        } else if self.scan_keyword("fith") {
            (PdfDestType::FitH, None)
        } else if self.scan_keyword("fitv") {
            (PdfDestType::FitV, None)
        } else if self.scan_keyword("fitr") {
            (PdfDestType::FitR, None)
        } else if self.scan_keyword("fit") {
            (PdfDestType::Fit, None)
        } else {
            self.pdf_error_scan("ext1", "destination type missing");
            return;
        };
        self.scan_optional_space();
        let (width, height, depth) = if dest_type == PdfDestType::FitR {
            self.scan_alt_rule()
        } else {
            (
                crate::nodes::NULL_FLAG,
                crate::nodes::NULL_FLAG,
                crate::nodes::NULL_FLAG,
            )
        };
        // `find_obj` uses the rendered name/number; the object table keeps the
        // rendered bytes.  A duplicate is dropped at scan time only when the
        // earlier destination was already reached at shipout.
        let ident = match &id {
            PdfDestId::Num(number) => crate::pdf::object::PdfObjIdentifier::Num(*number),
            PdfDestId::Name(tokens) => {
                crate::pdf::object::PdfObjIdentifier::Name(self.tokens_to_string(tokens))
            }
        };
        if let Some(existing) = self
            .state
            .pdf_objects
            .find_kind_ident(crate::pdf::PdfObjectKind::Dest, &ident)
        {
            if self.state.pdf_objects.is_defined(existing) {
                self.warn_dest_dup(&id, "has been already used, duplicate ignored");
                return;
            }
        }
        self.append_whatsit(Whatsit::Pdf(PdfWhatsit::Dest {
            id,
            dest_type,
            zoom,
            width,
            height,
            depth,
        }));
    }

    /// `@<Implement \\pdfliteral@>` (`pdftex.web:34209`).  The `shipout`
    /// keyword selects the late subtype at scan time; it is not a separate
    /// primitive.
    fn do_pdfliteral(&mut self) {
        self.check_pdfoutput("\\pdfliteral");
        if self.done {
            return;
        }
        let late = self.scan_keyword("shipout");
        let mode = if self.scan_keyword("direct") {
            crate::nodes::LiteralMode::DirectAlways
        } else if self.scan_keyword("page") {
            crate::nodes::LiteralMode::DirectPage
        } else {
            crate::nodes::LiteralMode::SetOrigin
        };
        // Non-late literals expand macros while the box is constructed;
        // `\pdfliteral shipout` stores unexpanded tokens and expands them at
        // shipout (`pdftex.web:18575-18596`, §36125).
        let tokens = TokenList::new(if late {
            self.scan_toks(false, false)
        } else {
            self.scan_toks(false, true)
        });
        self.append_whatsit(crate::nodes::Whatsit::Pdf(
            crate::nodes::PdfWhatsit::Literal { late, mode, tokens },
        ));
    }

    /// `@<Implement \\pdfsetmatrix@>` (`pdftex.web:34288`): `scan_pdf_ext_toks`
    /// is `scan_toks(false, true)`, so macros expand at box-construction time
    /// and the rendered token list is parsed at shipout.
    fn do_pdfsetmatrix(&mut self) {
        self.check_pdfoutput("\\pdfsetmatrix");
        if self.done {
            return;
        }
        let tokens = TokenList::new(self.scan_toks(false, true));
        self.append_whatsit(crate::nodes::Whatsit::Pdf(
            crate::nodes::PdfWhatsit::SetMatrix { tokens },
        ));
    }

    fn do_pdfsave(&mut self) {
        self.check_pdfoutput("\\pdfsave");
        if self.done {
            return;
        }
        self.append_whatsit(crate::nodes::Whatsit::Pdf(crate::nodes::PdfWhatsit::Save));
    }

    fn do_pdfrestore(&mut self) {
        self.check_pdfoutput("\\pdfrestore");
        if self.done {
            return;
        }
        self.append_whatsit(crate::nodes::Whatsit::Pdf(
            crate::nodes::PdfWhatsit::Restore,
        ));
    }

    /// `@<Implement \\pdfcolorstack@>` (`pdftex.web:34226`).
    fn do_pdfcolorstack(&mut self) {
        self.check_pdfoutput("\\pdfcolorstack");
        if self.done {
            return;
        }
        self.scan_int();
        let mut stack = self.cur_val.int();
        let used = self.pdf_color.used() as i32;
        if stack >= used {
            self.print_err("Unknown color stack number ");
            self.print_int(stack);
            self.help(&[
                "Allocate and initialize a color stack with \\pdfcolorstackinit.",
                "I'll use default color stack 0 here.",
                "Proceed, with fingers crossed.",
            ]);
            self.error();
            stack = 0;
        }
        if stack < 0 {
            self.print_err("Invalid negative color stack number");
            self.help(&[
                "I'll use default color stack 0 here.",
                "Proceed, with fingers crossed.",
            ]);
            self.error();
            stack = 0;
        }
        let command = if self.scan_keyword("set") {
            Some(crate::nodes::ColorStackCommand::Set)
        } else if self.scan_keyword("push") {
            Some(crate::nodes::ColorStackCommand::Push)
        } else if self.scan_keyword("pop") {
            Some(crate::nodes::ColorStackCommand::Pop)
        } else if self.scan_keyword("current") {
            Some(crate::nodes::ColorStackCommand::Current)
        } else {
            None
        };
        let Some(command) = command else {
            self.print_err("Color stack action is missing");
            self.help(&[
                "The expected actions for \\pdfcolorstack:",
                "    set, push, pop, current",
                "I'll ignore the color stack command.",
            ]);
            self.error();
            return;
        };
        let tokens = match command {
            crate::nodes::ColorStackCommand::Set | crate::nodes::ColorStackCommand::Push => {
                Some(TokenList::new(self.scan_toks(false, true)))
            }
            _ => None,
        };
        self.append_whatsit(crate::nodes::Whatsit::Pdf(
            crate::nodes::PdfWhatsit::ColorStack {
                stack,
                command,
                tokens,
            },
        ));
    }

    /// `@<Implement \\pdfmapfile@>`/`@<Implement \\pdfmapline@>`
    /// (`pdftex.web:35386-35399`): `check_pdfoutput`, one expanded
    /// `scan_pdf_ext_toks`, then `pdfmapfile`/`pdfmapline`.  The map
    /// database is runtime-only; the primitive is not dumped.
    fn do_pdf_map(&mut self, file: bool) {
        let primitive = if file { "\\pdfmapfile" } else { "\\pdfmapline" };
        self.check_pdfoutput(primitive);
        if self.done {
            return;
        }
        let tokens = TokenList::new(self.scan_toks(false, true));
        let argument = self.tokens_to_string(&tokens);
        let suppress = self.eqtb.int_par(PDF_SUPPRESS_WARNING_DUP_MAP_CODE) > 0;
        let events =
            self.pdf_font_cache
                .map_operation_io(&mut self.host, file, &argument, suppress);
        for event in events {
            self.print_map_event(event);
        }
    }

    /// `glyph_to_unicode` (`pdftex.web` §51, 35355-35368): two expanded
    /// general-text arguments converted with `tokens_to_string`.  The update
    /// is immediate and global; `\immediate` before it is harmless because
    /// `do_immediate` backs the non-file extension up.
    fn do_glyph_to_unicode(&mut self) {
        let glyph = TokenList::new(self.scan_toks(false, true));
        let glyph = self.tokens_to_string(&glyph);
        let unistr = TokenList::new(self.scan_toks(false, true));
        let unistr = self.tokens_to_string(&unistr);
        if let Some(warning) = self.pdf.glyph_to_unicode.define(&glyph, &unistr) {
            self.pdftex_warn(&warning.message());
        }
    }

    /// `@<Implement \\pdffontattr@>` (`pdftex.web:35375`): the general-text
    /// argument replaces the font's entire attribute string.  The C array is
    /// not on the save stack, so a group does not restore it.
    fn do_pdffontattr(&mut self) {
        self.check_pdfoutput("\\pdffontattr");
        if self.done {
            return;
        }
        self.scan_font_ident();
        let font = self.cur_val.font().unwrap_or(FontId::NULL);
        if font == FontId::NULL {
            self.pdf_error_scan("font", "invalid font identifier");
            return;
        }
        let tokens = TokenList::new(self.scan_toks(false, true));
        let attr = self.tokens_to_string(&tokens);
        self.pdf_font_attrs.set_attr(font, attr);
    }

    /// `@<Implement \\pdfnobuiltintounicode@>` (`pdftex.web:35407`): one-way
    /// per-font suppression of the `\pdfgentounicode` CMap generator.
    fn do_pdfnobuiltintounicode(&mut self) {
        self.check_pdfoutput("\\pdfnobuiltintounicode");
        if self.done {
            return;
        }
        self.scan_font_ident();
        let font = self.cur_val.font().unwrap_or(FontId::NULL);
        if font == FontId::NULL {
            self.pdf_error_scan("font", "invalid font identifier");
            return;
        }
        self.pdf_font_attrs.set_nobuiltin(font);
    }

    /// `extension` commands owned by this module.  Returns false when the
    /// code belongs to another track (write/openout/backend).
    pub(crate) fn do_pdf_extension(&mut self, code: i32) -> bool {
        match code {
            PDF_OBJ_CODE => {
                self.do_pdfobj();
                true
            }
            PDF_REFOBJ_NODE => {
                self.do_pdfrefobj();
                true
            }
            PDF_XFORM_CODE => {
                self.do_pdfxform();
                true
            }
            PDF_REFXFORM_NODE => {
                self.do_pdfrefxform();
                true
            }
            PDF_XIMAGE_CODE => {
                self.do_pdfximage();
                true
            }
            PDF_REFXIMAGE_NODE => {
                self.do_pdfrefximage();
                true
            }
            PDF_ANNOT_NODE => {
                self.do_pdfannot();
                true
            }
            PDF_START_LINK_NODE => {
                self.do_pdfstartlink();
                true
            }
            PDF_END_LINK_NODE => {
                self.do_pdfendlink();
                true
            }
            PDF_DEST_NODE => {
                self.do_pdfdest();
                true
            }
            PDF_OUTLINE_CODE => {
                self.do_pdfoutline();
                true
            }
            PDF_INFO_CODE => {
                self.do_pdfinfo();
                true
            }
            PDF_CATALOG_CODE => {
                self.do_pdfcatalog();
                true
            }
            PDF_NAMES_CODE => {
                self.do_pdfnames();
                true
            }
            PDF_TRAILER_CODE => {
                self.do_pdftrailer();
                true
            }
            PDF_TRAILER_ID_CODE => {
                self.do_pdftrailerid();
                true
            }
            PDF_LITERAL_NODE => {
                self.do_pdfliteral();
                true
            }
            PDF_COLORSTACK_NODE => {
                self.do_pdfcolorstack();
                true
            }
            PDF_SETMATRIX_NODE => {
                self.do_pdfsetmatrix();
                true
            }
            PDF_SAVE_NODE => {
                self.do_pdfsave();
                true
            }
            PDF_RESTORE_NODE => {
                self.do_pdfrestore();
                true
            }
            PDF_SAVE_POS_NODE => {
                // `@<Implement \pdfsavepos@>` (`pdftex.web:35229`) only
                // appends the whatsit; it has no `check_pdfoutput`, because
                // DVI mode records a shifted position at shipout instead.
                self.append_whatsit(crate::nodes::Whatsit::Pdf(
                    crate::nodes::PdfWhatsit::SavePos,
                ));
                true
            }
            PDF_GLYPH_TO_UNICODE_CODE => {
                self.do_glyph_to_unicode();
                true
            }
            PDF_MAP_FILE_CODE => {
                self.do_pdf_map(true);
                true
            }
            PDF_MAP_LINE_CODE => {
                self.do_pdf_map(false);
                true
            }
            PDF_FONT_EXPAND_CODE => {
                self.read_expand_font();
                true
            }
            PDF_FONT_ATTR_CODE => {
                self.do_pdffontattr();
                true
            }
            PDF_NOBUILTIN_TOUNICODE_CODE => {
                self.do_pdfnobuiltintounicode();
                true
            }
            RESET_TIMER_CODE => {
                let now = self.host.elapsed_now();
                self.pdf.reset_timer(now);
                true
            }
            SET_RANDOM_SEED_CODE => {
                self.scan_int();
                let mut seed = self.cur_val.int();
                if seed < 0 {
                    seed = -seed;
                }
                self.pdf.set_seed(seed);
                true
            }
            PART_TOKEN_NAME_CODE => {
                // pdftex manual §partokenname: replace the token TeX
                // inserts for paragraph endings.  The setting is global.
                loop {
                    self.get_token();
                    if self.cur_cmd != SPACER {
                        break;
                    }
                }
                if self.cur_cs == CsId::NONE {
                    self.print_err("Missing control sequence inserted");
                    self.help(&["Please don't say `\\partokenname{...}'."]);
                    self.error();
                } else {
                    self.par_loc = self.cur_cs;
                }
                true
            }
            _ => false,
        }
    }
}

pub fn register(r: &mut Registry) {
    r.primitive("pdftexversion", LAST_ITEM, PDFTEX_VERSION_CODE);
    r.primitive("pdfelapsedtime", LAST_ITEM, ELAPSED_TIME_CODE);
    r.primitive("pdfshellescape", LAST_ITEM, PDF_SHELL_ESCAPE_CODE);
    r.primitive("pdfrandomseed", LAST_ITEM, RANDOM_SEED_CODE);
    r.primitive("pdflastobj", LAST_ITEM, PDF_LAST_OBJ_CODE);
    r.primitive("pdflastxform", LAST_ITEM, PDF_LAST_XFORM_CODE);
    r.primitive("pdflastximage", LAST_ITEM, PDF_LAST_XIMAGE_CODE);
    r.primitive("pdflastximagepages", LAST_ITEM, PDF_LAST_XIMAGE_PAGES_CODE);
    r.primitive(
        "pdflastximagecolordepth",
        LAST_ITEM,
        PDF_LAST_XIMAGE_COLORDEPTH_CODE,
    );
    r.primitive("pdfximagebbox", CONVERT, PDF_XIMAGE_BBOX_CODE);
    r.primitive("pdflastannot", LAST_ITEM, PDF_LAST_ANNOT_CODE);
    r.primitive("pdflastxpos", LAST_ITEM, PDF_LAST_X_POS_CODE);
    r.primitive("pdflastypos", LAST_ITEM, PDF_LAST_Y_POS_CODE);
    r.primitive("pdfretval", LAST_ITEM, PDF_RETVAL_CODE);
    r.primitive("pdflastlink", LAST_ITEM, PDF_LAST_LINK_CODE);

    r.primitive("pdftexrevision", CONVERT, PDFTEX_REVISION_CODE);
    r.primitive("pdftexbanner", CONVERT, PDFTEX_BANNER_CODE);
    r.primitive("leftmarginkern", CONVERT, LEFT_MARGIN_KERN_CODE);
    r.primitive("rightmarginkern", CONVERT, RIGHT_MARGIN_KERN_CODE);
    r.primitive("pdfxformname", CONVERT, PDF_XFORM_NAME_CODE);
    r.primitive("pdfescapestring", CONVERT, PDF_ESCAPE_STRING_CODE);
    r.primitive("pdfescapename", CONVERT, PDF_ESCAPE_NAME_CODE);
    r.primitive("pdfstrcmp", CONVERT, PDF_STRCMP_CODE);
    r.primitive("pdfescapehex", CONVERT, PDF_ESCAPE_HEX_CODE);
    r.primitive("pdfunescapehex", CONVERT, PDF_UNESCAPE_HEX_CODE);
    r.primitive("pdfcreationdate", CONVERT, PDF_CREATION_DATE_CODE);
    r.primitive("pdffilemoddate", CONVERT, PDF_FILE_MOD_DATE_CODE);
    r.primitive("pdffilesize", CONVERT, PDF_FILE_SIZE_CODE);
    r.primitive("pdfmdfivesum", CONVERT, PDF_MD5_SUM_CODE);
    r.primitive("pdffiledump", CONVERT, PDF_FILE_DUMP_CODE);
    r.primitive("pdfmatch", CONVERT, PDF_MATCH_CODE);
    r.primitive("pdflastmatch", CONVERT, PDF_LAST_MATCH_CODE);
    r.primitive("pdfuniformdeviate", CONVERT, UNIFORM_DEVIATE_CODE);
    r.primitive("pdfnormaldeviate", CONVERT, NORMAL_DEVIATE_CODE);

    r.primitive("pdfcolorstackinit", CONVERT, PDF_COLORSTACK_INIT_CODE);
    r.primitive("pdfobj", EXTENSION, PDF_OBJ_CODE);
    r.primitive("pdfrefobj", EXTENSION, PDF_REFOBJ_NODE);
    r.primitive("pdfxform", EXTENSION, PDF_XFORM_CODE);
    r.primitive("pdfrefxform", EXTENSION, PDF_REFXFORM_NODE);
    r.primitive("pdfximage", EXTENSION, PDF_XIMAGE_CODE);
    r.primitive("pdfrefximage", EXTENSION, PDF_REFXIMAGE_NODE);
    r.primitive("pdfannot", EXTENSION, PDF_ANNOT_NODE);
    r.primitive("pdfstartlink", EXTENSION, PDF_START_LINK_NODE);
    r.primitive("pdfendlink", EXTENSION, PDF_END_LINK_NODE);
    r.primitive("pdfdest", EXTENSION, PDF_DEST_NODE);
    r.primitive("pdfoutline", EXTENSION, PDF_OUTLINE_CODE);
    r.primitive("pdfinfo", EXTENSION, PDF_INFO_CODE);
    r.primitive("pdfcatalog", EXTENSION, PDF_CATALOG_CODE);
    r.primitive("pdfnames", EXTENSION, PDF_NAMES_CODE);
    r.primitive("pdftrailer", EXTENSION, PDF_TRAILER_CODE);
    r.primitive("pdftrailerid", EXTENSION, PDF_TRAILER_ID_CODE);
    r.primitive("pdfliteral", EXTENSION, PDF_LITERAL_NODE);
    r.primitive("pdfcolorstack", EXTENSION, PDF_COLORSTACK_NODE);
    r.primitive("pdfsetmatrix", EXTENSION, PDF_SETMATRIX_NODE);
    r.primitive("pdfsave", EXTENSION, PDF_SAVE_NODE);
    r.primitive("pdfrestore", EXTENSION, PDF_RESTORE_NODE);
    r.primitive("pdfsavepos", EXTENSION, PDF_SAVE_POS_NODE);
    r.primitive("pdffontexpand", EXTENSION, PDF_FONT_EXPAND_CODE);
    r.primitive("pdffontattr", EXTENSION, PDF_FONT_ATTR_CODE);
    r.primitive(
        "pdfnobuiltintounicode",
        EXTENSION,
        PDF_NOBUILTIN_TOUNICODE_CODE,
    );
    r.primitive("pdfresettimer", EXTENSION, RESET_TIMER_CODE);
    r.primitive("pdfsetrandomseed", EXTENSION, SET_RANDOM_SEED_CODE);
    r.primitive("pdfglyphtounicode", EXTENSION, PDF_GLYPH_TO_UNICODE_CODE);
    r.primitive("pdfmapfile", EXTENSION, PDF_MAP_FILE_CODE);
    r.primitive("pdfmapline", EXTENSION, PDF_MAP_LINE_CODE);
    r.primitive("partokenname", EXTENSION, PART_TOKEN_NAME_CODE);

    r.primitive("pdfprimitive", NO_EXPAND, 1);
    r.frozen(FROZEN_PRIMITIVE, "pdfprimitive", IGNORE_SPACES, 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Vm;
    use crate::cmd::{BATCH_MODE, CALL, CONVERT, EXTENSION, LAST_ITEM};
    use crate::ids::TokenList;
    use crate::nodes::{BoxNode, NORMAL};
    use crate::tounicode::GlyphUnicodeValue;

    fn call(vm: &mut Vm, tokens: Vec<Token>) {
        vm.begin_token_list(TokenList::new(tokens), crate::INSERTED);
        vm.cur_cmd = EXTENSION;
        vm.cur_chr = PDF_GLYPH_TO_UNICODE_CODE;
        assert!(vm.do_pdf_extension(PDF_GLYPH_TO_UNICODE_CODE));
    }

    #[test]
    fn margin_kern_primitives_register_the_source_convert_codes() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        for (name, code) in [
            (b"leftmarginkern".as_slice(), LEFT_MARGIN_KERN_CODE),
            (b"rightmarginkern".as_slice(), RIGHT_MARGIN_KERN_CODE),
        ] {
            let cs = vm.eqtb.id_lookup(name);
            assert_eq!(vm.primitive_meaning(cs), Some((CONVERT, code)));
        }
        assert_eq!((LEFT_MARGIN_KERN_CODE, RIGHT_MARGIN_KERN_CODE), (16, 17));
    }

    fn margin_kern_test_box(vm: &mut Vm) -> (NodeId, NodeId, NodeId) {
        let mut chain = Vec::new();
        let mut alloc = |vm: &mut Vm, node| {
            let id = vm.nodes.alloc(node);
            chain.push(id);
            id
        };
        alloc(vm, Node::Penalty { penalty: 0 });
        alloc(
            vm,
            Node::Mark {
                class: 0,
                tokens: TokenList::new(Vec::new()),
            },
        );
        alloc(
            vm,
            Node::Kern {
                width: 0,
                subtype: NORMAL,
            },
        );
        alloc(
            vm,
            Node::Glue {
                spec: GlueSpec::shared_zero(),
                subtype: NORMAL,
                leader: None,
            },
        );
        alloc(vm, Node::HList(BoxNode::empty(0)));
        alloc(vm, Node::Adjust(None));
        alloc(
            vm,
            Node::Disc {
                replace_count: 0,
                pre_break: None,
                post_break: None,
            },
        );
        alloc(
            vm,
            Node::Math {
                subtype: 0,
                width: 0,
            },
        );
        let left_skip = alloc(
            vm,
            Node::Glue {
                spec: GlueSpec {
                    width: 655360,
                    ..GlueSpec::default()
                },
                subtype: LEFT_SKIP_CODE as u8 + 1,
                leader: None,
            },
        );
        let left_margin = alloc(
            vm,
            Node::MarginKern {
                width: -65536,
                font: FontId::NULL,
                character: b'.',
                side: MarginSide::Left,
            },
        );
        let _char = alloc(
            vm,
            Node::Char {
                font: FontId::NULL,
                character: b'A',
            },
        );
        let right_margin = alloc(
            vm,
            Node::MarginKern {
                width: 32768,
                font: FontId::NULL,
                character: b',',
                side: MarginSide::Right,
            },
        );
        alloc(
            vm,
            Node::Glue {
                spec: GlueSpec {
                    width: 327680,
                    ..GlueSpec::default()
                },
                subtype: RIGHT_SKIP_CODE as u8 + 1,
                leader: None,
            },
        );
        let _tail_penalty = alloc(vm, Node::Penalty { penalty: 100 });
        for pair in chain.windows(2) {
            vm.nodes.set_link(pair[0], Some(pair[1]));
        }
        // The tail penalty is after \rightskip, so the right query must skip
        // it through prev_rightmost as well as the skip glue.
        vm.nodes.set_link(left_skip, Some(left_margin));
        let head = chain[0];
        let box_id = vm.nodes.alloc(Node::HList(BoxNode {
            list: Some(head),
            ..BoxNode::empty(0)
        }));
        (box_id, left_margin, right_margin)
    }

    fn query_margin(vm: &mut Vm, code: i32, register: u16) -> Vec<u8> {
        let mut tokens: Vec<Token> = register
            .to_string()
            .into_bytes()
            .into_iter()
            .map(Token::other)
            .collect();
        tokens.push(Token::cs(CsId(FROZEN_RELAX as u32)));
        vm.begin_token_list(TokenList::new(tokens), 0);
        vm.pdf_convert_bytes(code)
    }

    #[test]
    fn margin_kern_queries_skip_nonvisuals_and_read_signed_widths() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let (box_id, left_margin, right_margin) = margin_kern_test_box(&mut vm);
        vm.eqtb.assign_box_reg(0, Some(box_id), true);
        let before_links = (vm.nodes.link(left_margin), vm.nodes.link(right_margin));

        assert_eq!(query_margin(&mut vm, LEFT_MARGIN_KERN_CODE, 0), b"-1.0pt");
        assert_eq!(query_margin(&mut vm, RIGHT_MARGIN_KERN_CODE, 0), b"0.5pt");
        // Both queries are read-only and do not consume or change the box.
        assert_eq!(vm.eqtb.box_regs.get(0), Some(box_id));
        assert_eq!(
            (vm.nodes.link(left_margin), vm.nodes.link(right_margin)),
            before_links
        );

        let empty = vm.nodes.alloc(Node::HList(BoxNode::empty(0)));
        vm.eqtb.assign_box_reg(1, Some(empty), true);
        assert_eq!(query_margin(&mut vm, LEFT_MARGIN_KERN_CODE, 1), b"0pt");
        assert_eq!(query_margin(&mut vm, RIGHT_MARGIN_KERN_CODE, 1), b"0pt");
    }

    #[test]
    fn margin_kern_queries_reject_void_and_vertical_boxes() {
        for vertical in [false, true] {
            let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
            if vertical {
                let box_id = vm.nodes.alloc(Node::VList(BoxNode::empty(0)));
                vm.eqtb.assign_box_reg(3, Some(box_id), true);
            }
            assert_eq!(query_margin(&mut vm, LEFT_MARGIN_KERN_CODE, 3), b"");
            assert_eq!(vm.history, crate::cmd::FATAL_ERROR_STOP);
            assert!(vm.fatal);
            if vertical {
                // The failing query leaves the vbox register intact.
                assert!(vm.eqtb.box_regs.get(3).is_some());
            }
        }
    }

    #[test]
    fn map_primitives_register_the_source_extension_codes() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        for (name, cmd, chr) in [
            (b"pdfmapfile".as_slice(), EXTENSION, PDF_MAP_FILE_CODE),
            (b"pdfmapline".as_slice(), EXTENSION, PDF_MAP_LINE_CODE),
        ] {
            let cs = vm.eqtb.id_lookup(name);
            assert_eq!(vm.primitive_meaning(cs), Some((cmd, chr)));
        }
        assert_eq!((PDF_MAP_FILE_CODE, PDF_MAP_LINE_CODE), (29, 30));
    }

    #[test]
    fn font_attribute_primitives_register_the_source_codes() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        for (name, cmd, chr) in [
            (b"pdffontattr".as_slice(), EXTENSION, PDF_FONT_ATTR_CODE),
            (
                b"pdfnobuiltintounicode".as_slice(),
                EXTENSION,
                PDF_NOBUILTIN_TOUNICODE_CODE,
            ),
        ] {
            let cs = vm.eqtb.id_lookup(name);
            assert_eq!(vm.primitive_meaning(cs), Some((cmd, chr)));
        }
        assert_eq!(PDF_FONT_ATTR_CODE, 27);
        // pdfTeX's public source number is 44, but the native-only
        // `\partokenname` already owns that modifier.  The modifier is not
        // observable; a fresh format stores the primitive by name.
        assert_eq!(PDF_NOBUILTIN_TOUNICODE_CODE, 45);
        assert_eq!(PART_TOKEN_NAME_CODE, 44);
    }

    #[test]
    fn savepos_primitives_register_the_source_codes() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        for (name, cmd, chr) in [
            (b"pdfsavepos".as_slice(), EXTENSION, PDF_SAVE_POS_NODE),
            (b"pdflastxpos".as_slice(), LAST_ITEM, PDF_LAST_X_POS_CODE),
            (b"pdflastypos".as_slice(), LAST_ITEM, PDF_LAST_Y_POS_CODE),
        ] {
            let cs = vm.eqtb.id_lookup(name);
            assert_eq!(vm.primitive_meaning(cs), Some((cmd, chr)));
        }
        assert_eq!(PDF_SAVE_POS_NODE, 23);
        assert_eq!((PDF_LAST_X_POS_CODE, PDF_LAST_Y_POS_CODE), (12, 13));
    }

    #[test]
    fn object_primitives_register_the_source_codes() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        for (name, cmd, chr) in [
            (b"pdfobj".as_slice(), EXTENSION, PDF_OBJ_CODE),
            (b"pdfrefobj".as_slice(), EXTENSION, PDF_REFOBJ_NODE),
            (b"pdflastobj".as_slice(), LAST_ITEM, PDF_LAST_OBJ_CODE),
            (b"pdfretval".as_slice(), LAST_ITEM, PDF_RETVAL_CODE),
        ] {
            let cs = vm.eqtb.id_lookup(name);
            assert_eq!(vm.primitive_meaning(cs), Some((cmd, chr)));
        }
        assert_eq!((PDF_OBJ_CODE, PDF_REFOBJ_NODE), (9, 10));
        assert_eq!((PDF_LAST_OBJ_CODE, PDF_RETVAL_CODE), (7, 14));
    }

    #[test]
    fn form_primitives_register_the_source_codes() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        for (name, cmd, chr) in [
            (b"pdfxform".as_slice(), EXTENSION, PDF_XFORM_CODE),
            (b"pdfrefxform".as_slice(), EXTENSION, PDF_REFXFORM_NODE),
            (b"pdflastxform".as_slice(), LAST_ITEM, PDF_LAST_XFORM_CODE),
            (b"pdfxformname".as_slice(), CONVERT, PDF_XFORM_NAME_CODE),
        ] {
            let cs = vm.eqtb.id_lookup(name);
            assert_eq!(vm.primitive_meaning(cs), Some((cmd, chr)));
        }
        assert_eq!((PDF_XFORM_CODE, PDF_REFXFORM_NODE), (11, 12));
        assert_eq!((PDF_LAST_XFORM_CODE, PDF_XFORM_NAME_CODE), (8, 13));
    }

    #[test]
    fn primitive_registers_with_the_pdftex_extension_code() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let cs = vm.eqtb.id_lookup(b"pdfglyphtounicode");
        assert_eq!(
            vm.primitive_meaning(cs),
            Some((EXTENSION, PDF_GLYPH_TO_UNICODE_CODE))
        );
    }

    #[test]
    fn expanded_arguments_reach_the_global_map() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let g = vm.id_lookup(b"g");
        let v = vm.id_lookup(b"v");
        vm.geq_define(
            g,
            Meaning::new(
                CALL,
                Payload::Macro(TokenList::new(vec![
                    Token::end_match(),
                    Token::letter(b'A'),
                ])),
            ),
        );
        vm.geq_define(
            v,
            Meaning::new(
                CALL,
                Payload::Macro(TokenList::new(vec![
                    Token::end_match(),
                    Token::other(b'0'),
                    Token::other(b'0'),
                    Token::other(b'4'),
                    Token::other(b'1'),
                ])),
            ),
        );
        call(
            &mut vm,
            vec![
                Token::left_brace(),
                Token::cs(g),
                Token::right_brace(),
                Token::left_brace(),
                Token::cs(v),
                Token::right_brace(),
            ],
        );
        assert_eq!(
            vm.pdf.glyph_to_unicode.get(b"A"),
            Some(&GlyphUnicodeValue::Numeric(0x41))
        );
    }

    #[test]
    fn the_update_is_global_across_a_group() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        vm.new_save_level(crate::SIMPLE_GROUP);
        call(
            &mut vm,
            vec![
                Token::left_brace(),
                Token::letter(b'A'),
                Token::right_brace(),
                Token::left_brace(),
                Token::other(b'0'),
                Token::other(b'0'),
                Token::other(b'4'),
                Token::other(b'1'),
                Token::right_brace(),
            ],
        );
        vm.unsave();
        assert_eq!(
            vm.pdf.glyph_to_unicode.get(b"A"),
            Some(&GlyphUnicodeValue::Numeric(0x41))
        );
    }

    #[test]
    fn immediate_before_the_primitive_is_harmless() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        let pdfglyph = vm.id_lookup(b"pdfglyphtounicode");
        vm.begin_token_list(TokenList::new(vec![Token::cs(pdfglyph)]), crate::INSERTED);
        vm.cur_cmd = EXTENSION;
        vm.cur_chr = crate::io::IMMEDIATE_CODE;
        vm.do_extension(false);
        vm.get_x_token();
        assert_eq!(vm.cur_cmd, EXTENSION);
        assert_eq!(vm.cur_chr, PDF_GLYPH_TO_UNICODE_CODE);
    }

    #[test]
    fn invalid_argument_prints_the_pdftex_warning_and_preserves_the_map() {
        let mut vm = Vm::new(BATCH_MODE, true).expect("test startup environment");
        call(
            &mut vm,
            vec![
                Token::left_brace(),
                Token::letter(b'A'),
                Token::right_brace(),
                Token::left_brace(),
                Token::other(b'0'),
                Token::other(b'0'),
                Token::other(b'4'),
                Token::other(b'1'),
                Token::right_brace(),
            ],
        );
        vm.history = crate::cmd::SPOTLESS;
        call(
            &mut vm,
            vec![
                Token::left_brace(),
                Token::letter(b'A'),
                Token::right_brace(),
                Token::left_brace(),
                Token::letter(b'Z'),
                Token::letter(b'Z'),
                Token::letter(b'Z'),
                Token::letter(b'Z'),
                Token::right_brace(),
            ],
        );
        assert_eq!(
            vm.pdf.glyph_to_unicode.get(b"A"),
            Some(&GlyphUnicodeValue::Numeric(0x41))
        );
        assert_eq!(vm.history, crate::cmd::SPOTLESS);
    }
}
