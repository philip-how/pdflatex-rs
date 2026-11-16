# Private progressive paused-owner continuation — contract

Actual UTC 2026-11-16T18:05Z (implementation launch). Base
`d3a87ba7773a9bf505dfff8e96e11df591a96c64`; reviewed private source
`cfcd31a0013ebda5660c332ff2544fe5a111ce6a`, crates tree
`314eebe446afe94998ef38dff44fcb8986b7e60d`, accounting 693/0/66/schema 33.
This is a pre-implementation contract, not a public API, checkpoint policy or
release promise.

## Feature boundary

Add one crate-private operation on an existing paused `CompileAttempt`:
continue the SAME original compile until a strictly later positive absolute
shipped-page target is reached, then pause again. Reuse the checked
`ShippedPageTarget`; no new public/editor/CLI route, automatic selection,
page-indexed pool/eviction/retention policy, COW/fork, daemon, preview,
capsule, schema, format or cap change.

- The request is refused with a typed error before phase/VM/host/output
  mutation when the attempt is not paused, or when the requested target is
  `<=` the actual current shipped-page count. The rejected paused owner stays
  usable.
- On acceptance the already-fetched pending token is dispatched exactly once
  with the existing tracing/reswitch handling, then a private pause-capable
  loop runs without inserting `\everyjob` again. No `start_job`, prefix replay,
  startup banner, source refetch, pending-token drop or normal-dispatcher
  refactor. `main_control_loop` gains no per-token branch or work.
- Pause at the first existing safe top-of-`main_control` boundary whose actual
  `total_pages >= target`. As with the accepted page threshold, an output
  action may overshoot before that boundary; status and captured VMs carry
  actual pages, while `paused_at` records the requested target as diagnostic
  metadata.
- Job end before the target returns normal `Finished`, with existing
  `finish_after_control`/final cleanup/file close exactly once, no paused state
  and no phantom snapshot. Old `try_continue`, `try_run_until`,
  `EndPreamble`, `AfterFirstShipout` and `AfterShippedPages` callers are
  unchanged; ordinary CLI behavior is unchanged.
- `run_time` keeps the existing continuation semantics (most recent segment
  only), and copied owners/session identity remain the existing immutable
  snapshot identity.

## Required proofs

1. One original 02010 warm-aux owner progresses page 1 → 10 → 20 → 25 →
   finished with no prefix recompile; complete original PDF/log/all outputs and
   terminal match a clean uninterrupted in-memory run.
2. At most two manually retained paginated snapshots exist in that proof; an
   earlier snapshot remains unchanged after the owner advances and a later
   snapshot is captured.
3. Older and later snapshots branch through the existing actual post-capture
   unread end-suffix edit against the same immutable pass inputs, matching clean
   edited artifact maps and terminal. Two distinct edits are published from the
   immutable later snapshot with source/pass baseline restored between
   publications, without pass-2→pass-3 drift.
4. A changed consumed prefix refuses before mutation and a cached aux changed
   after admission poisons commit before publication; durable files and the
   paused owner remain usable.
5. Genuine hyperref pass 2 with PNG, JPEG and imported PDF exercises progressive
   continuation and an edited branch.
6. A plain explicit probe covers an injected `\everyjob` once, a source marker
   emitted once after the pause, command tracing, recoverable error flow and
   exact equality with an uninterrupted run. The token actually pending at the
   observed LaTeX `\shipout` wrapper boundary is an internal `let` control
   sequence, not the source marker; no direct marker-token identity is claimed.
   Claims are limited to markers actually present.
7. Equal/backward requests, zero (checked type), non-paused Prepared/Finished,
   beyond-end `Finished`, failed capture + retry and old continue-to-completion
   semantics are covered. Dynamic multiple-shipout overshoot remains UNTESTED;
   the accepted `actual >= requested` source predicate is not a new overshoot
   proof.

No timing campaign or corpus/format claim is part of this slice. The final
full native suite runs once on final source with `LRS_SNAPSHOT_PROOF=1`, plus
explicit focused new proofs, then one independent read-only DeepSeek pre-review
and owner repair before root Sol HIGH review.
