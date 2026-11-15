# Positive proof obligations and negative matrix

No item here has been executed against V12 (no V12 code exists). These are the
obligations for the implementation slice. All refusals must occur before any
log/aux/out append or PDF creation unless the row explicitly exercises a
post-publication retry/rollback.

## A. Positive independent-OS proof

New helper roles in the existing test process helper:

- `capture-two-output-edit-loaded`
- `resume-two-output-edit-loaded`
- `resume-two-output-edit-loaded-fresh`
- `resume-two-output-edit-loaded-fresh-retry`
- `resume-two-output-edit-loaded-fresh-logfail`
- `resume-two-output-edit-loaded-fresh-auxfail`
- `resume-two-output-edit-loaded-fresh-outfail`

Each role must select the same two-output tracked VM policy and marker
(`ACTIVE_BASE + '|'`) as V11, and must use the normal stack (no
`RUST_MIN_STACK` override).

Sequence, all in one absolute job directory:

1. Native pass 1 with the original fixture and no aux/out; save pass-1 aux/out
   (the actual observed hashes are 462 B `1f22ecfb...` and 251 B `467ae792...`).
2. Put those same pass-1 aux/out in the job directory. Run V12 capture in a
   separate OS process at the `|` marker. Save the V12 capsule and the captured
   pass-2 log/aux/out prefixes.
3. Assert before resume: no PDF; captured aux prefix 138 B `c11b9095...`, out
   prefix 0 B `e3b0c442...`; V12 capsule inner bytes are an exact V11 capsule
   and `inner_capsule_sha256` matches; the inner `outputs[0/1].input.bytes` are
   exactly pass-1 aux/out; output ids/registers are `1/@mainaux` and
   `3/@outlinefile`.
4. Replace the source with the predeclared edited fixture. Do **not** create a
   new pass 1. Run a clean edited pass 2 native process starting from the
   **same** pass-1 aux/out. Save its log/PDF/aux/out. Assert the edit changed
   all four bytes and the semantics in [FIXTURE.md](FIXTURE.md).
5. Restore the captured pass-2 log/aux/out prefixes, remove any PDF, and run
   the V12 fresh-format VM/Host resume in a new process. Compare final
   log/PDF/aux/out byte-for-byte with the clean edited pass 2.
6. Repeat with the full-load V12 entry as a control; both must equal the clean
   edited pass 2.
7. Assert `HYPERREF-PREFIX-ONCE` occurs once, `This is lrs-vm` startup appears
   once, and `REPLAYED-EVERYJOB` is absent. Assert the resumed log is exactly
   the captured prefix plus the continuation, with no replay/truncation.
8. Assert both output prefixes remain separate: the aux append handle only
   grows the aux, the secondary handle only grows the out, and rollback (test
   B9) restores each captured prefix independently.

Settling proof: the byte equality in step 5/6 is the proof that the resumed
edited continuation settles to the same natural edited pass 2 that starts from
the same pass-1 baselines. It does not rely on a new pass 1 of the edited
source and does not replay the prefix.

## B. Semantic negative matrix

Every row is a new V12 test or a V12-reframed reuse of the named reviewed V11
check. “Captured prefixes unchanged” means log/aux/out exact bytes and no PDF.

| # | Mutation / case | Expected refusal | Side-effect check |
|---|---|---|---|
| B1 | edit at `prefix_len-1` (consumed/captured LF) | V7 `SourceMismatch` / prefix | captured prefixes unchanged |
| B2 | edit at `prefix_len-2` (inside buffered current line) | V7 prefix/line refusal | unchanged |
| B3 | change trailing spaces, CR or a translated prefix line without changing its token meaning | V7 raw-prefix/lines refusal; a no-op must not count as reuse | unchanged |
| B4 | edit inside the earlier consumed prefix (byte 0) | V7 `SourceMismatch` | unchanged |
| B5 | change the current buffered line, `loc/limit/first`, buffer byte, `\endlinechar`, or clear the unread line | V7 `check_cursor` / `UnsupportedBoundary(Input)` | unchanged |
| B6 | edit only the buffered/current line so `next_line` has no unread suffix | V7 prefix refusal | unchanged |
| B7 | pair V12 prefix A with inner V11 capsule B whose normalized lines/cursor agree but raw source/prefix differs | V12 `inner_capsule_sha256` / prefix-to-inner association refusal | unchanged |
| B8 | mutate inner V11 bytes without updating `inner_capsule_sha256` | V12 frame/digest `InvalidCapsule` | unchanged |
| B9 | swap/alias `OwnedOutput` rows or give both the same stream id | V11 same-stream/identity refusal | unchanged |
| B10 | retarget `@mainaux` or `@outlinefile` register name/value, or mutate the output path/spelling | V11 “restored write register”/output-identity refusal | unchanged |
| B11 | mutate aux or out `input` bytes, len, SHA, read seq, read FileData index, open stream, path, or `created_new` | V11 output-baseline/baseline-phase refusal | unchanged |
| B12 | mutate `raw_files`/`raw_phases`: input-baseline phase at the wrong output, post-openout owned-output receipt, role retargeted to the wrong output, or Missing/Present mismatch | V11 `RawFile` refusal; no path exemption | unchanged |
| B13 | add `\pdffilesize{\jobname.tex}`, `\pdfmdfivesum file`, `\pdffiledump` or `\pdffilemoddate` on the main source in the prefix, then edit the suffix | V11 `External` receipt re-observation refuses because current edited bytes/metadata differ; **must not** be exempted by target path | unchanged; no append/PDF |
| B14 | change a TFM/VF/map/encoding/Type1 file, the format file, source path, output dir, log policy, source-date policy, shell-escape status or TCX | existing V11/V8 dependency/environment/format refusal | unchanged |
| B15 | change a non-main package file or its translated lines | V11 file-history/dependency refusal | unchanged |
| B16 | empty or partial runtime `dest_names`, add an out-of-range destination, reuse an object role, or create an unrooted/cyclic/disconnected outline forest | V11 `validate_two_output_runtime_table` / `check_runtime_targets` / graph-repair refusal | unchanged |
| B17 | mutate the catalog/outline token table or an outline attr owner | V11 token-ownership refusal | unchanged |
| B18 | change the log bytes/path or job name | V11 `LogMismatch`/identity refusal | unchanged |
| B19 | suffix adds `\input{neighbor.tex}`, `\usepackage{microtype}` or a new font after capture | continuation lookup refusal (`ContinuationLookup`), not a V12 exemption | rollback both prefixes; no PDF; unrelated keep file untouched |
| B20 | log append acquisition fails | V11 append-failure exit 47 | captured log/aux/out unchanged; no PDF |
| B21 | aux append acquisition fails | V11 append-failure exit 47 | captured log/aux/out unchanged; no PDF |
| B22 | out append acquisition fails | V11 append-failure exit 47 | captured log/aux/out unchanged; no PDF |
| B23 | same-VM retry after B20/B21/B22 | all three retries succeed | final log/PDF/aux/out equal clean edited pass 2 |
| B24 | late unrecorded lookup after an attempt-created output, as in V11's late-lookup fixture, with the edited suffix | `ContinuationLookup`, exit 40 | restore **both** new aux/out prefixes and log; remove only attempt-created output; keep unrelated file |

Rows B9–B12, B16–B17 and B24 should first be exercised on a V12 capsule whose
inner bytes are an ordinary V11 capture, then on a V12 capsule whose prefix was
validated but whose inner was not mutated. The implementation must show that
the V11 checks are reached and not bypassed by the wrapper.

## C. Older-profile retention

After implementation, run the affected positives/refusals once:

- V6 `loaded_format_article_independent_process_resume`
- V7 `loaded_edit_suffix_reuse_matches_clean_edited_rebuild`
- V8 `loaded_aux_second_pass_matches_clean_edited_rebuild`
- V9 `loaded_para_open_paragraph_second_pass_edit`
- V10 `loaded_pdf_shell_independent_process_resume`
- V11 positive, negatives, append/retry/late-lookup and outline-attr tests

No V11 source change is planned, so this is an affected-invariant recheck, not
a new broad campaign. The supplied full-suite count 587/0/66 remains the last
full count unless the implementation slice is authorized to run it.

## D. Eventual low-risk benchmark fixture

Only after correctness: reuse this exact article+hyperref fixture and the
edited pass 2, and measure the V12 fresh resume from the captured pass-1
baselines against the clean edited pass 2 from the same baselines. Record the
existing artifact gates and the resume wall time, no speed claim, no new Cargo
target, no corpus/format campaign. The fixture is low-risk because it adds no
new font/file/package after capture; a separate failed-closed neighbor covers
that refusal.
