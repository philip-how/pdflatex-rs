# Loaded-format checkpoint: raw-file observation guard (2026-11-14)

Status: **compiled crate-private repair candidate; focused controls green;
not a self-GO.**  This closes the remaining F2-R finding reported for exact
candidate `d43aba92fd931c89ff92f546e1696236d3b40716` in
[`/var/tmp/review-loaded-d43aba92/REVIEW.md`](/var/tmp/review-loaded-d43aba92/REVIEW.md).
The historical `LATEX-LOADED-FORMAT-CHECKPOINT-REPAIRS-2026-11-14.md` and its
evidence directory are unchanged.

- First actual UTC this run: `2026-11-14T10:10:54Z`, Saturday.  The manager
  verified the bound pause before launch; the supplied Monday
  `2026-11-16T00:55:00Z` hard stop was not polled here.
- Prepared manager trial base `397e1d9` (which contains `5b28748` and the
  manager's raw-file gap note).  The dependent candidate was merged with an
  explicit `--no-ff` merge of
  `d43aba92fd931c89ff92f546e1696236d3b40716`
  (`origin/t3/repair-v4-review-findings`) as `9d3e3ec`; manager notes and
  `PLAN.md` are preserved unchanged.
- Tested source: **`486fb47afc60249e4dce40ba83cf607d7f1e7b47`**.  Own build
  target `/var/tmp/latex-raw-obs-target`, `CARGO_INCREMENTAL=0`,
  `CARGO_BUILD_JOBS=1`, `TMPDIR=/var/tmp`.  Lib test executable SHA-256
  `cb5eb7fe23ae0dd8ef35367ee43805ad48c198569b7ef5beeb68ad48cabfa02b`.
  Retained genuine schema-33 format was reused, never rebuilt:
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  `11326570 B`, SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

## F2-R repair

The old capsule compared current disk bytes only through the normal
translated-line seam, then hashed the current raw bytes.  It therefore
certified normalized input-text equality while a raw-only trailing-space
change could leave a previously observed `\pdfmdfivesum file` result in
captured State.

The repair adds a **runtime-only observation ledger** outside serializable
`State` (so schema 33 and the V5 capsule DTO layout are unchanged).  The four
pdfTeX raw-file utilities record the exact request, resolved path, offset/
length (for `\pdffiledump`) and a length/digest of the bytes they actually
returned:

- `\pdfmdfivesum file`
- `\pdffiledump` (nonempty range; length zero performs no file read)
- `\pdffilesize`
- `\pdffilemoddate`

At capture, each retained observation is reproduced through the same
`pdfutil` path against the current disk.  A changed path, size, digest,
modification date or dumped range produces a typed `raw-file` rejection
**before** `State` is snapshotted, before any capsule is written, and before
any live VM/Host state is replaced.  Missing-file observations are recorded
too and rechecked, so a file appearing or disappearing is refused.  The
ledger is bounded at 1024 distinct observations; overflow itself refuses.
`\pdfmdfivesum{string}` takes the ordinary string branch and is not recorded.

The one captured auxiliary output is excluded from revalidation: ordinary
LaTeX/l3 probes `\jobname.aux` early, then legitimately grows that file during
the same run; native execution carries the same early snapshot, and the
capsule already binds the auxiliary's opened spelling, canonical path,
durable prefix and append handle.  All other observed paths are revalidated.

### Guarantee and exclusions

This is a bounded correction, not a general raw-filesystem tracker.

- Enforced: normalized input-line equality, current raw disk identities for
  the captured file history, and reproduction of every recorded utility
  observation at capture (apart from the run-owned captured auxiliary).
- Not claimed: identity/provenance of every original raw read performed by
  ordinary `\input`; only the normalized translation is bound for those.
  Raw-only changes that no recorded utility observed remain semantically
  irrelevant and can capture/resume when the translated lines and bound files
  still match.
- A raw-only change to a package after input normally refuses here because
  ordinary LaTeX/l3 itself calls `\pdffilesize` on that package; this is
  actual VM/Host runtime tracking, not a source grep.  The prior reviewer
  “no explicit digest” companion now conservatively refuses for that reason.
- Files changed **after** capture remain outside this capture-time repair.
  Files in `FileIdentity` history are still checked byte-for-byte at resume;
  a utility-only file not in input history is represented by the retained
  State result, not re-executed on resume.
- Accepted limits are unchanged: no general observer/crash/cleanup
  transaction, no post-openout truncation rollback, one article/one aux/
  pre-first-shipout profile, no groups/conditionals/parameters/live frames,
  pristine PDF runtime, no unknown future resources, no public CLI/editor
  surface, no corpus/format-build/benchmark claim.

## Compatibility identity

`LOADED_PROFILE_VERSION` is now `3` and the engine identity ends
`checkpoint-v5-loaded-format-oneaux-r3`.  The serialized capsule DTO layout and
schema 33 are unchanged, but the profile contract changed.  An r2 capsule is
rejected as `IncompatibleEngine`; profile version 2 is rejected as
`IncompatibleProfile`.  Existing focused controls exercise both refusals.

## Verification (exact tested source)

- Focused loaded controls (`cargo test -p lrs-vm --lib
  checkpoint::tests::loaded_ -- --ignored --nocapture --test-threads=1`):
  **14 passed / 0 failed** (`focused.log`).  This is the previous ten loaded
  controls plus four new tests:
  - raw utility observations (file MD5, dump, size, moddate and a missing
    size) capture/resume when the disk is unchanged;
  - a post-observation normalized-equal MD5 change is detected **in-process**
    through the actual primitive and refused;
  - the exact FIFO raw-semantic case is refused at the live probe, then the
    **same VM** continues and produces native-equal log/PDF/aux;
  - string MD5 remains ordinary, and the ledger resets on new VM/format load.
- Final native suite (`cargo test -p lrs-vm -p lrs-kpse`): **572 passed /
  0 failed / 39 ignored** (`full-suite.log`).  The ignored count rises from
  35 to 39 because of the four new opt-in loaded tests.  No workspace 618
  claim, no full-108/reference/format-build/benchmark run.
- Exact reviewer raw-semantic repro driven through the new executable:
  capture exits **20** with
  `raw-file: pre-capture pdfmdfivesum file observation for "reviewpkg.sty" no
  longer matches the current file ...`; no capsule and no PDF are produced.
  OLD package MD5 `CCEB4031FE6E443175B06DEC8086E9CB`, NEW package MD5
  `D02F760290628D7BD70F0CA795E18DFC`, both 25/29 bytes with identical
  normalized lines.  (`reviewer-exact/raw-semantic.stderr`.)
- Reviewer normalized companion (`normalized.py`) now conservatively refuses
  with `raw-file: pre-capture pdffilesize observation for "reviewpkg.sty" ...`
  because the actual package load probes its size.
  (`reviewer-exact/normalized.stderr`.)
- Normalized raw change with **no utility observation**: changing the main
  source's line endings/trailing spaces at a closed FIFO before capture exits
  0; fresh resume and native both exit 0 with identical PDFs
  (`c664854...afce3`) and auxiliaries (`b330e811...b184`).  This shows the
  guard is not a blanket normalized/raw identity claim.
- String-MD5 control captures and resumes to the same PDF; no raw-file
  rejection.

`raw-observation-proof.py` is a self-contained rerun of the raw-semantic,
normalized-main and string-MD5 cases.  It requires `EXE` (the lib test
executable) and optionally `FORMAT`/`WORK_ROOT`.

## Evidence and hashes

This directory is the new tracked archive; the old evidence is untouched.
`MANIFEST.sha256` excludes itself.  Key artifacts:

- `raw-semantic/capture.stderr` and `capture.stdout`: intended rejection.
- `normalized-main/`: capture/resume/native proof, including both PDFs and
  auxiliaries.
- `reviewer-exact/`: stderr from the exact reviewer scripts run against the
  new executable.
- `summary.json`: machine-readable results and binary/format hashes.
- `source-diff.patch`: source diff `d43aba92..486fb47` for
  `crates/lrs-vm/src`.
- `focused.log`, `full-suite.log`: actual test outputs.

No source edits were made to manager notes or `PLAN.md`.  This report is not a
self-GO; the manager's focused HIGH recheck remains the acceptance step.
