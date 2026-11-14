//! Test-only edit-aware continuation experiment.
//!
//! The production checkpoint contract rejects every source change.  This
//! module is compiled only for tests and accepts exactly one extra case: a
//! byte-level suffix edit that starts at the first source line that has not
//! been read into `FileData`.  The consumed/buffered prefix must be
//! byte-identical, the live cursor must still describe the current buffered
//! line, and the translated unread lines must actually change.
//!
//! Invariants (all checked before the log is opened for append or any output
//! is created):
//!
//! * default character translation (`translate_display == None`, identity
//!   `xord`); a TCX profile is outside this experiment;
//! * one main input file, one `FileData`, terminal + file levels only;
//! * the capsule's buffered lines equal the original source under the same
//!   LF/CR/trailing-space split used by `Host::read_file_lines`;
//! * `file.next = n` means physical lines `0..n` were read into the buffer;
//!   `n >= 1` (the current line exists) and `n < line_count` (an unread suffix
//!   exists);
//! * `prefix_len` is the raw byte offset of line `n`.  The edited source must
//!   preserve `edited[..prefix_len] == original[..prefix_len]`; therefore the
//!   consumed and currently buffered line cannot be touched;
//! * the restored cursor's `line` is `n`, its buffer slice is exactly original
//!   line `n-1` followed by the active `\endlinechar`, and `first` is past it;
//! * at least one translated line at or after `n` differs, so a no-op
//!   whitespace-only edit is rejected rather than counted as reuse.
//!
//! The plan never rewrites a capsule digest or suppresses
//! `validate_source_identity` for the ordinary path.  The edited bytes are
//! bound by a fresh SHA-256 in the plan, and the ordinary production resume
//! (which still requires full equality) is untouched.

use super::*;
use crate::END_LINE_CHAR_CODE;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub(crate) struct EditPlan {
    capsule_sha: [u8; 32],
    source_path: PathBuf,
    original_len: u64,
    original_sha: [u8; 32],
    edited_len: u64,
    edited_sha: [u8; 32],
    prefix_len: usize,
    next_line: usize,
    original_lines: Vec<Vec<u8>>,
    edited_lines: Vec<Vec<u8>>,
}

fn reject(detail: impl Into<String>) -> CheckpointError {
    CheckpointError::source(format!("edit reuse refused: {}", detail.into()))
}

/// The exact `Host::read_file_lines` split with an identity TCX: split at LF,
/// drop an immediately preceding CR, map bytes 1:1, trim trailing spaces, and
/// treat an empty file as one blank line.  Return the raw half-open bank of
/// every retained line; the bank includes its LF when there was one.
fn identity_lines(data: &[u8]) -> (Vec<Vec<u8>>, Vec<(usize, usize)>) {
    let mut lines = Vec::new();
    let mut banks = Vec::new();
    let mut start = 0usize;
    for (index, &byte) in data.iter().enumerate() {
        if byte == b'\n' {
            let mut line = data[start..index].to_vec();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            lines.push(line);
            banks.push((start, index + 1));
            start = index + 1;
        }
    }
    if start < data.len() {
        lines.push(data[start..].to_vec());
        banks.push((start, data.len()));
    }
    if lines.is_empty() {
        lines.push(Vec::new());
        banks.push((start, start));
    }
    for line in &mut lines {
        while line.last() == Some(&b' ') {
            line.pop();
        }
    }
    (lines, banks)
}

impl EditPlan {
    pub(crate) fn new(
        capsule: &CheckpointCapsule,
        original: &[u8],
        edited: &[u8],
        source_path: &Path,
    ) -> Result<Self, CheckpointError> {
        check_header(capsule)?;
        let canonical_source = canonical(source_path)?;
        if display_path(&canonical_source) != capsule.source.path {
            return Err(reject(format!(
                "source path {} does not match captured {}",
                canonical_source.display(),
                capsule.source.path
            )));
        }
        if original.len() as u64 != capsule.source.len || sha256(original) != capsule.source.sha256
        {
            return Err(reject(
                "original source bytes do not match the capsule identity".to_string(),
            ));
        }
        if original == edited {
            return Err(reject("edited source is byte-identical".to_string()));
        }
        if capsule.host.translate_display.is_some() {
            return Err(reject(
                "TCX character translation is outside the supported edit profile".to_string(),
            ));
        }
        let identity: [u8; 256] = std::array::from_fn(|index| index as u8);
        if capsule.host.xord != identity {
            return Err(reject(
                "non-identity xord is outside the supported edit profile".to_string(),
            ));
        }
        if capsule.state.files.len() != 1 || capsule.state.in_open != 1 {
            return Err(reject(format!(
                "{} file records with in_open {}, expected one main file",
                capsule.state.files.len(),
                capsule.state.in_open
            )));
        }
        let file = &capsule.state.files[0];
        let (original_lines, banks) = identity_lines(original);
        if file.lines != original_lines {
            return Err(reject(
                "capsule buffered lines differ from the original source bytes".to_string(),
            ));
        }
        let next_line = file.next;
        if next_line == 0 || next_line >= original_lines.len() {
            return Err(reject(format!(
                "cursor at line {next_line} of {} has no unread suffix line",
                original_lines.len()
            )));
        }
        let prefix_len = banks[next_line].0;
        if edited.len() < prefix_len || edited[..prefix_len] != original[..prefix_len] {
            return Err(reject(format!(
                "edit intersects the consumed/buffered prefix of {prefix_len} bytes"
            )));
        }
        let (edited_lines, _) = identity_lines(edited);
        if edited_lines.len() < next_line
            || edited_lines[..next_line] != original_lines[..next_line]
        {
            return Err(reject(
                "edited prefix lines differ from the original buffered lines".to_string(),
            ));
        }
        if edited_lines.get(next_line..) == original_lines.get(next_line..) {
            return Err(reject(
                "edit does not change any translated unread line".to_string(),
            ));
        }
        Ok(Self {
            capsule_sha: sha256(&encode(capsule)?),
            source_path: canonical_source,
            original_len: original.len() as u64,
            original_sha: sha256(original),
            edited_len: edited.len() as u64,
            edited_sha: sha256(edited),
            prefix_len,
            next_line,
            original_lines,
            edited_lines,
        })
    }

    pub(crate) fn prefix_len(&self) -> usize {
        self.prefix_len
    }

    pub(crate) fn next_line(&self) -> usize {
        self.next_line
    }

    pub(crate) fn describe(&self) -> String {
        format!(
            "file={} original={} B/{} edited={} B/{} prefix={} B next_line={} lines={}->{}",
            self.source_path.display(),
            self.original_len,
            hex(&self.original_sha),
            self.edited_len,
            hex(&self.edited_sha),
            self.prefix_len,
            self.next_line,
            self.original_lines.len(),
            self.edited_lines.len()
        )
    }

    fn validate_capsule(&self, capsule: &CheckpointCapsule) -> Result<(), CheckpointError> {
        if sha256(&encode(capsule)?) != self.capsule_sha {
            return Err(reject("edit plan belongs to a different capsule"));
        }
        Ok(())
    }

    fn validate_disk(&self, source_path: &Path) -> Result<(), CheckpointError> {
        let canonical = canonical(source_path)?;
        if canonical != self.source_path {
            return Err(reject(format!(
                "edited source path {} does not match plan {}",
                canonical.display(),
                self.source_path.display()
            )));
        }
        let bytes =
            std::fs::read(&canonical).map_err(|error| CheckpointError::io(&canonical, error))?;
        if bytes.len() as u64 != self.edited_len || sha256(&bytes) != self.edited_sha {
            return Err(reject(
                "edited source bytes changed after the plan was built".to_string(),
            ));
        }
        Ok(())
    }

    fn validate_restored(&self, state: &State) -> Result<(), CheckpointError> {
        if state.files.len() != 1 || state.in_open != 1 {
            return Err(reject(
                "restored state does not have exactly one main file".to_string(),
            ));
        }
        let file = &state.files[0];
        if file.next != self.next_line {
            return Err(reject(format!(
                "restored file cursor {} differs from plan line {}",
                file.next, self.next_line
            )));
        }
        if file.lines != self.original_lines {
            return Err(reject(
                "restored buffered source differs from the original bytes".to_string(),
            ));
        }
        if state.input_stack.len() != 2 {
            return Err(reject(format!(
                "restored input stack has {} levels, expected terminal + file",
                state.input_stack.len()
            )));
        }
        let top = state
            .input_stack
            .last()
            .ok_or_else(|| reject("restored input stack is empty"))?;
        if !matches!(top.name, InputName::File(0)) {
            return Err(reject(format!(
                "restored top input is {:?}, not the main file",
                top.name
            )));
        }
        if top.index != state.in_open as u32 {
            return Err(reject(
                "restored file index does not match in_open".to_string(),
            ));
        }
        if top.line != self.next_line as i32 {
            return Err(reject(format!(
                "restored input line {} differs from plan line {}",
                top.line, self.next_line
            )));
        }
        if top.state == LexState::TokenList
            || top.backed_up_token.is_some()
            || top.token_list_len() != 0
        {
            return Err(reject(
                "restored top input holds a token list or backed-up token".to_string(),
            ));
        }
        let current = self
            .original_lines
            .get(self.next_line - 1)
            .ok_or_else(|| reject("plan has no current buffered line"))?;
        let end_line = state.eqtb.int_par(END_LINE_CHAR_CODE);
        if !(0..=255).contains(&end_line) {
            return Err(reject(
                "inactive \\endlinechar is outside the supported edit profile".to_string(),
            ));
        }
        if top.start > top.limit
            || top.start.checked_add(current.len()) != Some(top.limit)
            || top.limit >= state.buffer.len()
        {
            return Err(reject(format!(
                "restored cursor start={} limit={} does not describe {} buffered bytes",
                top.start,
                top.limit,
                current.len()
            )));
        }
        if state.buffer.get(top.start..top.limit) != Some(current.as_slice()) {
            return Err(reject(
                "restored buffer does not hold the original current line".to_string(),
            ));
        }
        if state.buffer.get(top.limit).copied() != Some(end_line as u8) {
            return Err(reject(
                "restored buffer endline character differs from \\endlinechar".to_string(),
            ));
        }
        if state.first != top.limit + 1 {
            return Err(reject(
                "restored buffer first is not past the current line".to_string(),
            ));
        }
        if top.loc < top.start || top.loc > top.limit + 1 {
            return Err(reject(format!(
                "restored loc {} is outside the current buffered line [{}, {}]",
                top.loc,
                top.start,
                top.limit + 1
            )));
        }
        if self.edited_lines.get(..self.next_line) != self.original_lines.get(..self.next_line) {
            return Err(reject(
                "plan edited prefix differs from the original buffered prefix".to_string(),
            ));
        }
        Ok(())
    }
}

/// Resume a validated edit plan in a fresh Vm.  This repeats the ordinary
/// fail-closed preflight and only differs by installing the already validated
/// unread suffix after restore; no capsule digest or production validation is
/// rewritten.
pub(crate) fn resume_edited_and_finish(
    vm: &mut Vm,
    capsule: CheckpointCapsule,
    source_path: &Path,
    plan: &EditPlan,
) -> Result<ResumeOutcome, CheckpointError> {
    check_header(&capsule)?;
    plan.validate_capsule(&capsule)?;
    check_fresh_vm(vm)?;
    let out_dir = output_dir()?;
    if display_path(&out_dir) != capsule.output_dir {
        return Err(CheckpointError::EnvironmentMismatch {
            detail: format!(
                "output directory {} does not match captured {}",
                out_dir.display(),
                capsule.output_dir
            ),
        });
    }
    if !simple_job_name(&capsule.job_name) {
        return Err(CheckpointError::InvalidCapsule(
            "job name is not a simple file stem".to_string(),
        ));
    }
    if capsule.state.job_name != capsule.job_name
        || capsule.state.log_name != format!("{}.log", capsule.job_name)
    {
        return Err(CheckpointError::InvalidCapsule(
            "capsule job/log identity is inconsistent".to_string(),
        ));
    }
    plan.validate_disk(source_path)?;
    validate_dependencies(&capsule.dependencies, source_path)?;
    validate_environment(vm, &capsule.host, &out_dir)?;

    let log_path = out_dir.join(&capsule.log.log_name);
    let log_canonical = canonical(&log_path)?;
    if display_path(&log_canonical) != capsule.log.path {
        return Err(CheckpointError::LogMismatch {
            detail: format!(
                "log path {} does not match captured {}",
                log_canonical.display(),
                capsule.log.path
            ),
        });
    }
    let log_bytes = std::fs::read(&log_canonical)
        .map_err(|error| CheckpointError::io(&log_canonical, error))?;
    if log_bytes != capsule.log.prefix || log_bytes.len() as u64 != capsule.log.len {
        return Err(CheckpointError::LogMismatch {
            detail: format!(
                "log {} has {} bytes, captured prefix has {}; refusing to truncate or replay",
                log_canonical.display(),
                log_bytes.len(),
                capsule.log.prefix.len()
            ),
        });
    }
    let pdf_path = out_dir.join(format!("{}.pdf", capsule.job_name));
    let aux_path = out_dir.join(format!("{}.aux", capsule.job_name));
    if std::fs::symlink_metadata(&pdf_path).is_ok() {
        return Err(CheckpointError::OutputExists {
            path: display_path(&pdf_path),
        });
    }
    if std::fs::symlink_metadata(&aux_path).is_ok() {
        return Err(CheckpointError::OutputExists {
            path: display_path(&aux_path),
        });
    }

    let CheckpointCapsule {
        state,
        boundary,
        host,
        log,
        job_name,
        dependencies,
        ..
    } = capsule;
    let mut restored = restore_state(state, &boundary)?;
    // Cursor/buffer/line identity is proved against the restored live state
    // before the unread suffix is replaced and before the log is reopened.
    plan.validate_restored(&restored)?;
    restored.files[0].lines = plan.edited_lines.clone();

    apply_host(vm, &host);
    vm.host
        .open_log_append(&log_canonical.to_string_lossy())
        .map_err(|error| CheckpointError::io(&log_canonical, error))?;
    vm.state = restored;
    vm.log_opened = true;
    vm.log_name = log.log_name.clone();
    install_lookup_guard(&dependencies);
    vm.main_control_resume();
    if let Some(detail) = lookup_violation() {
        rollback_uncommitted_resume(vm, &log_canonical, &log.prefix);
        clear_lookup_guard();
        return Err(CheckpointError::ContinuationLookup {
            format: "continuation".to_string(),
            name: job_name.clone(),
            detail,
        });
    }
    if !vm.fatal {
        vm.final_cleanup();
    }
    if let Some(detail) = lookup_violation() {
        rollback_uncommitted_resume(vm, &log_canonical, &log.prefix);
        clear_lookup_guard();
        return Err(CheckpointError::ContinuationLookup {
            format: "continuation".to_string(),
            name: job_name.clone(),
            detail,
        });
    }
    vm.close_files_and_terminate();
    clear_lookup_guard();
    Ok(ResumeOutcome {
        job_name,
        log_path: log_canonical,
        pdf_path,
        aux_path,
        boundary,
    })
}
