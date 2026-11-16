# Private shipped-page snapshot threshold — contract

Actual UTC 2026-11-16T16:58Z (launch window). Base
`a8e40130663714056fd80afdb883d52731c90b78`; reviewed private source
`cf3a3f7220e1be47e7f366e1c921f4e714d978a0`, crates tree
`bd63056cc2dc0829352682e3c4704ca39bcae5ae`, accounting 687/0/66/schema 33.
This document is the pre-implementation contract; it is not a public API or a
checkpoint policy.

## Feature boundary

Extend the existing crate-private `SnapshotBoundary` and
`CompileAttempt::try_run_until` path with one explicitly requested positive
shipped-page threshold. No ordinary CLI, public API, editor, automatic
selection, page-indexed pool/eviction, multi-checkpoint manager, COW/fork,
daemon, preview, allocator/profile/capsule module, format/schema/wire change or
new cap is in scope.

- `ShippedPageTarget` is a checked positive count. Zero and negative requests
  are unrepresentable in the boundary and are also refused by a typed
  constructor result before a `Prepared` attempt is touched; no panic.
- Pause at the earliest existing safe top-of-`main_control` boundary at which
  actual shipped pages are **at least** the requested target. One output
  action may ship more than one page before that boundary, so the contract does
  not promise an exact count or a pause inside shipout. `AttemptStatus.pages`
  and the captured VM's `total_pages` are the actual count; the snapshot
  records the requested target only as its boundary diagnostic.
- A target beyond job completion runs to `Finished` with the existing normal
  finish/file-close/publication rules and cannot produce a paused snapshot.
- `EndPreamble` and `AfterFirstShipout` calls and semantics are unchanged.
  A target of one pauses at the same safe boundary as `AfterFirstShipout`.
- Pending token/reswitch dispatch once, complete typed ownership,
  status/phase/paused lifecycle, admission, prefix/source binding, readset
  guards, late lookup/resource receipts, commit poison, edited derivation and
  publication are unchanged. Ordinary dispatch gains no per-token work.
- One immutable `SessionSnapshot` remains the manually retained checkpoint;
  independent edited branches continue to be the mechanism. Source read-ahead
  may still make an edit unavailable; that refusal is fail-closed and leaves
  the paused owner usable.

## Required proofs

1. Retained 27-page 02010 warm-aux fixture with the existing actual
   end-suffix insertion: requested 10, 20 and 25 pause at an actual count
   `>= target` with an unread source suffix and a valid prefix binding.
2. For each target, an edited branch from the frozen snapshot matches a clean
   edited in-memory PDF/log/aux/out map and terminal from the same immutable
   template; unchanged durable inputs stay byte/metadata identical before
   commit.
3. Two distinct edits from one snapshot, the original paused owner's clean
   continuation, actual page status and lifecycle metadata.
4. Genuine hyperref pass-2 page-1 control with PNG, JPEG and imported PDF via
   the new target, retaining the old `AfterFirstShipout`/`EndPreamble` paths.
5. Checked zero/negative refusal before attempt mutation, target-one
   equivalence with `AfterFirstShipout`, and beyond-end `Finished` with normal
   commit and no paused snapshot.
6. A later-page changed consumed prefix refuses at admission and a cached
   dependency changed after admission poisons commit before publication; all
   durable outputs and the paused owner remain usable.
7. Multiple-shipout overshoot is **untested**. Two legal synthetic sources were
   attempted by the owner: nested explicit `\shipout` inside a box, and a
   custom `\output` routine that ships two boxes per invocation. Both still
   exposed each `\shipout` as a separate top-of-loop boundary and paused
   page-by-page, so neither produced an actual count above the request on this
   interpreter. The exact-count 02010 rows are fixture observations, not
   overshoot evidence. The production predicate intentionally remains
   `actual >= requested`; an overshoot row would require a legal action that
   ships multiple pages inside one dispatch or otherwise bypasses the existing
   per-token loop boundary.

The full native suite runs once on final source with `LRS_SNAPSHOT_PROOF=1`,
and the new heavy proofs are also run explicitly. No timing campaign is part
of this feature; the research timings are not a feature-performance claim.
