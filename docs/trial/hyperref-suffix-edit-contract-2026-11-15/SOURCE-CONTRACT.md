# Source and ownership contract

Files named below are in the current reviewed tree under
`crates/lrs-vm/src/checkpoint/` and `crates/lrs-vm/src/`. V11 means
`loaded_two_output.rs` at its reviewed source; it is **not edited** by this
design.

## 1. Exact seam map

| Seam | V11 owner today | V12 composition |
|---|---|---|
| Full source identity | `source_snapshot` (`checkpoint.rs`) reads the full source, binds canonical path/len/SHA and requires disk-translated lines to equal `FileData.lines`; `SourceIdentity` is stored in the capsule; `validate_source_identity` requires the resume disk bytes to equal it | Capture still stores the original full `SourceIdentity` in the inner V11 bytes. V12 resume does **not** call `validate_source_identity` on the original source. It validates the V7 raw prefix and translated buffered line instead, then derives an in-memory V11 capsule whose `source` is the current edited full source. V11 still calls `validate_source_identity` on that derived capsule, so the derived full-source equality is checked, but admission of the edit belongs to V12's prefix check. |
| File history | `capture_history` records every `FileData`: index/path/len/SHA/lines-SHA/`next`, and for owned-output input records uses the read baseline instead of current output bytes. `validate_file_history` checks all rows; `validate_restored_file_history` re-associates every restored `FileData` row, including the main row's translated lines, `next`, path and source | V12 reuses V11's history **as stored**. `validate_edit_source` checks the original main row against the prefix, cursor and `FileData`; then V12 updates only the main row's `len`, `sha256` and `lines_sha256` to the edited full source (index/path/`next` unchanged) before V11 resume. Every non-main row is still checked by V11 against the current package/dependency disk bytes or its owned-output input baseline; V12 never exempts a non-main path. |
| Restored `FileData` / cursor / line count | `FileData` stores all translated physical lines and `next`; V11 `LoadedBoundaryReport` binds `file_next`, `input_line`, buffer start/loc/limit/first, `buffer_sha256`, mode/page state. `restore_two_output_state` restores `State` and checks the boundary report | V7's `capture_prefix` owns the raw prefix (`len`, `sha256`, `next_line`, `line_count`, `end_line_char`) and checks the live top input: terminal + main file only, `InputName::File(0)`, `index == in_open`, no token list/backed-up token, `top.line == next_line`, `start + current.len() == limit`, `buffer[start..limit] == current`, `buffer[limit] == endline_char`, `first == limit + 1`, `loc` in range. V12 stores that prefix and, on resume, calls `validate_edit_source`; only `[next_line..]` translated lines may differ. The current buffered line and every earlier raw byte/LF are immutable. |
| Raw observations / receipts | `raw_files` plus V11-only `raw_phases`; `validate_capture_receipts` and `validate_resume_receipts` check every receipt against its event-time phase, owned output baselines, or external re-observation. Input-baseline receipts are recomputed from the retained read bytes; post-openout owned-output receipts are refused | V12 passes `raw_files` and `raw_phases` through the inner capsule unchanged. V11's derived-capsule resume still runs `validate_resume_receipts`. In particular an `External` utility receipt whose target is the edited main source is re-observed from the **current** disk and refused; V12 adds no main-source path exemption. A post-openout aux/out receipt remains refused exactly as in V11. |
| Input aux + out baselines | `capture_one_output` records `OutputInputBaseline` from `loaded_input_reads` at the ordinary `start_input` seam: path, exact bytes, len, SHA, mtime, reads (FileData index/read seq/lines SHA), open seq/stream. `validate_output_baseline` requires each pre-existing output to have exactly the FileData records and translated lines actually read before its `\openout`; created-new outputs must have no surviving input records/reads | V12 retains both baselines in the inner V11 bytes. It does not add, remove, merge or rewrite an aux/out input baseline. V11's restore checks both baselines against the restored non-main `FileData` rows; V12's main-line replacement never touches those rows. The fixture's second pass reads pass-1 aux and out, so both are mandatory baselines. |
| Stream/register binding | `OwnedOutput` records `kind`, stream id, exact spelling/path, created-new, durable prefix/position and the exact named write-register (`@mainaux` or `@outlinefile`) plus value. Capture requires the live register value to equal the stream id; restore requires the canonical name/value and re-checks the restored eqtb | V12 retains both `OwnedOutput` rows and their order. It must not synthesize, retarget or alias a stream. V11's restore/register checks are unchanged and run on the derived capsule. The two output prefixes remain separate; V12 never concatenates or swaps them. |
| PDF destination/outline graph | `LoadedTwoOutputPdf` captures the document shell, object runtime table, catalog/openaction, token table, outlines and first/last/parent roots. `capture_pdf_shell`/`check_runtime_targets` require complete named destinations (numeric exempt), distinct object roles, rooted/acyclic complete outline forest and the V11 graph-repair checks. `build_pdf_owners` resolves catalog/outline token tables; `restore_two_output_state` revalidates the runtime digest and targets | V12 stores the V11 PDF shell and token table byte-for-byte. It does not edit PDF fields. V11's derived-capsule resume performs the same destination completeness and rooted-outline checks before and after restore. A new subsection/label in the edited suffix may add destinations/outline objects; whatever the natural hyperref run adds must still pass the unchanged V11 checks. No generalized hyperref support is claimed. |
| Append failure / late lookup | V11 opens log, main-aux and secondary append handles only after all pre-publication checks. Acquisition failure returns before publishing VM/Host/format/log. `rollback_two_output_resume` restores the captured log prefix and **each** output's own captured prefix, removes only attempt-created outputs, and leaves unrelated files alone. Late lookup is checked after `main_control_resume` and after `final_cleanup` | V12 delegates entirely to V11's resume body. New tests must exercise log-fail, aux-fail and out-fail acquisition, same-VM retry, and late-lookup rollback of both new prefixes through the V12 entry points. V12 owns no second rollback implementation. |
| Environment / host / TCX | V11 capture refuses TCX/non-identity xord; resume checks host identity, output dir, job/log name, format identity, `\@mainaux` and `@outlinefile`. `validate_environment` covers output/log policy and source-date behavior | V12 additionally calls V7 `validate_profile_host` before mutation. V12 must require identity xord/no TCX for the prefix contract. Then V11's environment/host/format checks run unchanged on the derived capsule. No path, date, shell-escape or log-policy relaxation. |
| Dependencies / format | `collect_dependencies` and `validate_dependencies` cover TFM, font map, Type1, encoding, VF and source; format path/len/SHA/ident/interaction are exact. A future lookup is rejected by the loaded lookup guard | V12 does not touch dependencies or format. V11 validates them on the derived capsule; the fresh-format entry still prepares the exact V11/V12 format identity. Edited-source suffix changes are not a reason to skip a dependency or widen the lookup guard. |
| Log identity | V11 stores the exact committed log prefix; resume requires the current log bytes to equal it and never replays startup | V12 retains the inner V11 log prefix. The clean edited pass is expected to have the same log prefix through the capture marker because the source prefix is unchanged; only the continuation may differ. V12 does not replay the prefix. |
| PDF token ownership | `check_token_table` requires every referenced catalog/outline attr token list to be present and every table entry to have an owner; `build_pdf_owners` resolves tokens | Unchanged; V12 does not edit `pdf_tokens`, catalog or outline attr. |
| Source path / output dir / job | V11 checks canonical source path, output-directory identity, simple job name, state job/log names | Unchanged on the derived capsule. V12 adds only the V7 canonical-path and prefix checks. |

## 2. Helpers reused without weakening old profiles

Reused directly (crate/super-private, no old-profile semantic change):

- V7 `capture_prefix`, `validate_profile_host`, `validate_edit_source` and the
  `EditPrefixIdentity` DTO.
- V11 `capture_loaded_two_output`, `encode_loaded_two_output`,
  `decode_loaded_two_output`, `resume_loaded_two_output_and_finish`,
  `resume_loaded_two_output_from_fresh_format`, and the public(crate) capsule
  types/constants (`LoadedTwoOutputCapsule`, `OwnedOutput`,
  `OutputInputBaseline`, `LoadedTwoOutputPdf`, `LOADED_TWO_OUTPUT_*`).
- V11's internals remain private and are reached only by calling V11's resume
  entry points on the derived capsule. That is deliberate: V11's restore,
  receipt, PDF graph, append and rollback checks stay one reviewed owner.

Not reused / not weakened:

- V11 `validate_source_identity` is not called on the original edited disk
  bytes. Old V11 capsules still call it and still refuse any edited source.
- V7 `validate_non_main_history` is **not** used for V12: it accepts only zero
  or one aux input baseline, while V11 has two owned outputs and a richer read
  list. V12 lets V11 validate the non-main history.
- V11 `capture_loaded_two_output`/resume remain unchanged and still accept only
  unchanged sources when called directly with an ordinary V11 capsule.
- No V11 field is made `pub`, no V11 check is parameterized by "allow edit", and
  no V11 default changes.

## 3. New capsule and checks (V12)

New module `crates/lrs-vm/src/checkpoint/loaded_two_output_edit.rs`, declared
`mod loaded_two_output_edit;` in `checkpoint.rs` (plus the test module already
present in `checkpoint/tests.rs`).

```rust
pub(crate) const LOADED_TWO_OUTPUT_EDIT_CAPSULE_MAGIC: [u8; 8] = *b"LRSCKPTC";
pub(crate) const LOADED_TWO_OUTPUT_EDIT_CAPSULE_VERSION: u32 = 12;
pub(crate) const LOADED_TWO_OUTPUT_EDIT_PROFILE_NAME: &str =
    "loaded-format-stable-vmode-latex-article-two-output-outline-edit";
pub(crate) const LOADED_TWO_OUTPUT_EDIT_PROFILE_VERSION: u32 = 1;
pub(crate) const LOADED_TWO_OUTPUT_EDIT_ENGINE_IDENTITY: &str = concat!(
    "lrs-vm/", env!("CARGO_PKG_VERSION"),
    "/schema-33/checkpoint-v12-loaded-format-two-output-outline-edit-r1"
);
const LOADED_TWO_OUTPUT_EDIT_FRAME_MAGIC: &[u8; 8] = b"LRSCKFRC";

pub(crate) struct LoadedTwoOutputEditCapsule {
    pub magic: [u8; 8],
    pub version: u32,
    pub engine: String,
    pub profile: String,
    pub profile_version: u32,
    pub prefix: EditPrefixIdentity,
    pub inner_capsule_sha256: [u8; 32],
    pub inner_capsule: Vec<u8>, // exact V11 encoded bytes
}

#[derive(Serialize, Deserialize)]
struct LoadedTwoOutputEditCapsuleWire {
    magic: [u8; 8],
    version: u32,
    engine: String,
    profile: String,
    profile_version: u32,
    prefix: EditPrefixIdentity,
    inner_capsule_sha256: [u8; 32],
    inner_capsule: Vec<u8>,
}
```

Wire encoding is the wire struct above plus the 48-byte frame
(`LRSCKFRC`, payload length, SHA-256). The exact V11 bytes are nested as a
`Vec<u8>` so V11's own frame digest and payload are preserved; V12's
`inner_capsule_sha256` binds the nested bytes independently of the outer frame.

New private functions:

- `capture_loaded_two_output_edit(vm, source_path) -> (LoadedTwoOutputEditCapsule, LoadedBoundaryReport)`:
  1. `source_snapshot` and `capture_prefix` before consuming state.
  2. V11 `capture_loaded_two_output`.
  3. Check `inner.source` path/len/SHA equals the captured source; main history
     `next` equals `prefix.next_line`; `state.files[0].next` equals
     `prefix.next_line`; main history `lines_sha256` equals the main
     `FileData.lines` digest; `prefix.line_count == state.files[0].lines.len()`;
     `validate_edit_source` returns the same full line set (capture is
     unchanged source).
  4. Encode the inner V11 capsule and store its SHA-256.
- `check_loaded_two_output_edit_header` and `decode_loaded_two_output_edit`.
- `validate_prefix_against_inner(prefix, inner, source_path) -> Vec<Vec<u8>>`:
  V7 `validate_edit_source` plus the inner main source/history/state
  consistency checks above. It returns the current edited translated lines.
- `derive_edited_inner(inner, current_lines, edited_bytes) -> LoadedTwoOutputCapsule`:
  update only `inner.source.len/sha256`, `inner.file_history[0].len/sha256/
  lines_sha256`, and `inner.state.files[0].lines` after a fresh
  `FormatState::restore`/`FormatState::capture`. Preserve main `next`, path,
  index and every other file row, output, receipt, PDF and environment field.
- `resume_loaded_two_output_edit_and_finish` and
  `resume_loaded_two_output_edit_from_fresh_format`: validate the outer/V12
  header and `inner_capsule_sha256`, validate the prefix, derive the inner
  capsule, then call the corresponding unchanged V11 resume entry.

Association checks added by V12:

1. Outer frame magic/version/engine/profile/version exact.
2. Nested inner frame digest and `inner_capsule_sha256` exact.
3. Inner magic/version/engine/profile/version exact (V11 constants).
4. Inner `source` and main `file_history[0]` agree on path/len/SHA; inner main
   history `lines_sha256` equals inner `state.files[0].lines` digest.
5. Prefix `next_line == inner.file_history[0].next == inner.state.files[0].next`;
   prefix `line_count == inner.state.files[0].lines.len()`;
   prefix `end_line_char == inner.state.eqtb` endlinechar and is in `0..=255`.
6. Current edited source canonical path equals inner/source path; current bytes
   `[..prefix.len]` hash to `prefix.sha256`; the current translated lines
   `[..next_line]` equal the inner main lines; the current buffered line and
   cursor still satisfy V7 `check_cursor`; the edited source has an unread line
   after `next_line`.
7. The derived capsule changes only the main source row and main `FileData`
   lines listed above; all non-main rows, outputs, receipts, PDF, format,
   dependencies, host, log and boundary fields are byte-identical to the
   original inner capsule.
8. V11 resume then rechecks source identity, file history, dependencies,
   environment, receipts, output baselines, PDF graph, log, handles and
   rollback on the derived capsule.

Invariant for reviewers: the original inner V11 bytes in the V12 capsule are
the audit record; the derived V11 capsule is ephemeral and must never be
written to disk or returned as a V11 capsule.

## 4. What stays refused

- Any edit into the raw prefix, current buffered line, consumed LF, current
  cursor or `\endlinechar`.
- Any non-main file/dependency/format/environment change.
- Any main-source raw-file utility receipt that was observed before capture:
  V11 re-observes the current edited file and refuses; no path exemption.
- Any post-openout aux/out receipt, changed output baseline, aliased stream,
  retargeted register, changed PDF destination set or unrooted/cyclic outline
  graph.
- Any future font/map/input lookup after the edit, via the existing lookup
  guard and rollback.
- Any old V11 call on an edited source; V11 itself remains unchanged-source.

## 5. Why no V11 modification is needed

V11's public capture returns a complete reviewed capsule. V11's public resume
revalidates a complete capsule. V12's only new semantic is: after V7 has
proved the edit is confined to the unread main suffix, rewrite the *same*
captured capsule's main-source row to the new full source and let V11 validate
the result. That is a small, auditable pre-resume transformation, not a second
implementation of V11. The alternative (making V11 restore/rollback helpers
`pub(super)` and reimplementing resume) would either edit V11 source or
duplicate the largest reviewed surface, so it is rejected.
