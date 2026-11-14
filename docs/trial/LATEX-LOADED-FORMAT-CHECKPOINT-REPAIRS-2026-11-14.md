# Loaded-format checkpoint: V4 review repairs (2026-11-14)

Status: **compiled crate-private repair candidate with focused controls green;
not a self-GO.**  This supersedes the HOLD status recorded for exact
`5a37fca` in [REVIEW.md](/var/tmp/review-loaded-5a37fca7/REVIEW.md) and the
open-items paragraph in the historical `REVIEW-REPAIRS.md`.  The original
evidence directory and its manifest are deliberately unchanged; this new
directory is the repair archive.

- First actual UTC this run: `2026-11-14T08:29:15Z`, Saturday.  Manager
  verified the bound pause before launch and supplied the Monday
  `2026-11-16T00:55:00Z` hard stop; it was not polled here.
- Prepared manager trial base: `a031f1d`, then an explicit `--no-ff` merge of
  the dependent reviewed checkpoint head
  `7f44a7e13dd1d24250cae4bbd7f761471ab01cf5`
  (`origin/t3/loaded-format-aux-checkpoint`, including manager F4) as
  `cbf7dc1`.  Local manager notes and `PLAN.md` were preserved unchanged.
- Retained genuine format reused, never rebuilt:
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  `11326570 B`, SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- `.lfmt` schema 33, the V2/V3 capsule families, full-source/prefix profiles
  and the ordinary CLI/editor surface are unchanged.  This remains one
  unchanged-source `article` run, one auxiliary output, no page shipped, no
  groups/conditionals/parameter stacks/live token frames.

## Envelope/version bump

The repair adds source/history metadata and buffer-association fields, so the
V4 capsule layout is no longer byte-compatible.  The new family is explicit:
magic `LRSCKPT5`, frame `LRSCKFR5`, envelope version `5`, profile version `2`,
engine identity `...checkpoint-v5-loaded-format-oneaux-r2`.  Old `LRSCKFR4`
frames are rejected by the frame check **before** bincode, so an old capsule
cannot be silently decoded into the new field layout.  No lossy identity or
schema-default shortcut is used.

## Review findings

| finding | repair | evidence |
|---|---|---|
| **F1 P1** validated `aux.path` but opened `aux.name` | `validate_aux` now canonicalizes the exact opened spelling and requires it to equal the validated canonical target before any effect; resume opens the validated canonical path, and the dynamic-aux lookup guard uses that canonical basename/path.  Exact spelling is retained only for diagnostics. | unchanged-capsule alias retarget (`controls/alias.out`): capture 0, resume `AuxMismatch`, unrelated `article.aux` unchanged, captured aux still `\relax`; re-framed `aux.name=keep.txt` control and unchanged-alias positive in `loaded_aux_opened_spelling_is_bound_to_validated_target` |
| **F2 P1** capture hashed current package bytes without proving they produced `FileData` | `capture_file_history` now compares each current file, through the normal `read_file_lines` input seam, with the retained translated `FileData.lines`; it rejects an already inconsistent buffered history before State is captured.  `FileIdentity` carries `lines_sha256` and `next`. | reviewer FIFO case (`controls/history.out`): OLDWORD package consumed, NEWWORD written before release, capture 20 with `file history record ... no longer translates to the lines actually read`; no capsule/PDF |
| **F3 P2** restored text was unchecked against source/history | `FileIdentity` line digests are checked on resume against current disk translation and against every restored `FileData` record's path, order, index, main flag, line digest and `next`.  The boundary report adds `input_line`, `input_first` and `buffer_sha256`; `check_loaded_state` also requires the current buffer line and `\endlinechar` to agree with the retained record.  All checks run before append handles are opened. | equal-length stored-source forgery (`controls/stored-source.out`): resume 40 `SourceMismatch: restored file history record 0 lines differ...`; buffer mutation control in `loaded_restored_source_and_buffer_association_are_checked`; artifacts preserved |
| **F4 P2** ordinary format load required UTF-8 canonical path | Manager fix preserved: successful ordinary loads need no canonical UTF-8 provenance; optional provenance is `None` when unrepresentable, and capture refuses without it. | ignored Unix genuine-format test with actual non-UTF8 byte path plus ASCII symlink still passes (`loaded_format_non_utf8_target_is_valid_for_ordinary_execution`) |
| **F5 P2** failed second append acquisition leaked guard/state | Both append handles (log, aux) are acquired into locals **before** `apply_host`, State publication, log flag or lookup-guard installation.  All publication after that point is infallible.  Failure leaves the fresh Vm and thread untouched, so ordinary lookups, a new format load and a same-Vm retry remain valid. | in-process injected acquisition failure test: failure returns `Io`, guard clear, `article.cls` lookup works, new format loads, same Vm retries to native-equal log/PDF/aux; process chmod control in `controls/append-failure.out` still returns `Io`/permission then fresh-process retry 0 |

The `ctrl`/`aux` opening, attempt-created output ownership, late-lookup rollback,
recorded-absence handling and pre-existing collision policy are otherwise
unchanged.  The accepted capture-side limitation remains: ordinary TeX
`\openout` may already have truncated a pre-existing path before the
post-open `created_new` check refuses; this is not a broader filesystem
transaction claim.

## Verification (final source)

Commands are in `run.sh`.

- Focused loaded controls (`cargo test -p lrs-vm --lib
  checkpoint::tests::loaded_ -- --ignored --nocapture --test-threads=1`):
  **10 passed / 0 failed / 0 ignored** (`focused.log`).  This is the
  original five loaded tests, the manager F4 byte-path test, the F1 alias
  positive/negative, F2 FIFO change, F3 source/buffer corruption and F5
  in-process lifecycle test.
- Final native Rust suite (`cargo test -p lrs-vm -p lrs-kpse`):
  **572 passed / 0 failed / 35 ignored** (`full-suite.log`).  The native
  count is unchanged from the last 572/0/30 result; the five extra ignored
  tests are manager F4 plus the four new opt-in loaded controls.  No
  workspace-wide 618 claim is made.
- Direct reviewer-style controls against the same test executable are
  archived under `controls/`: alias retarget, package change, stored-source
  forgery and read-only append acquisition/retry.  Each preserves the
  captured aux/log prefix, leaves unrelated files untouched, and refuses
  before a PDF.
- Fresh-proof hashes are in `green/RESULTS.txt`; resumed and native
  log/PDF/aux bytes are identical (`c664854...afce3` PDF,
  `b330e811...b184` aux, `9ac7058f...52d3` log).  No reference aux seeding,
  replay, saved macro count or same-process resume is used.

## Limits

No public checkpoint API/CLI/editor/source-edit feature, no general LaTeX
support, no after-shipout, image, group/save-stack or crash/observer
transaction.  No arbitrary-State authentication claim: the enforced contract
is exactly the claimed unchanged source/history/auxiliary association.  The
capture point is still the narrow tested active-`|` boundary.  No benchmark,
format build, full-108 corpus campaign or reference campaign was run.

Source/runtime overhead disclosure: manager F4's ordinary `load_format`
provenance canonicalizes the format path and computes a SHA-256 over the
format bytes when a UTF-8 canonical identity is representable, so that work
is paid by ordinary loads too.  The repair adds extra capture/resume
validation reads and translated-line comparisons only on the private
checkpoint path; the normal input reader/source seam and `.lfmt` schema are
unchanged.  No timing measurement or performance claim is made.

## Scope summary

Source changes are confined to the private checkpoint profile and its tests,
plus one `Host` method that now only publishes an already-acquired append
handle (`crates/lrs-vm/src/checkpoint/loaded.rs`,
`crates/lrs-vm/src/checkpoint/tests.rs`, `crates/lrs-vm/src/host.rs`).
The normal input seam/source reader is unchanged; the extra work is
checkpoint-capture/resume validation only.  `.lfmt` serialization and
ordinary load/run ownership are untouched.
