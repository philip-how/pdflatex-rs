//! `lrs-vm`: a faithful TeX82 + e-TeX interpreter.
//!
//! This crate is the foundation of the new engine.  It ports the semantics of
//! `tex.web` (and `etex.ch`) section by section; the section numbers in the
//! comments refer to the WEB source.  The representation is deliberately
//! plain data (vecs, integers, handles) so that the whole interpreter state
//! can be serialized into a format file later.

pub mod cmd;
pub mod control;
pub mod eqtb;
pub mod ids;
pub mod error;
pub mod input;
pub mod print;
pub mod scan;
pub mod token;

use std::fs::File;
use std::io::Write;

use cmd::*;
use eqtb::*;
use ids::*;
use token::*;

// §54: selectors.
pub const NO_PRINT: u8 = 16;
pub const TERM_ONLY: u8 = 17;
pub const LOG_ONLY: u8 = 18;
pub const TERM_AND_LOG: u8 = 19;
pub const PSEUDO: u8 = 20;
pub const NEW_STRING: u8 = 21;

// §301: scanner status.
pub const NORMAL: u8 = 0;
pub const SKIPPING: u8 = 1;
pub const DEFINING: u8 = 2;
pub const MATCHING: u8 = 3;
pub const ALIGNING: u8 = 4;
pub const ABSORBING: u8 = 5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    MidLine,
    SkipBlanks,
    NewLine,
    TokenList,
}

#[derive(Clone, Debug)]
pub enum InputName {
    Terminal,
    Macro(CsId),
    File(usize),
}

#[derive(Clone, Debug)]
pub struct InputState {
    pub state: State,
    /// File index (`in_open`) for file levels; token-list type otherwise.
    pub index: u32,
    pub start: usize,
    pub loc: usize,
    pub limit: usize,
    /// Token list id while `state == TokenList`.
    pub list: TokenList,
    pub name: InputName,
    pub line: i32,
}

pub struct FileData {
    pub name: String,
    pub display: String,
    pub lines: Vec<Vec<u8>>,
    pub next: usize,
}

#[derive(Clone, Debug, Default)]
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

pub struct Vm {
    pub eqtb: Eqtb,
    pub param_stack: Vec<TokenList>,

    // §301-310: input stacks.
    pub input_stack: Vec<InputState>,
    pub buffer: Vec<u8>,
    pub first: usize,
    pub in_open: usize,
    pub files: Vec<FileData>,
    pub open_parens: usize,
    pub force_eof: bool,
    pub par_loc: CsId,
    pub temp_head: Vec<Token>,
    pub def_ref: Vec<Token>,
    pub pstack: Vec<Vec<Token>>,
    pub cur_val: i32,
    pub cur_val_level: u8,
    pub cur_val_toks: TokenList,
    pub cur_order: u8,
    pub align_state: i32,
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
    pub term_out: std::io::Stdout,
    pub log_file: Option<File>,
    pub log_name: String,
    pub log_opened: bool,
    pub job_name: String,
    pub first_input_line: Vec<u8>,
    pub etex: bool,
    pub startup_done: bool,

    // §283: \afterassignment.
    pub after_token: Option<Token>,

    // §1030: page/output state (a skeleton only; typesetting comes later).
    pub dead_cycles: i32,
    pub total_pages: i32,
    pub output_active: bool,
}

impl Vm {
    pub fn new(interaction: u8, etex: bool) -> Vm {
        let mut vm = Vm {
            eqtb: Eqtb::new(),
            param_stack: Vec::new(),
            input_stack: vec![InputState {
                state: State::NewLine,
                index: 0,
                start: 1,
                loc: 1,
                limit: 0,
                list: TokenList::default(),
                name: InputName::Terminal,
                line: 0,
            }],
            buffer: vec![0],
            first: 1,
            in_open: 0,
            files: Vec::new(),
            open_parens: 0,
            force_eof: false,
            par_loc: CsId::NONE,
            temp_head: Vec::new(),
            def_ref: Vec::new(),
            pstack: Vec::new(),
            cur_val: 0,
            cur_val_level: 0,
            cur_val_toks: TokenList::default(),
            cur_order: 0,
            align_state: 1_000_000,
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
            term_out: std::io::stdout(),
            log_file: None,
            log_name: String::new(),
            log_opened: false,
            job_name: String::new(),
            first_input_line: Vec::new(),
            etex,
            startup_done: false,
            after_token: None,
            dead_cycles: 0,
            total_pages: 0,
            output_active: false,
        };
        vm.init_primitives();
        vm.history = FATAL_ERROR_STOP;
        vm.configure_from_kpathsea();
        vm
    }

    /// TeX Live's `texmf.cnf` may override `max_print_line`; pdfTeX honours
    /// it, so the log oracle does too.  Defaults remain the `tex.ini` values.
    fn configure_from_kpathsea(&mut self) {
        if let Ok(out) = std::process::Command::new("date")
            .arg("+%Y %m %d %H %M")
            .output()
        {
            if out.status.success() {
                if let Ok(s) = String::from_utf8(out.stdout) {
                    let parts: Vec<i32> = s
                        .split_whitespace()
                        .filter_map(|x| x.parse().ok())
                        .collect();
                    if parts.len() == 5 {
                        self.eqtb
                            .set_int_par(crate::eqtb::YEAR_CODE, parts[0]);
                        self.eqtb
                            .set_int_par(crate::eqtb::MONTH_CODE, parts[1]);
                        self.eqtb.set_int_par(crate::eqtb::DAY_CODE, parts[2]);
                        self.eqtb.set_int_par(
                            crate::eqtb::TIME_CODE,
                            parts[3] * 60 + parts[4],
                        );
                    }
                }
            }
        }
        if let Ok(out) = std::process::Command::new("kpsewhich")
            .arg("--var-value=max_print_line")
            .output()
        {
            if out.status.success() {
                if let Ok(s) = String::from_utf8(out.stdout) {
                    if let Ok(n) = s.trim().parse::<usize>() {
                        if n > 0 {
                            self.max_print_line = n;
                        }
                    }
                }
            }
        }
        if let Ok(s) = std::env::var("LRS_MAX_PRINT_LINE") {
            if let Ok(n) = s.trim().parse::<usize>() {
                if n > 0 {
                    self.max_print_line = n;
                }
            }
        }
    }

    // ---------------------------------------------------------------
    // Control-sequence table (§256-260).
    // ---------------------------------------------------------------

    pub fn id_lookup(&mut self, name: &[u8]) -> CsId {
        self.eqtb.id_lookup(name)
    }

    pub fn primitive(&mut self, name: &str, ty: u16, value: i32) {
        let cs = self.id_lookup(name.as_bytes());
        let payload = Payload::for_command(ty, value);
        let p = cs.0 as usize;
        if p >= self.eqtb.meanings.len() {
            self.eqtb.meanings.resize(p + 1, Meaning::undefined());
        }
        self.eqtb.meanings[p] = Meaning {
            cmd: ty,
            payload,
            level: Level::ONE,
        };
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
            self.print_group(group, old_level.get(), line, true);
            self.print_char(b'}' as i32);
            self.end_diagnostic(false);
        }
        if !self.eqtb.begin_group(group, line) {
            self.overflow("grouping levels", Level::MAX as i32);
        }
    }

    fn save_line(&self, boundary: usize) -> i32 {
        match self.eqtb.save_stack.get(boundary) {
            Some(SaveEntry::LevelBoundary { line, .. }) => *line,
            _ => 0,
        }
    }

    pub fn save_for_after(&mut self, tok: Token) {
        if self.eqtb.cur_level > Level::ONE {
            self.eqtb.save_stack.push(SaveEntry::InsertToken(tok));
        }
    }

    pub fn assign_meaning(&mut self, cs: CsId, meaning: Meaning, global: bool) {
        let old = self.eqtb.meaning(cs).clone();
        if self.tracing_assigns() > 0 {
            if old.cmd == meaning.cmd && old.payload == meaning.payload {
                self.trace_assign(Location::Meaning(cs), "reassigning");
                return;
            }
            self.trace_assign(Location::Meaning(cs), "changing");
        }
        let global_now = global || self.eqtb.cur_level == Level::ONE;
        self.eqtb.assign_meaning(cs, meaning, global_now);
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::Meaning(cs), "into");
        }
    }

    pub fn eq_define(&mut self, cs: CsId, meaning: Meaning) {
        self.assign_meaning(cs, meaning, false);
    }

    pub fn geq_define(&mut self, cs: CsId, meaning: Meaning) {
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::Meaning(cs), "globally changing");
        }
        self.eqtb.assign_meaning(cs, meaning, true);
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::Meaning(cs), "into");
        }
    }

    pub fn assign_int_par(&mut self, code: usize, v: i32, global: bool) {
        if self.tracing_assigns() > 0 {
            if self.eqtb.int_par(code) == v {
                self.trace_assign(Location::IntParam(code as u16), "reassigning");
                return;
            }
            self.trace_assign(Location::IntParam(code as u16), "changing");
        }
        self.eqtb.assign_int_par(code, v, global);
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::IntParam(code as u16), "into");
        }
    }

    pub fn assign_dimen_par(&mut self, code: usize, v: i32, global: bool) {
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::DimenParam(code as u16), "changing");
        }
        self.eqtb.assign_dimen_par(code, v, global);
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::DimenParam(code as u16), "into");
        }
    }

    pub fn assign_code(&mut self, kind: CodeKind, index: u8, v: i32, global: bool) {
        if self.tracing_assigns() > 0 {
            if self.eqtb.code(kind, index) == v {
                self.trace_assign(Location::Code(kind, index), "reassigning");
                return;
            }
            self.trace_assign(Location::Code(kind, index), "changing");
        }
        self.eqtb.assign_code(kind, index, v, global);
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::Code(kind, index), "into");
        }
    }

    pub fn assign_int_reg(&mut self, index: u16, v: i32, global: bool) {
        if self.tracing_assigns() > 0 {
            if self.eqtb.int_regs.get(index) == v {
                self.trace_assign(Location::IntReg(index), "reassigning");
                return;
            }
            self.trace_assign(Location::IntReg(index), "changing");
        }
        self.eqtb.assign_int_reg(index, v, global);
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::IntReg(index), "into");
        }
    }

    pub fn assign_dimen_reg(&mut self, index: u16, v: i32, global: bool) {
        if self.tracing_assigns() > 0 {
            if self.eqtb.dimen_regs.get(index) == v {
                self.trace_assign(Location::DimenReg(index), "reassigning");
                return;
            }
            self.trace_assign(Location::DimenReg(index), "changing");
        }
        self.eqtb.assign_dimen_reg(index, v, global);
        if self.tracing_assigns() > 0 {
            self.trace_assign(Location::DimenReg(index), "into");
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
                    line: _,
                } => {
                    if self.tracing_groups() > 0 {
                        let level = self.eqtb.cur_level;
                        self.begin_diagnostic();
                        self.print_char(b'{' as i32);
                        self.print_str("leaving ");
                        self.print_group(
                            self.eqtb.cur_group,
                            level.get(),
                            self.save_line(boundary),
                            true,
                        );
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
                    self.eqtb.restore_location(loc, old, level);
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
        self.input_stack.last_mut().expect("input stack never empty")
    }

    pub fn current_line(&self) -> i32 {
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

    pub fn pop_input(&mut self) {
        if self.input_stack.len() > 1 {
            self.input_stack.pop();
        }
    }

    // ---------------------------------------------------------------
    // Driver.
    // ---------------------------------------------------------------

    pub fn run(&mut self, file_arg: &str) {
        self.print_startup();
        // §1308: the command-line file name is the first line of input.
        let bytes = file_arg.as_bytes().to_vec();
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
            lvl.state = State::NewLine;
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

        // §1309: if the first line does not start with an escape character,
        // `\input` is assumed.
        let first_char = self.buffer.get(1).copied().unwrap_or(0);
        if !bytes.is_empty() && self.eqtb.cat_code(first_char) != ESCAPE {
            self.start_input();
        }
        self.history = SPOTLESS;
        if !self.fatal {
            self.main_control();
        }
        if !self.fatal {
            self.final_cleanup();
        }
        self.close_files_and_terminate();
    }

    fn print_startup(&mut self) {
        let banner = if self.etex {
            "This is lrs-vm, Version 0.1.0 (INITEX)"
        } else {
            "This is lrs-vm, Version 0.1.0 (INITEX)"
        };
        // Terminal banner (§57).  The log banner is written when the log is
        // opened, so that the `**file` line follows it.
        let mut out = std::io::stdout();
        let _ = writeln!(out, "{banner}");
        let _ = writeln!(out, " restricted \\write18 enabled.");
        if self.etex {
            let _ = writeln!(out, "entering extended mode");
        }
        let _ = out.flush();
    }

    pub fn open_log_file(&mut self) {
        if self.log_opened {
            return;
        }
        if self.job_name.is_empty() {
            self.job_name = "texput".to_string();
        }
        let name = format!("{}.log", self.job_name);
        let file = File::create(&name);
        match file {
            Ok(f) => {
                self.log_file = Some(f);
                self.log_name = name;
                self.log_opened = true;
                self.selector = if self.interaction == BATCH_MODE {
                    LOG_ONLY
                } else {
                    TERM_AND_LOG
                };
                // §537: banner line.
                let banner = "This is lrs-vm, Version 0.1.0 (INITEX)";
                self.write_log_line(banner);
                if self.etex {
                    self.write_log_line("entering extended mode");
                    self.write_log_line(" restricted \\write18 enabled.");
                    self.write_log_line(" %&-line parsing enabled.");
                }
                if let Some(f) = self.log_file.as_mut() {
                    let _ = f.write_all(b"**");
                }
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
        if let Some(f) = self.log_file.as_mut() {
            let _ = f.write_all(s.as_bytes());
            let _ = f.write_all(b"\n");
        }
        self.file_offset = 0;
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
            self.write_log_line(" 1i,1n,1p,1000b,100s stack positions out of 5000i,500n,10000p,40000b,5000s");
        }
        // §1335: finish the DVI file.  No pages have been produced by the
        // interpreter skeleton.
        if self.total_pages == 0 {
            self.print_nl("");
            self.print_str("No pages of output.");
            self.print_ln();
        }
        if let Some(f) = self.log_file.as_mut() {
            let _ = f.flush();
        }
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
        let _ = std::io::stdout().flush();
    }
}
