//! TEMPORARY research probe: complete typed in-memory capture of a session VM.
//!
//! This module is compiled only in test builds and is part of the retained
//! snapshot-cost evidence patch, not production code.  It does not serialize
//! or reuse `FormatState`: capture destructures the actual `Vm`/`State` and
//! every owner, so a new field is a compile error until it has an explicit
//! ownership decision.
//!
//! Sharing rules:
//! - `TokenList` is `Rc<[Token]>` and immutable; cloning the handle preserves
//!   the source alias relation without exposing shared mutation.
//! - `FontFace`, `ParsedVf` and packet byte slices are immutable `Rc` payloads.
//! - `CharInfoStore` is `Rc<RefCell<Vec<CharInfo>>>` and *is* mutable.  Its
//!   default `Clone` deep-copies the words; this module adds an identity map so
//!   a source `char_base` alias stays one alias in the captured state.
//! - The session resolver `Arc<Kpse>` is shared.  Kpse owns the immutable
//!   config/database baseline plus `Mutex` memo caches; it has no TeX-visible
//!   mutable state and no output.  The capture does not call `clear_caches`.
//! - The session `Host` must have no native file/stream handle; it is cloned
//!   through `Host::clone_session_host`, which refuses one instead of
//!   dropping it.
//!
//! No omitted owner is silently replaced by a default.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use crate::ids::TokenList;
use crate::Vm;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Boundary {
    EndPreamble,
    AfterFirstShipout,
}

pub(crate) struct Captured {
    pub(crate) boundary: Boundary,
    pub(crate) capture_ms: f64,
    pub(crate) rss_before_kb: u64,
    pub(crate) rss_after_kb: u64,
    pub(crate) hwm_after_kb: u64,
    pub(crate) vm: Result<Vm, String>,
}

struct Probe {
    boundary: Boundary,
    fired: bool,
    captured: Option<Captured>,
}

thread_local! {
    static PROBE: RefCell<Option<Probe>> = const { RefCell::new(None) };
}

/// Arm one capture on the current thread.
pub(crate) fn begin(boundary: Boundary) {
    PROBE.with(|cell| {
        *cell.borrow_mut() = Some(Probe {
            boundary,
            fired: false,
            captured: None,
        });
    });
}

/// Disarm and return the capture, if the boundary was reached.
pub(crate) fn take() -> Option<Captured> {
    PROBE.with(|cell| cell.borrow_mut().take().and_then(|probe| probe.captured))
}

pub(crate) fn pending() -> bool {
    PROBE.with(|cell| cell.borrow().is_some())
}

/// Called at the top of `main_control_loop`, after the token-fetch/reswitch
/// step and before dispatch.  This is a stable interpreter boundary: no
/// dispatcher, page-builder or shipout Rust frame is suspended.  A fetched
/// token (`cur_tok`) and any input-stack continuation are part of the state.
pub(crate) fn at_loop_top(vm: &Vm) {
    let fire = PROBE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(probe) = borrow.as_mut() else {
            return false;
        };
        if probe.fired {
            return false;
        }
        let reached = match probe.boundary {
            Boundary::EndPreamble => end_preamble_reached(vm),
            Boundary::AfterFirstShipout => vm.total_pages >= 1,
        };
        if reached {
            probe.fired = true;
        }
        reached
    });
    if !fire {
        return;
    }
    let start = Instant::now();
    let (rss_before_kb, _) = rss_kb();
    let vm = deep_clone_vm(vm);
    let capture_ms = start.elapsed().as_secs_f64() * 1000.0;
    let (rss_after_kb, hwm_after_kb) = rss_kb();
    PROBE.with(|cell| {
        if let Some(probe) = cell.borrow_mut().as_mut() {
            probe.captured = Some(Captured {
                boundary: probe.boundary,
                capture_ms,
                rss_before_kb,
                rss_after_kb,
                hwm_after_kb,
                vm,
            });
        }
    });
}

/// End-preamble definition (unchanged from the reviewed measurement):
/// the current fetched token is a token from the top-level main source, the
/// main `<job>.aux` has been read to EOF, and no page has been shipped yet.
/// The aux EOF is identified from the retained `FileData` read cursor rather
/// than by replaying the input; the main file is the first session source.
fn end_preamble_reached(vm: &Vm) -> bool {
    if vm.job_name.is_empty() {
        return false;
    }
    let aux_name = format!("{}.aux", vm.job_name);
    let aux_eof = vm.files.iter().any(|file| {
        file.display.ends_with(&aux_name) && file.next >= file.lines.len()
    });
    if vm.total_pages != 0 || !aux_eof {
        return false;
    }
    matches!(vm.cur_input().name, crate::InputName::File(0))
}

/// The complete deep copy.  The destructuring of `Vm` and `State` is
/// deliberately exhaustive: adding a field makes this fail to compile rather
/// than silently omitting a new owner.
pub(crate) fn deep_clone_vm(vm: &Vm) -> Result<Vm, String> {
    let Vm {
        state,
        handlers,
        host,
        loaded_format,
        loaded_format_loaded,
        loaded_checkpoint_tracking,
        ini,
        shell_escape,
        expr_had_error,
        primitive_payload,
        reswitch,
        cancel_boundary,
        disc_stack,
        eqno,
        set_box_allowed,
        scan_toks_head,
        scan_toks_spare,
        pdf_doc,
        pdf_font_cache,
        pdf_font_attrs,
        font_codes,
        font_expand,
        pdf_vf,
        pdf_color,
        pdf_regex,
        pdf_graphics,
        pdf_marks,
        pdf_meta,
        pdf_last_annot,
        pdf_last_link,
        doing_leaders,
        pdf_last_x_pos,
        pdf_last_y_pos,
        pdf_retval,
        pdf_pending_objects,
        pdf_last_ximage_pages,
        pdf_last_ximage_colordepth,
        pdf_warn_pagebox,
        pdf_transparent_page_group,
        pdf_transparent_page_group_written,
        pdf_page_group_val,
        pdf_image_config,
        pdf_form_active,
        pdf_shipping_page,
        pdf_cur_page_height,
        pdf_aborted,
        raw_file_observations,
        raw_file_observation_overflow,
        raw_file_observation_phases,
        loaded_input_reads,
        loaded_input_read_overflow,
        loaded_output_opens,
        loaded_event_seq,
    } = vm;
    Ok(Vm {
        state: deep_clone_state(state),
        handlers: handlers.clone(),
        host: host.clone_session_host()?,
        loaded_format: loaded_format.clone(),
        loaded_format_loaded: *loaded_format_loaded,
        loaded_checkpoint_tracking: *loaded_checkpoint_tracking,
        ini: *ini,
        shell_escape: shell_escape.clone(),
        expr_had_error: *expr_had_error,
        primitive_payload: primitive_payload.clone(),
        reswitch: *reswitch,
        cancel_boundary: *cancel_boundary,
        disc_stack: disc_stack.clone(),
        eqno: eqno.clone(),
        set_box_allowed: *set_box_allowed,
        scan_toks_head: scan_toks_head.clone(),
        scan_toks_spare: scan_toks_spare.clone(),
        pdf_doc: pdf_doc.clone(),
        pdf_font_cache: pdf_font_cache.clone(),
        pdf_font_attrs: pdf_font_attrs.clone(),
        font_codes: font_codes.clone(),
        font_expand: font_expand.clone(),
        pdf_vf: pdf_vf.clone(),
        pdf_color: pdf_color.clone(),
        pdf_regex: pdf_regex.clone(),
        pdf_graphics: pdf_graphics.clone(),
        pdf_marks: pdf_marks.clone(),
        pdf_meta: pdf_meta.clone(),
        pdf_last_annot: *pdf_last_annot,
        pdf_last_link: *pdf_last_link,
        doing_leaders: *doing_leaders,
        pdf_last_x_pos: *pdf_last_x_pos,
        pdf_last_y_pos: *pdf_last_y_pos,
        pdf_retval: *pdf_retval,
        pdf_pending_objects: pdf_pending_objects.clone(),
        pdf_last_ximage_pages: *pdf_last_ximage_pages,
        pdf_last_ximage_colordepth: *pdf_last_ximage_colordepth,
        pdf_warn_pagebox: *pdf_warn_pagebox,
        pdf_transparent_page_group: *pdf_transparent_page_group,
        pdf_transparent_page_group_written: *pdf_transparent_page_group_written,
        pdf_page_group_val: *pdf_page_group_val,
        pdf_image_config: *pdf_image_config,
        pdf_form_active: pdf_form_active.clone(),
        pdf_shipping_page: *pdf_shipping_page,
        pdf_cur_page_height: *pdf_cur_page_height,
        pdf_aborted: *pdf_aborted,
        raw_file_observations: raw_file_observations.clone(),
        raw_file_observation_overflow: *raw_file_observation_overflow,
        raw_file_observation_phases: raw_file_observation_phases.clone(),
        loaded_input_reads: loaded_input_reads.clone(),
        loaded_input_read_overflow: *loaded_input_read_overflow,
        loaded_output_opens: loaded_output_opens.clone(),
        loaded_event_seq: *loaded_event_seq,
    })
}

fn deep_clone_state(state: &crate::State) -> crate::State {
    let crate::State {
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
        cond,
        shown_mode,
        is_in_csname,
        pdf,
        pdf_objects,
        pdf_images,
        pdf_image_data,
        pdf_imports,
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
    crate::State {
        eqtb: eqtb.clone(),
        nodes: nodes.clone(),
        nest: nest.clone(),
        cur_list: cur_list.clone(),
        box_specs: box_specs.clone(),
        box_contexts: box_contexts.clone(),
        depth_threshold: *depth_threshold,
        breadth_max: *breadth_max,
        display_prefix: display_prefix.clone(),
        font_in_short_display: *font_in_short_display,
        fonts: deep_clone_fonts(fonts),
        font_param_tables: font_param_tables.clone(),
        hyph: hyph.clone(),
        param_stack: param_stack.clone(),
        cond: cond.clone(),
        shown_mode: *shown_mode,
        is_in_csname: *is_in_csname,
        pdf: pdf.clone(),
        pdf_objects: pdf_objects.clone(),
        pdf_images: pdf_images.clone(),
        pdf_image_data: pdf_image_data.clone(),
        pdf_imports: pdf_imports.clone(),
        input_stack: input_stack.clone(),
        buffer: buffer.clone(),
        first: *first,
        in_open: *in_open,
        files: files.clone(),
        pseudo_files: pseudo_files.clone(),
        read_open: *read_open,
        open_parens: *open_parens,
        force_eof: *force_eof,
        par_loc: *par_loc,
        temp_head: temp_head.clone(),
        pstack: pstack.clone(),
        cur_val: cur_val.clone(),
        cur_order: *cur_order,
        radix: *radix,
        align_state: *align_state,
        align_stack: align_stack.clone(),
        preamble: *preamble,
        cur_align: *cur_align,
        cur_span: *cur_span,
        cur_loop: *cur_loop,
        cur_head: *cur_head,
        cur_tail: *cur_tail,
        scanner_status: *scanner_status,
        warning_index: *warning_index,
        long_state: *long_state,
        name_in_progress: *name_in_progress,
        cur_cmd: *cur_cmd,
        cur_chr: *cur_chr,
        cur_cs: *cur_cs,
        cur_tok: *cur_tok,
        mode: *mode,
        interaction: *interaction,
        history: *history,
        error_count: *error_count,
        help_line: help_line.clone(),
        help_ptr: *help_ptr,
        use_err_help: *use_err_help,
        long_help_seen: *long_help_seen,
        deletions_allowed: *deletions_allowed,
        done: *done,
        fatal: *fatal,
        selector: *selector,
        old_setting: *old_setting,
        term_offset: *term_offset,
        file_offset: *file_offset,
        tally: *tally,
        max_print_line: *max_print_line,
        error_line: *error_line,
        half_error_line: *half_error_line,
        trick_buf: trick_buf.clone(),
        trick_count: *trick_count,
        first_count: *first_count,
        string_buf: string_buf.clone(),
        context_l: *context_l,
        log_name: log_name.clone(),
        log_opened: *log_opened,
        job_name: job_name.clone(),
        format_ident: format_ident.clone(),
        first_input_line: first_input_line.clone(),
        etex: *etex,
        startup_done: *startup_done,
        after_token: *after_token,
        dead_cycles: *dead_cycles,
        total_pages: *total_pages,
        output_active: *output_active,
        pack_begin_line: *pack_begin_line,
        adjust_active: *adjust_active,
        adjust_head: *adjust_head,
        adjust_tail: *adjust_tail,
        page_head: *page_head,
        page_tail: *page_tail,
        page_contents: *page_contents,
        page_goal: *page_goal,
        page_total: *page_total,
        page_depth: *page_depth,
        page_stretch: *page_stretch,
        page_shrink: *page_shrink,
        page_max_depth: *page_max_depth,
        best_page_break: *best_page_break,
        least_page_cost: *least_page_cost,
        best_size: *best_size,
        page_ins: page_ins.clone(),
        hold_head: *hold_head,
        hold_tail: *hold_tail,
        top_mark: top_mark.clone(),
        first_mark: first_mark.clone(),
        bot_mark: bot_mark.clone(),
        mark_classes: mark_classes.clone(),
        insert_stack: insert_stack.clone(),
        last_penalty: *last_penalty,
        last_kern: *last_kern,
        last_glue: *last_glue,
        last_node_type: *last_node_type,
        last_badness: *last_badness,
        insert_penalties: *insert_penalties,
        mag_set: *mag_set,
        split_first_mark: split_first_mark.clone(),
        split_bot_mark: split_bot_mark.clone(),
    }
}

/// Clone the font vector while preserving source `char_base` alias identity.
/// A real TFM keeps an independent store; an automatically expanded font
/// shares its base's store, and that relation must survive capture.
fn deep_clone_fonts(fonts: &[crate::fonts::FontInfo]) -> Vec<crate::fonts::FontInfo> {
    let mut aliases: HashMap<usize, crate::fonts::CharInfoStore> = HashMap::new();
    fonts
        .iter()
        .map(|font| {
            let mut copy = font.clone();
            let identity = font.char_info.identity();
            match aliases.get(&identity) {
                Some(store) => copy.char_info = store.shared(),
                None => {
                    let store = copy.char_info.clone();
                    aliases.insert(identity, store);
                }
            }
            copy
        })
        .collect()
}

/// Per-owner clone samples for the research ranking.  This is a diagnostic,
/// not part of the capture path: each group is cloned and dropped once.
pub(crate) fn owner_clone_sample(vm: &Vm) -> Vec<(&'static str, f64)> {
    fn ms<T>(f: impl FnOnce() -> T) -> f64 {
        let start = Instant::now();
        let value = f();
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        drop(value);
        elapsed
    }
    vec![
        ("eqtb", ms(|| vm.state.eqtb.clone())),
        ("nodes", ms(|| vm.state.nodes.clone())),
        ("fonts", ms(|| deep_clone_fonts(&vm.state.fonts))),
        ("font_param_tables", ms(|| vm.state.font_param_tables.clone())),
        ("files", ms(|| vm.state.files.clone())),
        ("hyph", ms(|| vm.state.hyph.clone())),
        ("pdf_objects", ms(|| vm.state.pdf_objects.clone())),
        ("pdf_images", ms(|| vm.state.pdf_images.clone())),
        ("pdf_imports", ms(|| vm.state.pdf_imports.clone())),
        ("pdf_doc", ms(|| vm.pdf_doc.clone())),
        ("pdf_font_cache", ms(|| vm.pdf_font_cache.clone())),
        (
            "pdf_runtime_stores",
            ms(|| {
                (
                    vm.pdf_font_attrs.clone(),
                    vm.font_codes.clone(),
                    vm.font_expand.clone(),
                    vm.pdf_vf.clone(),
                    vm.pdf_color.clone(),
                    vm.pdf_regex.clone(),
                    vm.pdf_graphics.clone(),
                    vm.pdf_marks.clone(),
                    vm.pdf_meta.clone(),
                )
            }),
        ),
        (
            "input_state",
            ms(|| {
                (
                    vm.state.input_stack.clone(),
                    vm.state.buffer.clone(),
                    vm.state.param_stack.clone(),
                    vm.state.pstack.clone(),
                    vm.state.cond.clone(),
                    vm.state.align_stack.clone(),
                    vm.state.box_specs.clone(),
                    vm.state.box_contexts.clone(),
                )
            }),
        ),
        ("host_layer", ms(|| vm.host.clone_session_host().expect("session host"))),
        (
            "raw_ledgers",
            ms(|| {
                (
                    vm.raw_file_observations.clone(),
                    vm.raw_file_observation_phases.clone(),
                    vm.loaded_input_reads.clone(),
                    vm.loaded_output_opens.clone(),
                )
            }),
        ),
    ]
}

/// A focused digest of the mutable graph, used only to show that one branch's
/// mutation did not alter the retained snapshot.  It is not a serialization
/// and not a completeness proof; branch output equality is the semantic test.
pub(crate) fn fingerprint(vm: &Vm) -> String {
    let layer = vm.host.journal().map(|journal| journal.events().len());
    let inputs: Vec<(usize, usize, usize, usize)> = vm
        .input_stack
        .iter()
        .map(|level| {
            (
                level.start,
                level.loc,
                level.limit,
                level.list.len(),
            )
        })
        .collect();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    use std::hash::{Hash, Hasher};
    vm.job_name.hash(&mut hasher);
    vm.total_pages.hash(&mut hasher);
    vm.cur_cmd.hash(&mut hasher);
    vm.cur_chr.hash(&mut hasher);
    vm.cur_tok.hash(&mut hasher);
    vm.mode.hash(&mut hasher);
    vm.history.hash(&mut hasher);
    vm.fatal.hash(&mut hasher);
    vm.nodes.live_count().hash(&mut hasher);
    vm.eqtb.meanings.len().hash(&mut hasher);
    vm.eqtb.save_stack.len().hash(&mut hasher);
    vm.state.files.len().hash(&mut hasher);
    vm.state.fonts.len().hash(&mut hasher);
    vm.state.pdf_objects.runtime_is_empty().hash(&mut hasher);
    vm.pdf_doc.as_ref().map_or(0, |doc| doc.page_count()).hash(&mut hasher);
    inputs.hash(&mut hasher);
    layer.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

pub(crate) fn rss_kb() -> (u64, u64) {
    let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let mut rss = 0;
    let mut hwm = 0;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            rss = rest.trim().split_whitespace().next().unwrap_or("0").parse().unwrap_or(0);
        } else if let Some(rest) = line.strip_prefix("VmHWM:") {
            hwm = rest.trim().split_whitespace().next().unwrap_or("0").parse().unwrap_or(0);
        }
    }
    (rss, hwm)
}

/// The pending control token list and input stack are the continuation.
/// This helper exists only to keep the retained module explicit about it.
#[allow(dead_code)]
pub(crate) fn pending_tokens(vm: &Vm) -> (Option<TokenList>, usize) {
    (vm.after_token.map(|token| TokenList::new(vec![token])), vm.input_stack.len())
}
