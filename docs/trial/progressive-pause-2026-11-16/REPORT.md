# Private progressive paused-owner continuation — report

Actual UTC 2026-11-16, implementation/evidence window ~18:05–18:54Z. Base
`d3a87ba7773a9bf505dfff8e96e11df591a96c64`; final source
`35b1c2c02cf8bfa34f0382f867d8f12e5fda29ff`, crates tree
`1d04032fdb2a093a0d6be03b6ad27a04de30d49e`; contract
`00a33a9f` in this packet. Prior reviewed source was
`cfcd31a0013ebda5660c332ff2544fe5a111ce6a`, crates tree
`314eebe446afe94998ef38dff44fcb8986b7e60d`, accounting 693/0/66/schema 33.
This is a private crate-local feature report, not a final merge gate.
The root Sol HIGH review is still required; this document does not self-approve
or request a merge.

## What changed

Production is **+119/−14 lines** in two files:

- `crates/lrs-vm/src/dispatch.rs`: one shared pending-token dispatcher and one
  private pause-capable loop body. `main_control_until` uses the body after its
  existing one-time `\everyjob` insertion. New
  `main_control_continue_until` dispatches the pending token once, without
  `\everyjob` insertion, then uses the body. `main_control_loop` is byte-for-byte
  untouched and gains no per-token branch, callback or work.
- `crates/lrs-vm/src/session/snapshot.rs`: `SnapshotContinueError` and
  `CompileAttempt::try_continue_until`. It refuses non-paused attempts and
  targets `<=` actual current pages before setting `Running` or touching the VM,
  host or outputs. Accepted continuations pause at the first existing safe
  top-of-loop boundary with actual `total_pages >= target`; `paused_at` records
  the requested checked target, while status/captured VMs carry actual pages.
  Job end before the target uses the ordinary `finish_after_control` →
  `finish_phase` path exactly once, clears paused state and cannot expose a
  snapshot.

No admission, runtime guard, commit, cap, schema, format, capsule, public API,
CLI, automatic selection, pool/eviction/retention policy, COW/fork, daemon or
preview code changed. Existing `try_continue`, `try_run_until`, `EndPreamble`,
`AfterFirstShipout` and `AfterShippedPages` callers have unchanged behavior.
`run_time` keeps the existing per-segment overwrite semantics. Copied owners
and session identity are unchanged.

Tests are in `crates/lrs-vm/src/session/progressive_pause_tests.rs`; only
test-helper visibility changed in the adjacent page-threshold test module.
No ordinary production path changed, so ordinary CLI equality is supported by
source inspection plus the full `trace_logs` and `format_reload_equivalence`
tests, not a new benchmark campaign.

## Proofs actually executed

All runs used TinyTeX PATH, canonical target
`/var/tmp/hyperref-canonical-role-2026-11-15/target`, serial
`CARGO_INCREMENTAL=0 -j1`, `TMPDIR=/var/tmp`, `SOURCE_DATE_EPOCH=946684800`,
`FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, and `LRS_SNAPSHOT_PROOF=1` for
heavy proofs. The retained format was read, not rebuilt:
`/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
11,326,570 B,
SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

1. **One original 02010 warm-aux owner, no prefix recompile.** The test starts
   one attempt, pauses at page 1, continues the SAME owner to 10, 20, 25, then
   finishes at 27. Every target is checked as `actual >= requested`; this
   fixture measured exactly 1/10/20/25. The complete uncommitted PDF/log/aux/out
   map and terminal equal the clean uninterrupted in-memory run. No second
   `start`, `start_job`, `\everyjob`, banner or source-prefix replay exists on
   the continuation path.
2. **Two retained snapshots only.** The sequence manually retains the page-1
   and page-10 snapshots. Full test fingerprints and boundaries stay unchanged
   after the owner reaches 10/20/25/27 and after later captures/branches.
   No page-indexed pool exists.
3. **Older and later branches, two distinct publications.** The older page-1
   snapshot publishes edit 1; the immutable later page-10 snapshot publishes
   edit 1 and a distinct edit 2. Each branch matches a clean edited
   artifact map and terminal. The retained template is restored between
   publications by overwriting files in place (preserving aux/out inode,
   nlink, mtime) and removing published extras; whole `record_files`
   inventories (bytes, size, mtime, inode, nlink, SHA-256) equal the frozen
   baseline after every restore. There is no pass-2→pass-3 drift.
4. **Later refusals.** At page 10: a changed consumed prefix is refused during
   admission before mutation; a cached `main.aux` changed after admission
   continues and then poisons commit with `EditEpochChanged` before
   publication. Durable files are byte/metadata unchanged, and the same paused
   owner still finishes exactly at 27.
5. **Genuine hyperref pass 2.** The page-1 checkpoint continues to an actual
   page-2 pause and then finishes exactly. The edited page-1 branch matches its
   clean pass-2 map/terminal, contains PNG and JPEG image objects, a link
   annotation and an imported-PDF Form XObject (`PTEX.FileName` +
   `imported.pdf`).
6. **Plain explicit probe.** A real injected `\everyjob` message appears
   exactly once. `\tracingcommands=1`, a source marker after the pause, and a
   recoverable undefined control sequence are compared against an
   uninterrupted run; status, all artifacts and terminal are byte-identical.
   The actual pending token observed at the LaTeX `\shipout` wrapper boundary
   was the internal control sequence `let`, not the following source marker.
   The test and contract say so explicitly; no direct pending-marker-token
   identity is claimed. Exact trace/log equality is the dispatch-once evidence.
7. **Refusal/edge matrix.** Checked zero/negative targets, equal and backward
   targets at actual page 2, Prepared and Finished non-paused attempts,
   beyond-end target 9 finishing at actual 2 with normal commit, a refused
   capture followed by retry and the old `try_continue`, and owner usability
   after all refusals are covered. Dynamic multiple-shipout overshoot is
   **UNTESTED**; the `actual >= requested` source predicate and the accepted
   safe-boundary semantics are not a new dynamic overshoot proof.

Retained evidence has **14 exactness rows, 46 artifact rows and 14 terminal
rows**, with identical paired union digests:

```
progressive-02010-sequence  expected-original     417256  c59721b6…ab72
progressive-02010-sequence  owner-original        417256  c59721b6…ab72
progressive-02010-branch    expected-edit1        417323  12de9b56…392d
progressive-02010-branch    older-branch-edit1    417323  12de9b56…392d
progressive-02010-branch    expected-later-edit1  417323  12de9b56…392d
progressive-02010-branch    branch-later-edit1    417323  12de9b56…392d
progressive-02010-branch    expected-later-edit2  417466  18b6adf7…9ccb
progressive-02010-branch    branch-later-edit2    417466  18b6adf7…9ccb
progressive-hyperref        expected-original      45155  27d849db…3274
progressive-hyperref        owner-original         45155  27d849db…3274
progressive-hyperref        expected-edited        45155  42934fae…bb4b
progressive-hyperref        branch-edited          45155  42934fae…bb4b
```

The full 64-character digests and per-file lengths/hashes are in
`evidence/exactness.tsv` and `evidence/artifacts.tsv`. The five refusal notes
are in `evidence/refusals.tsv`.

## Final gates

- **Focused new:** 6 passed / 0 failed / 0 ignored, 35.52 s.
  `logs/focused.log`, SHA-256
  `ee041339759925f6b6a1f143255084c21009c9168e5d830157eb0ab3de9b3bb7`.
- **Focused old neighbors:** 13 passed / 0 failed / 0 ignored, 99.76 s
  (seven snapshot tests + six page-threshold tests, including the old
  boundaries and refusals). `logs/focused-old-neighbors.log`, SHA-256
  `857fff35d2c5defc85ced321331f8389c712e10fdd23953e1596548c72f18520`.
- **One final full native suite on final source:**
  `cargo test -j1 -p lrs-vm -p lrs-kpse` → **699 passed / 0 failed / 66
  ignored over 25 result sections**, exactly prior 693 + six new functions.
  `logs/full-suite.log`, 69,821 B, SHA-256
  `45995d2acb7f788e05918baf045174f50d0d235417212a9428316e5f08b6bd0d`.
  `trace_logs` and `format_reload_equivalence` passed in this suite.
- **Frozen final helper:**
  `/var/tmp/lrs-progressive-pause-2026-11-16/helpers/lrs_vm-libtest-progressive-final`,
  101,341,736 B, SHA-256
  `5ff9ae7f893efd039bed76bf1e0939deb5fe60f3874866ddc0d2f8a00163cdf1`.
  `--list` has 405 named tests; the six new names are pinned in
  `helpers/pins.json` and `helpers/test-list-final.txt`. The pre-review helper
  is preserved separately at
  `/var/tmp/lrs-progressive-pause-2026-11-16/helpers/lrs_vm-libtest-prereview`,
  SHA-256 `053d9066aa2c77a49c85b9c6513acc1129333abd10fbc4e9ca266eb66cfd65d6`.

## Independent pre-review

One authorized independent DeepSeek read-only pre-review ran on exact source
`2761babe` / crates `eb9fb450`, contract `00a33a9f`, using the frozen
pre-review helper. It made no edits, no builds and no children. Verdict:
**GO-with-conditions**. No P0/P1 findings. It found one P2 evidence-documentation
overclaim: a test function doc comment said the source marker was the pending
token, while the observed pending token is `let`. The comment was corrected in
`35b1c2c0`; the contract, assertions and proof were already honest. The full
suite and focused proofs were rerun after that test-only repair. The full
pre-review record is in `PRE-REVIEW.md`.

## Limits

Dynamic multiple-shipout overshoot remains UNTESTED; the source predicate is
`actual >= requested` at the existing safe top-of-loop boundary, with no exact
count or inside-shipout promise. The 02010 sequence, edit location and
hyperref control are single retained fixtures; read-ahead can make a suffix
edit unavailable. The pre-review is not the root Sol HIGH gate. No timing,
editor-latency, pdfTeX-comparison, corpus, format or public-API claim is made.
No merge, PR, main/trial/sibling push or automatic policy is part of this work.
