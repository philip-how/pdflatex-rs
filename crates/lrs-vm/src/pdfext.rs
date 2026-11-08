//! pdfTeX's non-backend expandable primitives and utilities.
//!
//! String conversions are implemented in `pdfutil`; this module registers
//! them, the random-number and timer commands, and `\pdfprimitive`.

use crate::cmd::*;
use crate::eqtb::*;
use crate::ids::*;
use crate::registry::Registry;
use crate::token::*;
use crate::Vm;

// `last_item` codes (`pdftex.web` §51).
pub const PDFTEX_VERSION_CODE: i32 = 6;
pub const ELAPSED_TIME_CODE: i32 = 16;
pub const PDF_SHELL_ESCAPE_CODE: i32 = 17;
pub const RANDOM_SEED_CODE: i32 = 18;

// `convert` codes (`pdftex.web` §50).
pub const PDFTEX_REVISION_CODE: i32 = 7;
pub const PDFTEX_BANNER_CODE: i32 = 8;
pub const PDF_ESCAPE_STRING_CODE: i32 = 14;
pub const PDF_ESCAPE_NAME_CODE: i32 = 15;
pub const PDF_STRCMP_CODE: i32 = 18;
pub const PDF_ESCAPE_HEX_CODE: i32 = 20;
pub const PDF_UNESCAPE_HEX_CODE: i32 = 21;
pub const PDF_CREATION_DATE_CODE: i32 = 22;
pub const PDF_FILE_MOD_DATE_CODE: i32 = 23;
pub const PDF_FILE_SIZE_CODE: i32 = 24;
pub const PDF_MD5_SUM_CODE: i32 = 25;
pub const PDF_FILE_DUMP_CODE: i32 = 26;
pub const UNIFORM_DEVIATE_CODE: i32 = 29;
pub const NORMAL_DEVIATE_CODE: i32 = 30;

// `extension` codes (`pdftex.web` §51).
pub const RESET_TIMER_CODE: i32 = 33;
pub const SET_RANDOM_SEED_CODE: i32 = 35;
/// `pdf_glyph_to_unicode_code` (`pdftex.web` §51, 33802).
pub const PDF_GLYPH_TO_UNICODE_CODE: i32 = 39;
/// pdftex manual §partokenname (1.40.24).
pub const PART_TOKEN_NAME_CODE: i32 = 40;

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

    /// Scan the argument of a `convert` command and return its result bytes
    /// (`pdftex.web` §50 `conv_toks`).
    pub(crate) fn pdf_convert_bytes(&mut self, c: i32) -> Vec<u8> {
        use crate::pdfutil;
        match c {
            PDFTEX_REVISION_CODE => pdfutil::PDFTEX_REVISION.as_bytes().to_vec(),
            PDFTEX_BANNER_CODE => pdfutil::PDFTEX_BANNER.as_bytes().to_vec(),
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
            PDF_CREATION_DATE_CODE => pdfutil::creation_date(&self.pdf, &self.host).into_bytes(),
            PDF_FILE_MOD_DATE_CODE => {
                let list = TokenList::new(self.scan_toks(false, true));
                let s = self.tokens_to_string(&list);
                let name = String::from_utf8_lossy(&s).into_owned();
                match pdfutil::find_input(&name) {
                    Some(path) => pdfutil::file_mod_date(&self.pdf, &self.host, &path).into_bytes(),
                    None => Vec::new(),
                }
            }
            PDF_FILE_SIZE_CODE => {
                let list = TokenList::new(self.scan_toks(false, true));
                let s = self.tokens_to_string(&list);
                let name = String::from_utf8_lossy(&s).into_owned();
                pdfutil::file_size(&name)
                    .map(|n| n.to_string().into_bytes())
                    .unwrap_or_default()
            }
            PDF_MD5_SUM_CODE => {
                let file = self.scan_keyword("file");
                let list = TokenList::new(self.scan_toks(false, true));
                let s = self.tokens_to_string(&list);
                if file {
                    let name = String::from_utf8_lossy(&s).into_owned();
                    pdfutil::md5_file(&name).unwrap_or_default()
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
                pdfutil::file_dump(&name, offset, length).unwrap_or_default()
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

    /// `extension` commands owned by this module.  Returns false when the
    /// code belongs to another track (write/openout/backend).
    pub(crate) fn do_pdf_extension(&mut self, code: i32) -> bool {
        match code {
            PDF_GLYPH_TO_UNICODE_CODE => {
                self.do_glyph_to_unicode();
                true
            }
            RESET_TIMER_CODE => {
                self.pdf.reset_timer(crate::host::Host::now_parts());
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

    r.primitive("pdftexrevision", CONVERT, PDFTEX_REVISION_CODE);
    r.primitive("pdftexbanner", CONVERT, PDFTEX_BANNER_CODE);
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
    r.primitive("pdfuniformdeviate", CONVERT, UNIFORM_DEVIATE_CODE);
    r.primitive("pdfnormaldeviate", CONVERT, NORMAL_DEVIATE_CODE);

    r.primitive("pdfresettimer", EXTENSION, RESET_TIMER_CODE);
    r.primitive("pdfsetrandomseed", EXTENSION, SET_RANDOM_SEED_CODE);
    r.primitive("pdfglyphtounicode", EXTENSION, PDF_GLYPH_TO_UNICODE_CODE);
    r.primitive("partokenname", EXTENSION, PART_TOKEN_NAME_CODE);

    r.primitive("pdfprimitive", NO_EXPAND, 1);
    r.frozen(FROZEN_PRIMITIVE, "pdfprimitive", IGNORE_SPACES, 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmd::{BATCH_MODE, CALL, EXTENSION};
    use crate::ids::TokenList;
    use crate::tounicode::GlyphUnicodeValue;
    use crate::Vm;

    fn call(vm: &mut Vm, tokens: Vec<Token>) {
        vm.begin_token_list(TokenList::new(tokens), crate::INSERTED);
        vm.cur_cmd = EXTENSION;
        vm.cur_chr = PDF_GLYPH_TO_UNICODE_CODE;
        assert!(vm.do_pdf_extension(PDF_GLYPH_TO_UNICODE_CODE));
    }

    #[test]
    fn primitive_registers_with_the_pdftex_extension_code() {
        let mut vm = Vm::new(BATCH_MODE, true);
        let cs = vm.eqtb.id_lookup(b"pdfglyphtounicode");
        assert_eq!(
            vm.primitive_meaning(cs),
            Some((EXTENSION, PDF_GLYPH_TO_UNICODE_CODE))
        );
    }

    #[test]
    fn expanded_arguments_reach_the_global_map() {
        let mut vm = Vm::new(BATCH_MODE, true);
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
        let mut vm = Vm::new(BATCH_MODE, true);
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
        let mut vm = Vm::new(BATCH_MODE, true);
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
        let mut vm = Vm::new(BATCH_MODE, true);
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
        assert_eq!(vm.history, crate::cmd::WARNING_ISSUED);
    }
}
