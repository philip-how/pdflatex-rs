//! TEMPORARY research support for the unread-suffix edit proof.
//!
//! This module is test-only.  It reuses the audited complete deep-copy
//! prototype in [`crate::deepsnap`] and adds a deliberately narrow admission
//! for a **fixture-controlled** unread main-source suffix edit.  It is not a
//! dependency validator, a public edit API, or a production snapshot path.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::{Hash, Hasher};
use std::path::Path;

use crate::ids::TokenList;
use crate::session::JournalEvent;
use crate::Vm;

#[derive(Clone, Copy, Debug)]
pub(crate) struct EditPlan {
    pub(crate) file_index: usize,
    /// First main `FileData` line that is wholly unread.  Lines `0..next`
    /// include every consumed line and the line currently held in the input
    /// buffer; they are never changed.
    pub(crate) next: usize,
    /// Exact raw byte prefix length in the original on-disk source that
    /// corresponds to lines `0..next`.
    pub(crate) raw_prefix_len: usize,
    pub(crate) old_suffix_lines: usize,
    pub(crate) new_suffix_lines: usize,
}

fn identity_xord() -> [u8; 256] {
    let mut xord = [0u8; 256];
    for (i, slot) in xord.iter_mut().enumerate() {
        *slot = i as u8;
    }
    xord
}

/// The main source is the first `FileData` and keeps file index 0 for the
/// whole job.  It must still be open and have a buffered line.
pub(crate) fn main_file_index(vm: &Vm) -> Result<usize, String> {
    let open = vm
        .input_stack
        .iter()
        .any(|level| matches!(level.name, crate::InputName::File(0)));
    if !open {
        return Err("main File(0) is not on the input stack".into());
    }
    let file = vm
        .files
        .get(0)
        .ok_or_else(|| "main FileData(0) is missing".to_string())?;
    if file.next == 0 {
        return Err("main FileData has no buffered/consumed line".into());
    }
    if file.next > file.lines.len() {
        return Err(format!(
            "main FileData cursor {} exceeds {} lines",
            file.next,
            file.lines.len()
        ));
    }
    Ok(0)
}

/// Cursor/token checks shared by every edit attempt.  A malformed snapshot is
/// refused before any branch output can be produced.
pub(crate) fn validate_continuation(vm: &Vm) -> Result<usize, String> {
    if vm.done {
        return Err("interpreter already reports done".into());
    }
    if vm.fatal {
        return Err("interpreter already reports fatal".into());
    }
    if vm.reswitch {
        return Err("pending-token reswitch flag was already set at capture".into());
    }
    let file_index = main_file_index(vm)?;
    let file = &vm.files[file_index];
    if file.next >= file.lines.len() {
        return Err(format!(
            "no unread main suffix: cursor {} of {} lines",
            file.next,
            file.lines.len()
        ));
    }
    for (level_index, level) in vm.input_stack.iter().enumerate() {
        if !matches!(
            level.name,
            crate::InputName::File(_) | crate::InputName::Read(_) | crate::InputName::Pseudo(_)
        ) {
            continue;
        }
        if level.loc > level.limit.saturating_add(1) {
            return Err(format!(
                "input level {level_index} has loc {} beyond limit {}",
                level.loc, level.limit
            ));
        }
        if level.limit >= vm.buffer.len() {
            return Err(format!(
                "input level {level_index} has limit {} beyond buffer {}",
                level.limit,
                vm.buffer.len()
            ));
        }
    }
    if vm.first > vm.buffer.len() {
        return Err(format!(
            "first {} is beyond buffer {}",
            vm.first,
            vm.buffer.len()
        ));
    }
    Ok(file_index)
}

/// Count whole-file observations of the main source in the attempt journal.
/// The initial `read_source_lines` call is a `ReadMode::Source` event and is
/// expected exactly once; any raw whole/range/digest read is an observation
/// that a later suffix edit would invalidate.
pub(crate) fn main_observation_counts(
    vm: &Vm,
    main_path: &Path,
) -> Result<(usize, usize), String> {
    let main_id = std::fs::canonicalize(main_path).unwrap_or_else(|_| main_path.to_path_buf());
    let mut source_reads = 0usize;
    let mut source_opens = 0usize;
    let mut raw_reads = 0usize;
    if let Some(journal) = vm.host.journal() {
        for event in journal.events() {
            match event {
                JournalEvent::Read { target, mode, .. } if *target == main_id => match *mode {
                    crate::session::ReadMode::Source { .. } => source_reads += 1,
                    _ => raw_reads += 1,
                },
                JournalEvent::SourceOpen { target, .. } if *target == main_id => {
                    source_opens += 1
                }
                JournalEvent::Stat { target, .. } if *target == main_id => raw_reads += 1,
                _ => {}
            }
        }
    }
    for observation in &vm.raw_file_observations {
        if let crate::RawFileTarget::Present(bytes) = &observation.target {
            if crate::observation_path(bytes) == main_id {
                raw_reads += 1;
            }
        }
    }
    Ok((source_reads.max(source_opens), raw_reads))
}

/// Number of bytes occupied by the first `lines` newline-terminated physical
/// lines.  A source whose unread suffix starts on an unterminated final line
/// is not supported by this proof.
fn raw_prefix_len(data: &[u8], lines: usize) -> Option<usize> {
    let mut offset = 0usize;
    for _ in 0..lines {
        let pos = data[offset..].iter().position(|&byte| byte == b'\n')?;
        offset += pos + 1;
    }
    Some(offset)
}

fn split_main_lines(data: &[u8]) -> Vec<Vec<u8>> {
    crate::host::split_lines(data, true, &identity_xord())
}

/// Validate a proposed unread-suffix edit against the actual captured state
/// and the original on-disk bytes.  Nothing is changed here.
///
/// The admission is intentionally conservative:
/// - the exact raw prefix through `FileData.next` must be byte-identical;
/// - the split lines through `next` must equal the captured lines;
/// - at least one unread suffix line must actually differ;
/// - no whole/range/digest observation of the main file may exist.
pub(crate) fn plan_unread_edit(
    vm: &Vm,
    main_path: &Path,
    original: &[u8],
    edited: &[u8],
) -> Result<EditPlan, String> {
    let file_index = validate_continuation(vm)?;
    let (source_reads, raw_reads) = main_observation_counts(vm, main_path)?;
    if source_reads > 1 {
        return Err(format!(
            "main source was read {source_reads} times; a second whole read would be stale"
        ));
    }
    if raw_reads > 0 {
        return Err(format!(
            "main source has {raw_reads} whole-file raw utility observation(s); suffix edit would invalidate them"
        ));
    }
    let next = vm.files[file_index].next;
    let raw_len = raw_prefix_len(original, next).ok_or_else(|| {
        format!("original source has fewer than {next} newline-terminated lines")
    })?;
    if raw_len > original.len() || raw_len > edited.len() {
        return Err("raw prefix length exceeds a source buffer".into());
    }
    if original[..raw_len] != edited[..raw_len] {
        return Err(format!(
            "edited source changes the raw prefix through byte {raw_len} (consumed/current-buffer region)"
        ));
    }
    let original_lines = split_main_lines(original);
    let edited_lines = split_main_lines(edited);
    if original_lines.len() < next || edited_lines.len() < next {
        return Err(format!(
            "prefix admission needs {next} split lines (original {}, edited {})",
            original_lines.len(),
            edited_lines.len()
        ));
    }
    if vm.files[file_index].lines[..next] != original_lines[..next] {
        return Err("captured main lines through the cursor do not match the original source".into());
    }
    if edited_lines[..next] != original_lines[..next] {
        return Err("edited source prefix lines differ from the original".into());
    }
    if edited_lines == original_lines {
        return Err("edited source is byte/line-identical: no suffix change".into());
    }
    Ok(EditPlan {
        file_index,
        next,
        raw_prefix_len: raw_len,
        old_suffix_lines: original_lines.len() - next,
        new_suffix_lines: edited_lines.len() - next,
    })
}

/// Apply exactly one change: replace the wholly unread main `FileData.lines`
/// suffix.  The consumed/buffered prefix, cursors, buffer, pending token,
/// FileLayer and every other typed owner stay untouched.
pub(crate) fn apply_unread_edit(
    vm: &mut Vm,
    plan: &EditPlan,
    edited: &[u8],
) -> Result<(), String> {
    validate_continuation(vm)?;
    if vm.files[plan.file_index].next != plan.next {
        return Err("main cursor moved between admission and application".into());
    }
    let edited_lines = split_main_lines(edited);
    if edited_lines.len() < plan.next {
        return Err("edited source has fewer lines than the admitted prefix".into());
    }
    if vm.files[plan.file_index].lines[..plan.next] != edited_lines[..plan.next] {
        return Err("edited prefix no longer matches the captured prefix at application".into());
    }
    let file = &mut vm.files[plan.file_index];
    file.lines.truncate(plan.next);
    file.lines.extend_from_slice(&edited_lines[plan.next..]);
    Ok(())
}

/// Digest of the mutable backend owners that are otherwise hard to compare.
/// This is evidence for branch isolation, not a serialization or a complete
/// state identity.
pub(crate) fn backend_digest(vm: &Vm) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    vm.state.job_name.hash(&mut hasher);
    vm.total_pages.hash(&mut hasher);
    vm.nodes.live_count().hash(&mut hasher);
    vm.state.pdf_objects.slot_count().hash(&mut hasher);
    vm.pdf_doc.as_ref().map_or(0, |doc| doc.page_count()).hash(&mut hasher);
    vm.state.pdf_images.len().hash(&mut hasher);
    let mut image_keys: Vec<_> = vm.state.pdf_image_data.keys().copied().collect();
    image_keys.sort_unstable();
    for key in image_keys {
        key.hash(&mut hasher);
        let bytes = &vm.state.pdf_image_data[&key];
        bytes.len().hash(&mut hasher);
        crate::checkpoint::sha256(bytes).hash(&mut hasher);
    }
    for index in 0..vm.state.pdf_images.len() {
        let Some(entry) = vm.state.pdf_images.get(index) else {
            continue;
        };
        entry.name.hash(&mut hasher);
        entry.pages.hash(&mut hasher);
        entry.width.hash(&mut hasher);
        entry.height.hash(&mut hasher);
        if entry.kind.is_pdf() {
            if let Some(source) = vm.state.pdf_imports.entry(&entry.name) {
                source.occurrences.hash(&mut hasher);
                source.released.hash(&mut hasher);
                source.source.doc.objects.len().hash(&mut hasher);
                source.source.map.len().hash(&mut hasher);
                source.source.queue.len().hash(&mut hasher);
                source.source.written.len().hash(&mut hasher);
                let mut ids: Vec<_> = source.source.map.keys().copied().collect();
                ids.sort();
                for id in ids {
                    id.hash(&mut hasher);
                }
            }
        }
    }
    for font in &vm.state.fonts {
        font.name.hash(&mut hasher);
        font.size.hash(&mut hasher);
        font.char_info.len().hash(&mut hasher);
        for code in 0u16..=255 {
            format!("{:?}", font.char_info.get(code as u8)).hash(&mut hasher);
        }
    }
    format!("{:016x}", hasher.finish())
}

/// The main `FileData.lines` are the one field an admitted edit may change.
/// Everything in this digest is compared before/after application.
pub(crate) fn digest_excluding_main_lines(vm: &Vm) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    vm.state.job_name.hash(&mut hasher);
    vm.state.total_pages.hash(&mut hasher);
    vm.state.cur_tok.hash(&mut hasher);
    vm.state.cur_cmd.hash(&mut hasher);
    vm.state.cur_chr.hash(&mut hasher);
    vm.state.cur_cs.0.hash(&mut hasher);
    vm.state.mode.hash(&mut hasher);
    vm.state.history.hash(&mut hasher);
    vm.state.done.hash(&mut hasher);
    vm.state.fatal.hash(&mut hasher);
    vm.state.first.hash(&mut hasher);
    vm.state.buffer.hash(&mut hasher);
    for (index, level) in vm.state.input_stack.iter().enumerate() {
        index.hash(&mut hasher);
        level.start.hash(&mut hasher);
        level.loc.hash(&mut hasher);
        level.limit.hash(&mut hasher);
        level.line.hash(&mut hasher);
        level.list.len().hash(&mut hasher);
        format!("{:?}", level.name).hash(&mut hasher);
        format!("{:?}", level.state).hash(&mut hasher);
        level.backed_up_token.hash(&mut hasher);
    }
    for (index, file) in vm.state.files.iter().enumerate() {
        index.hash(&mut hasher);
        file.name.hash(&mut hasher);
        file.display.hash(&mut hasher);
        file.next.hash(&mut hasher);
        if index != 0 {
            file.lines.hash(&mut hasher);
        }
    }
    vm.state.eqtb.meanings.len().hash(&mut hasher);
    vm.state.eqtb.save_stack.len().hash(&mut hasher);
    vm.state.fonts.len().hash(&mut hasher);
    vm.state.nodes.live_count().hash(&mut hasher);
    vm.state.pdf_objects.slot_count().hash(&mut hasher);
    backend_digest(vm).hash(&mut hasher);
    vm.host
        .captured_terminal()
        .map_or(0, |bytes| bytes.len())
        .hash(&mut hasher);
    if let Some(journal) = vm.host.journal() {
        journal.events().len().hash(&mut hasher);
        journal.overflowed().hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

/// Counts/sizes reachable through typed fields.  These are owned-payload
/// counts and capacity estimates, not allocator heap bytes.
pub(crate) fn typed_inventory(vm: &Vm) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut push = |group: &str, metric: &str, value: u64| {
        out.push((format!("{group}\t{metric}"), value));
    };
    push("eqtb", "meanings_entries", vm.state.eqtb.meanings.len() as u64);
    push("eqtb", "save_stack_entries", vm.state.eqtb.save_stack.len() as u64);
    push("nodes", "live_nodes", vm.nodes.live_count() as u64);
    push(
        "nodes",
        "node_slot_typed_bytes",
        vm.nodes.live_count() as u64 * std::mem::size_of::<crate::nodes::NodeSlot>() as u64,
    );
    push("files", "file_entries", vm.state.files.len() as u64);
    let mut line_count = 0u64;
    let mut line_bytes = 0u64;
    for file in &vm.state.files {
        line_count += file.lines.len() as u64;
        line_bytes += file.lines.iter().map(|line| line.len() as u64).sum::<u64>();
    }
    push("files", "buffered_lines", line_count);
    push("files", "buffered_line_bytes", line_bytes);
    push("files", "input_buffer_bytes", vm.state.buffer.len() as u64);
    push("fonts", "font_entries", vm.state.fonts.len() as u64);
    let mut char_entries = 0u64;
    let mut widths = 0u64;
    let mut kerns = 0u64;
    let mut ligkerns = 0u64;
    let mut exten = 0u64;
    let mut alias_groups: HashMap<usize, usize> = HashMap::new();
    for font in &vm.state.fonts {
        char_entries += font.char_info.len() as u64;
        widths += font.widths.len() as u64;
        kerns += font.kern.len() as u64;
        ligkerns += font.lig_kern.len() as u64;
        exten += font.exten.len() as u64;
        *alias_groups.entry(font.char_info.identity()).or_insert(0) += 1;
    }
    push("fonts", "char_info_entries", char_entries);
    push("fonts", "width_entries", widths);
    push("fonts", "kern_entries", kerns);
    push("fonts", "ligkern_entries", ligkerns);
    push("fonts", "exten_entries", exten);
    push(
        "fonts",
        "char_info_alias_groups",
        alias_groups.values().filter(|&&n| n > 1).count() as u64,
    );
    push(
        "fonts",
        "char_info_shared_fonts",
        alias_groups.values().filter(|&&n| n > 1).map(|&n| n as u64).sum(),
    );
    push(
        "font_param_tables",
        "tables",
        vm.state.font_param_tables.len() as u64,
    );
    push(
        "font_param_tables",
        "values",
        vm.state
            .font_param_tables
            .iter()
            .map(|table| table.values.len() as u64)
            .sum(),
    );
    push("pdf_objects", "slots", vm.state.pdf_objects.slot_count() as u64);
    push("pdf_objects", "runtime_is_empty", vm.state.pdf_objects.runtime_is_empty() as u64);
    push("pdf_images", "entries", vm.state.pdf_images.len() as u64);
    push("pdf_images", "count", vm.state.pdf_images.count() as u64);
    push("pdf_image_data", "entries", vm.state.pdf_image_data.len() as u64);
    push(
        "pdf_image_data",
        "bytes",
        vm.state.pdf_image_data.values().map(|bytes| bytes.len() as u64).sum(),
    );
    let mut import_docs = 0u64;
    let mut import_objects = 0u64;
    let mut import_map = 0u64;
    for index in 0..vm.state.pdf_images.len() {
        let Some(entry) = vm.state.pdf_images.get(index) else {
            continue;
        };
        if entry.kind.is_pdf() {
            if let Some(source) = vm.state.pdf_imports.entry(&entry.name) {
                import_docs += 1;
                import_objects += source.source.doc.objects.len() as u64;
                import_map += source.source.map.len() as u64;
            }
        }
    }
    push("pdf_imports", "open_documents", import_docs);
    push("pdf_imports", "source_objects", import_objects);
    push("pdf_imports", "copied_object_map", import_map);
    push(
        "terminal",
        "bytes",
        vm.host.captured_terminal().map_or(0, |bytes| bytes.len()) as u64,
    );
    out
}

/// Pending token/cursor summary for the evidence row.
pub(crate) fn continuation_summary(vm: &Vm) -> String {
    let pending = TokenList::new(vec![vm.cur_tok]);
    let mut text = String::new();
    let _ = write!(
        text,
        "cur_tok={:?};cur_cmd={};cur_chr={};cur_cs={};pending_tokens={};input_levels={};buffer_first={};buffer_len={}",
        vm.cur_tok,
        vm.cur_cmd,
        vm.cur_chr,
        vm.cur_cs.0,
        pending.len(),
        vm.input_stack.len(),
        vm.first,
        vm.buffer.len()
    );
    text
}
