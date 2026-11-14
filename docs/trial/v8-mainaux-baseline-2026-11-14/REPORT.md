# V8 private loaded-format profile: genuine second-pass main-auxiliary input baseline

Status: **implementation candidate; independent Sol HIGH review required.  This
report is not a self-GO, merge approval, public API, editor or general-LaTeX
claim.**

- First actual UTC: **2026-11-14T16:14:26Z** (Saturday, allowed).
- Evidence write: **2026-11-14T16:58:42Z**.
- Prepared manager base: `7c9fa2a0` (contains reviewed V7 restart+retry source
  `d2ad7e9`/approved `dbb9212` and the package-readiness docs).
- Feature branch: `t3/loaded-aux-checkpoint-profile`.
- Implementation commit: `50cf1211f470573af828e35707575deb3ba6f8f5`
  (tree `f01c7b813e750e9ab0c3796ff2d9251bb85ad329`).
- `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read and not
  modified.  The supplied hard stop is pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound to manager
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next `2026-11-16T00:55:00Z`; it was
  not independently polled and applies.
- Retained format unchanged, not rebuilt: `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  11,326,570 B, SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

## What was implemented

A separate private V8 capsule family (magic `LRSCKPT8`, version 8, frame
`LRSCKFR8`, profile
`loaded-format-stable-vmode-latex-article-mainaux-input-baseline` r1) for one
genuine second LaTeX pass.  It is neither a relaxation of V2/V3/V6/V7 nor a
change to schema 33, the ordinary `.lfmt` loader or the CLI.

- [loaded_aux.rs](/home/philip/.t3/worktrees/latex-rs/t3-2b9ff0dd-f6421e52cd036191/crates/lrs-vm/src/checkpoint/loaded_aux.rs)
  is the new family.  It reuses V7 exact-format preparation, provenance,
  handler rebuild, dependency/environment/negative-VF checks, main raw-prefix
  edit contract, current-buffer rule, unread-suffix installation and rollback.
- [lib.rs](/home/philip/.t3/worktrees/latex-rs/t3-2b9ff0dd-f6421e52cd036191/crates/lrs-vm/src/lib.rs:1100)
  adds tracking-only read-time provenance.  `start_input` records the exact raw
  bytes/canonical path/size/SHA-256/read-time mtime only for
  `$cwd/<job>.aux`, only when the crate-private tracking constructor was
  selected before execution.  Ordinary VMs do not copy, hash, classify or
  canonicalise this input path.
- [input.rs](/home/philip/.t3/worktrees/latex-rs/t3-2b9ff0dd-f6421e52cd036191/crates/lrs-vm/src/input.rs:205)
  uses the one-read seam (`read_file_lines_with_bytes`) so the bytes recorded
  are the bytes translated, not a later reconstruction.
- [io.rs](/home/philip/.t3/worktrees/latex-rs/t3-2b9ff0dd-f6421e52cd036191/crates/lrs-vm/src/io.rs:202)
  records the successful `\openout` event with canonical target and a runtime
  sequence number.
- [loaded.rs](/home/philip/.t3/worktrees/latex-rs/t3-2b9ff0dd-f6421e52cd036191/crates/lrs-vm/src/checkpoint/loaded.rs:82)
  carries `AuxInputBaseline` separately from `AuxStreamIdentity`.
  `capture_file_history` uses the read-time baseline only for the bound
  auxiliary record; every other record keeps full current-disk/translated
  equality.  `capture_aux` permits `created_new=false` only when that exact
  canonical auxiliary has a bound read baseline ordered before the matching
  output open.
- Raw receipts keep their old serialized layout.  A V8-only phase array records
  whether each observation happened before the run's own `\openout` (input
  baseline) or after it (owned output).  Input-phase auxiliary results are
  recomputed from the exact baseline bytes/metadata (size, MD5, dump, mod
  date); post-openout auxiliary receipts are refused rather than exempted by
  path.  External receipts keep the full V6 capture/resume re-observation
  contract.

At resume the capsule's input bytes are validated as capsule evidence
(hash/length/translated lines/path/file record/read-before-open ordering), and
the current disk auxiliary is validated separately as the captured **new
output prefix** (`validate_aux`).  Current disk is deliberately not required to
equal the old input.  Rollback restores the captured new output prefix (8 B in
the measured run, not the 66 B pass-1 input) and removes only attempt-created
outputs; resume never truncates or replays the prefix.

## Real multipass proof

Fixture: one plain `article`, one main auxiliary, natural returned-main
pre-first-shipout boundary.  The first paragraph references `sec:first` from
the pass-1 auxiliary; the unread suffix is edited after capture.

1. Native pass 1 created the 66 B auxiliary
   `b330e8117a80d4435e85d4984025467625fad3457603a9c930e771fadf73b184`
   (`\relax`, `\newlabel{sec:first}{{}{1}{}{}{}}`,
   `\gdef \@abspage@last{1}`).
2. Pass 2 capture (`capture_loaded_aux`) recorded FileData record 4's exact
   read-time input baseline (66 B, same SHA-256, `read_seq=0`) before the
   matching `\openout` (`open_seq=1`).  Its own durable output prefix at the
   boundary was 8 B /
   `3345a075a22fb3bbc04567a1e5660ed0240d53f5881f458a2234dcd42a78d335`.
   Refusal-free-capture proves the pre-open `\pdffilesize article.aux`
   receipt was validated against the 66 B input, not the 8 B output prefix.
3. OS exit; the source suffix was edited on disk.  No original-source or
   original-aux backup existed during resume.
4. A fresh tracked process restored the V8 capsule and finished.  Final
   log/PDF/aux equal a separate clean edited pass 2 started from the **same
   pass-1 auxiliary**:

| artifact | bytes | SHA-256 | equal clean edited |
|---|---:|---|---|
| resumed/clean log | 2,826 | `54a32b64e1a47eb5c36090156885ecb89ccebf102f4780d3bfdaecd79b058c4a` | yes |
| resumed/clean PDF | 29,986 | `69f790ae0c6ed2b7aae9b3af9d15235333ca2dba6146c2bbb2ec96c276f8227c` | yes |
| resumed/clean aux | 102 | `6161099f2fcee5da0b3ec93ef5421c3794517be213cea11a08960612543f879f` | yes |

The uninterrupted original pass 2 differs (log `ed844079…`, PDF `ea0b19db…`,
aux 66 B).  The resumed log contains `PREFIX-MARKER-ONCE` once,
`REPLAYED-EVERYJOB` zero times, one startup banner, one `REF-BEFORE: FOUND`,
and `AFTER-CHECKPOINT: SAVED-MACRO/42/1`; the captured prefix was not replayed
and the saved macro/register/page state was used.  The same case is still
refused by V7 at capture with `file history record 4 ... no longer translates
to the lines actually read`; the unchanged first-pass V7 positive control
still captures.

## Raw-receipt event-time controls

A separate fixture invoked `\pdffilesize`, `\pdfmdfivesum file`,
`\pdffiledump`, and `\pdffilemoddate` on `\jobname.aux` in the preamble, before
the auxiliary was opened for output.  All four were classified
`AuxInputBaseline` and validated against the 66 B read baseline; the document
still resumed to exact clean-edited PDF/aux (the log's explicitly requested
mod-date text differs only because the two copies of pass-1 aux have different
mtimes).  Moving one of those calls after `\begin{document}` (after
`\openout`) makes capture refuse with “durable output prefix cannot certify
its event-time bytes”.  This is intentional: the output stream is buffered, so
the durable prefix is not evidence of what a post-open utility saw.

## Negative controls (all before effects)

26 re-encoded semantic capsule mutations plus independent controls pass with
the captured log/aux unchanged and no PDF:

- input baseline bytes, length, SHA-256, translated-line digest, file index,
  path, open stream, and read/open ordering;
- output prefix bytes, position, stream id/register association;
- auxiliary history length/digest, non-main package history, dependency,
  main raw prefix, current buffer, restored auxiliary lines;
- input-phase receipt result/target and post-openout phase refusal;
- receipt/phase count mismatch, format digest, engine identity, profile
  version, capsule version;
- unrepaired frame integrity, current disk equal to old input (refused),
  missing output prefix, tracking-disabled capture/resume, V7/V8 family
  exclusion;
- injected second append-handle failure leaves the same VM fresh and the
  in-process retry succeeds with exact output;
- late unrecorded lookup rolls back to the captured **new** 8 B prefix,
  removes only attempt-created outputs, and preserves unrelated files.

## Verification actually run

- Final native suite, exact source commit:
  `cargo test -j1 -p lrs-vm -p lrs-kpse` → **573 passed / 0 failed / 56
  ignored** in 24 sections.  Baseline was 573/0/53; the three new tests are
  `#[ignore]` format-dependent controls.
- Focused V8 + existing auxiliary controls:
  `cargo test -j1 -p lrs-vm --lib 'checkpoint::tests::loaded_aux_' -- --ignored --nocapture --test-threads=1`
  → **6 passed / 0 failed** (3 new V8 tests + 3 existing V6/V7 auxiliary
  controls).
- Existing loaded ignored controls:
  `cargo test -j1 -p lrs-vm --lib 'checkpoint::tests::loaded_' -- --ignored --nocapture --test-threads=1`
  → **30 passed / 0 failed**.  This includes the V7 first-pass/suffix-edit
  positives, V6 unchanged-source controls, receipt, alias, association,
  rollback and framing tests.
- No full 108, reference, timing, performance or format build was run.  The
  retained format and its SHA were unchanged.

Raw focused/final logs, the positive machine-readable results, actual
original/edited fixtures and pass-1 aux are in `raw/` and `fixtures/`;
`results.json` records the hashes and counts.  `MANIFEST.sha256` excludes
itself.

## Limits and remaining blockers

- One plain `article`, one main auxiliary, pre-first-shipout, closed
  resources, identity xord/no TCX, pristine PDF/font runtime.  Hyperref,
  microtype, PDF document/object/second-stream and font-code/expansion stores
  remain unsupported and untouched.
- Post-openout auxiliary utility receipts are refused; only event-time
  input-phase receipts are certified.  Legitimate post-open growth is not
  re-observed as input.
- The existing post-`\openout` capture truncation limitation remains: this
  profile proves the actual read and owns the subsequent output; it is not a
  crash/filesystem transaction or a prevention guarantee.
- Capsule frame integrity detects accidental corruption, not a hostile
  forger.  A pre-job auxiliary change is not detectable without an established
  read-time identity; the tested controls are the observed observation/read/
  open/capture boundaries.
- No public API, primitive, editor, CLI, per-token work, broad package or
  general LaTeX support is added.  Corpus accounting remains **106 verified
  full passes + two accepted limitations**; font-six deferral unchanged.
- No timing campaign or speed claim; earlier V6/V7 restart measurements are
  not V8 performance evidence.
- Independent Sol HIGH review of the exact implementation commit is required
  after this candidate; this report is not self-approval.
