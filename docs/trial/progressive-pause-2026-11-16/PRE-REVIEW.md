# Independent DeepSeek read-only pre-review

One authorized independent DeepSeek pre-review ran on exact source
`2761babe3a53fadb02047d12aa68dc6c88694ddc` (crates tree
`eb9fb4502705f4c7d79e8fceac2431337673e8e7`), base
`d3a87ba7773a9bf505dfff8e96e11df591a96c64`, contract commit `00a33a9f`.
It used the frozen pre-review helper
`/var/tmp/lrs-progressive-pause-2026-11-16/helpers/lrs_vm-libtest-prereview`,
101,341,736 B, SHA-256
`053d9066aa2c77a49c85b9c6513acc1129333abd10fbc4e9ca266eb66cfd65d6`,
405 named tests. It was read-only: no source edits, no builds, no broad
campaign and no grandchildren. Its output was confined to
`/var/tmp/review-progressive-pause-2761babe/`.

## Verdict

**GO-with-conditions** for the pre-review scope. No P0/P1 findings. One P2
evidence-documentation overclaim. The reviewer explicitly did not issue the
final merge gate; root Sol HIGH review remains required.

## P2 finding and repair

`crates/lrs-vm/src/session/progressive_pause_tests.rs` function doc said a
known source token followed the first explicit `\shipout` and was therefore the
pending token at the page-one pause. The frozen helper observed
`PROGRESSIVE plain pending page1=Some("let") page2=Some("let")`: LaTeX's L3
`\shipout` wrapper makes the pending token an internal `let` control sequence,
not the following source marker. The inline comment, contract and assertions
were already honest; only the function doc overclaimed.

Owner repair in source commit `35b1c2c0` replaced that doc with the caveat. No
production code changed. The six focused new proofs, the 13 old
snapshot/page-threshold neighbors, and the final full suite were rerun after
the repair.

## Reviewer's contract assessment

- Refusal ordering: `snapshot.rs` checks paused phase and actual pages before
  setting `Running`; no phase/VM/host/output mutation. Tested for Prepared,
  Finished, equal and backward targets with pending token/cursor/status/
  `run_time`/artifacts/durable baseline unchanged.
- Target type: existing checked positive `ShippedPageTarget`; no unchecked
  path. `target <= actual` refuses.
- Continuation: pending token dispatched once via the shared tracing helper;
  then the pause-capable body without a second `\everyjob`. `main_control_loop`
  untouched and no per-token work. No `start_job`, prefix replay or banner.
- Pause metadata: actual `total_pages` in status/captured VMs; `paused_at`
  records the requested target. Dynamic overshoot remains untested and
  unclaimed.
- Finished path: `finish_after_control`, clear paused state, `finish_phase`;
  beyond-end and ordinary finish produce `Finished`, no phantom snapshot.
- Older paths: `try_continue`, `try_run_until`, `EndPreamble`,
  `AfterFirstShipout`, `AfterShippedPages` callers unchanged; focused old tests
  pass.
- `run_time`: per-segment overwrite, not cumulative; refusals leave it
  untouched. The reviewer noted only a timing-acquisition nuance between the
  new finish path and old `try_continue`; there is no output/status effect and
  no timing claim.
- Proofs: the six new tests cover the one-owner 02010 sequence, two retained
  snapshots, older/later branches and two later-snapshot publications, prefix/
  cached-aux refusals, hyperref pass 2, plain everyjob/tracing/error probe and
  the refusal/beyond-end/failed-capture matrix.
- Helper visibility: making page-threshold helpers `pub(crate)` is test-only;
  no production exposure.
- Negative claims: only the P2 doc comment overclaimed pending-token identity.
  Overshoot is untested; no timing/corpus claim.

## Reviewer executions

Read-only git/file inspection included `git status`, `git rev-parse`,
`git diff`, `git show`, `sha256sum` and the frozen helper `--list`. No
`cargo`, `rustc`, `make` or other compiler/build command ran. Focused serial
executions with the frozen helper and `LRS_SNAPSHOT_PROOF=1`:

- `session::progressive_pause_tests` → **6/6 passed**.
- `session::page_threshold_tests` → **6/6 passed**.
- `session::snapshot_tests` → **7/7 passed**.

The frozen helper SHA-256 matched the supplied pin and `--list` reported 405
tests. The reviewer made no edits, commits, pushes, checkouts, resets, builds,
children or background tasks.

## Limits

This pre-review covered only the declared private progressive paused-owner
slice and its proofs. It is not a root acceptance, merge approval, public API
approval, dynamic-overshoot proof, timing claim or corpus claim.
