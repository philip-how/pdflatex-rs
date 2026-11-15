# Tests and fixtures

31 crate-private tests live in `crates/lrs-vm/src/session/tests.rs`.  They use
the genuine retained format when available (`LRS_SESSION_FORMAT`, else the
retained cache path) and return early only if the TeX installation or format is
absent.  No test selects cases after seeing outcomes.

## Always-on focused tests (32)

| Test | Proves |
|---|---|
| `two_clean_attempts_are_independent_and_exact` | Three sequential clean attempts in one session produce byte-identical PDF/log/aux; a seeded-aux warm attempt is used so the schedule is comparable. |
| `discard_leaves_prior_artifacts_and_following_attempt_exact` | A discarded attempt after log/aux/out/PDF work leaves prior durable bytes unchanged; a later clean attempt is still exact. |
| `memory_source_matches_staged_bytes_and_never_writes_disk` | Unsaved main-source bytes match the same bytes staged on disk; the disk source remains byte-identical. |
| `openout_truncation_read_after_write_and_generated_input` | `\openout` truncates immediately; `\read` sees the new bytes; raw size/dump see overlay bytes; generated `\input` resolves through the overlay. |
| `openin_before_openout_keeps_buffered_baseline` | An input opened before a later truncation keeps its already-buffered lines; a new open sees the new contents. |
| `two_interleaved_sessions_use_their_own_cwd_and_texinputs` | Two sessions with different cwd/`TEXINPUTS` interleave in one process without process-cwd/env mutation or cross-talk. |
| `cross_attempt_state_does_not_leak_into_a_fresh_session` | Count register, font meaning, random seed, date, job name, PDF object state, shell status and glyph/map mutations from a discarded attempt do not affect the next attempt; its log equals a fresh session's. |
| `attempt_elapsed_time_starts_fresh_and_does_not_expose_uptime` | Fixed clock reports zero elapsed ticks; a live attempt reports only its own duration after a deliberate process sleep. |
| `raw_utilities_cover_missing_zero_length_source_and_ranges` | Missing size/md5, `length=0` (no read/lookup), source size, past-EOF and whole-file hex ranges. |
| `pdfobj_file_reads_the_current_overlay_contents` | `\pdfobj file` embeds the attempt's overlay bytes, not stale disk bytes, and commit publishes them. |
| `image_change_between_attempts_is_observed` | An image changed between attempts is re-read; PDF changes. |
| `imported_pdf_stat_and_reread_between_attempts` | Duplicate PDF inclusion uses import stat/release logic; a changed imported PDF is reread in a later attempt. |
| `symlink_commit_preserves_link_and_retarget_is_refused` | Commit writes through a symlink target and preserves the link; retargeting between open and commit is refused before publication. |
| `hardlink_targets_keep_native_content_semantics` | Direct publication of an existing hardlinked file updates both names and keeps `nlink=2`. |
| `file_layer_models_two_handles_and_truncation` | Two handles share truncation/content with independent positions, including the native zero-fill hole behavior. |
| `terminal_capture_and_zero_page_pdf_are_attempt_local` | Terminal capture contains the banner; an initialized PDF with no pages publishes an explicit empty file. |
| `recovered_tex_error_commits_but_cancelled_attempt_discards` | Recovered TeX error reports failure but keeps native-like outputs; caller cancellation discards. |
| `unwritable_output_parent_is_refused_at_openout` | Output/log parent writability is preflighted at open, producing the native TeX error path with no durable file. |
| `late_publication_failure_is_a_typed_partial` | A failure only reachable at publication is a typed `Partial`, not a fake TeX success. |
| `journal_records_local_database_and_negative_lookups` | Journal distinguishes local, database and absent lookups. |
| `font_map_type1_encoding_and_vf_reads_are_journaled` | Map/TFM/Type1/encoding/VF reads travel through the same attempt view and are journaled. |
| `hyperref_changed_source_second_pass_matches_clean_baseline` | Reviewed V11 original→edited pass 2 from the exact pass-1 aux/out equals a clean pass 2 from the same baseline; sources are untouched. |
| `missing_file_and_changed_memory_source_are_reobserved_next_attempt` | A file appearing between attempts is observed (no negative cache); a changed memory source produces new output and never creates the disk source. |
| `fatal_attempt_cannot_be_committed` | A fatal PDF backend attempt returns `CommitError::FatalAttempt` and publishes no PDF/aux/log. |
| `device_output_is_explicitly_refused` | `/dev/null` and similar device targets are refused rather than silently written. |
| `relative_texinputs_finds_overlay_and_keeps_relative_display` | A generated file in a relative `TEXINPUTS` element resolves through the overlay and diagnostics keep `./extra/...`; disk scans also keep relative display. |
| `existing_writable_outputs_work_in_a_read_only_directory` | Preexisting writable log/aux/PDF in a mode-0555 directory compile and rewrite, matching native `File::create`; new files remain refused. |
| `dangling_symlink_is_written_through_and_preserved` | A dangling link is created through its target; the link is not replaced by a regular file. |
| `open_output_matches_native_bufwriter_visibility` | Small writes are invisible to size/read until close, then visible exactly as the native 8 KiB `BufWriter`. |
| `native_valid_long_output_name_is_published` | A 250-byte native-valid basename publishes; the old temp suffix would exceed NAME_MAX. |
| `log_and_pdf_hardlink_aliases_are_refused` | Log/PDF hardlink aliases and output/log aliases are refused before publication. |
| `regular_file_parent_is_not_a_directory` | An absent output under an executable regular-file parent fails at `\openout` (ENOTDIR), not only at commit. |

## Gated campaign (1)

`fixed_six_case_three_attempt_campaign` runs only with
`LRS_SESSION_CAMPAIGN=1`.  It reproduces the six fixed cases and schedules from
`docs/trial/incremental-foundation-measurement-2026-11-15/` (three frozen
ordinary runs plus three sequential session attempts per case), compares exact
PDF/log/full aux-suffix union and writes raw timing/hash TSVs.  The ordinary
suite lists and counts it but does not repeat the campaign.

## Fixtures

The tests create their TeX sources in isolated temporary directories.  External
inputs are read-only and hash-pinned in the predeclared measurement/reviewed
bundles:

- V11 hyperref pair:
  - `article-original.tex` SHA-256 `f53c6239572296d815421ee5a2a5f1b87872ea9e4a7bd867d6a95aeffa5083ab`
  - `article-edited.tex` SHA-256 `cd9bf88d6160f9d011ab0d2b2e415c39df7455d40f957cd79ca23100492ea2f8`
- gx PNG/JPEG assets: `docs/trial/benchmark-2026-11-11/fixtures/gx-assets/`
  (the image-change test uses `rgb8.png` then `palette2.png`).
- Six campaign cases: fixture files plus
  `~/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13/cases/<id>/prepared`
  and retained seeds under
  `~/.cache/latex-rs-incremental-foundation-2026-11-15/seed/<id>`, including
  14514 `main.listing`/`main.ptc`.
- Genuine format: `~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
  SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

No binary fixture is added to the repository by this slice.

Fatal attempts (e.g. a PDF backend fatal) cannot be committed; `commit` returns
`CommitError::FatalAttempt` and publishes nothing.  This is the explicit
"failed attempts discard by policy" side of the recovered-error distinction.

`device_output_is_explicitly_refused` also proves a device output target is
refused rather than silently written as it would be by native `File::create`.

## Suite accounting

Final required run: `cargo test -j1 -p lrs-vm -p lrs-kpse` =
**621 passed / 0 failed / 66 ignored**, versus reviewed `587/0/66`: +34 tests
(33 session tests + `crates/lrs-kpse/tests/relative_cwd.rs`).  Four gated
private checkpoint controls were also rerun with `LRS_CHECKPOINT_FORMAT` and
passed: three loaded raw-file observation tests and the
source/environment/aux/open-stream negative test.  Existing ignored controls are
unchanged, and no checkpoint implementation was modified.
