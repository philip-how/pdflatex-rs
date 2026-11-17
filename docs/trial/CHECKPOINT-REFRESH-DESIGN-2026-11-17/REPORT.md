# Checkpoint refresh after an early edit

Status: **docs-only design. No implementation, test run, build, campaign,
timing or GO.** Actual UTC 2026-11-17T16:32–17:03Z; prepared isolated branch
`t3/checkpoint-refresh-design` at `24aa681b`, inheriting accepted protected
source `18e582204eb3560b441f59fd089b689de14fdae8` and crates tree
`ae1e1f8efe2ec940529134b48c2d8125b42839c9`.

Authoritative brief read in full:
`docs/trial/publication-continuity-contract-2026-11-16/ROOT-CHECKPOINT-REFRESH-DESIGN.md`.

Inputs used as evidence, not re-run here:

- accepted source `18e58220` / crates `ae1e1f8e`; accepted suite
  **796/0/66/25 sections/schema33**;
- real 2401.02010 selector research
  `publication-continuity-contract-2026-11-16/ROOT-SELECTOR-WORKLOAD-2026-11-17/`
  (`REPORT.md`, `PRE-DECLARED.md`, `driver.patch`), independently checked by
  root at 625 checks / 0 failures. The driver patch was audited for its actual
  API sequence: it captures only the original owner, selects/admits/instantiates
  edited branches and commits; its only fresh-Session/C2 row is the separate
  recovery control. It contains no hidden branch capture or promotion.
- accepted continuity contract and source map in
  `publication-continuity-contract-2026-11-16/`.

No source, manager, PLAN or root-plan file was edited. No source/history/proof
artifact was deleted. No build was performed, so no first-build storage floor
is reinterpreted. Actual free space observed while reading was 3,816,652,800 B
(about 3.55 GiB), above the hard 1.5 GiB stop; this design requires no build.

## 1. Decision

Recommend the **staged replacement generation (alternative B)** as the first
refresh feature after an early edit:

1. The already-admitted edited branch continues through its normal page
   boundaries.
2. It captures a bounded set of **staged replacement snapshots** during that
   continuation. These are derived from the branch, not relabelled originals.
3. After the branch's real, verified commit succeeds at head `H+1`, the set is
   atomically promoted to a new checkpoint generation `g+1`.
4. The next late edit selects a newly valid near-page checkpoint instead of
   replaying the preamble.
5. Old checkpoints, old leases, old pool ids and old tickets are refused by
   generation/head/request facts. Old immutable snapshots are never repaired,
   reseeded or relabelled.

Alternative A (fresh Session, new original run, new pool, fresh capture run) is
**safe and remains the fallback/recovery path**, but is not selected as the
refresh feature:

- It pays a fresh full compile plus capture overhead after the early edit,
  duplicating work the admitted branch already performs.
- On the accepted real fixture, an early edit's continuation is about 242.7 ms.
  A fresh ordinary clean oracle is about 382.9 ms. A capture run plus a later
  late edit can therefore be worse for the immediate next edit and only pays
  back over several following edits. B uses the mandatory branch continuation.
- A has no meaningful current-source RED: the existing fresh-Session/new-pool
  primitives already compose. B has a concrete current refusal at
  `branch.snapshot()` and real source work to prove.

A's clean-pass question is answered explicitly in section 3: **an extra
preceding clean pass is not required merely to publish the capture run.** One
fresh capture run is itself a normal one-pass compile from the actual current
source/world and may publish directly. A separate clean pass is needed only for
caller-requested settling, and settling is not guaranteed. This design makes no
unstable-aux claim.

## 2. Why the early edit is the refresh point

The accepted real measurement is the governing evidence:

- Original captures were preamble/10/20/25 with raw prefixes 4462/46359/75306/
  92553 B (`REPORT.md`, actual captures table).
- `early1` at byte 7179 invalidated every later original prefix. The next late
  edit at byte 92725 could select only the preamble and cost a 242.975 ms
  continuation; ordinary clean oracle was 378.403 ms.
- Selection itself was only 7.878 ms; the cost was replay, not admission.
- All four sequence-2 passes matched independent actual-input clean oracles;
  aux was byte-identical; no refusal or retry occurred.

No admission microoptimization is justified by these facts; the refresh
mechanism, not selector tuning, is the material next step.

These are the report's phase/oracle observations, not a contiguous editor
wall-latency measurement; no timing was run here. The prior task's missed
explicit 4 GiB first-build floor is preserved as a process deviation, not
reinterpreted. This design builds nothing.

The research recommendation already says old captures must stay immutable and
be retired for new-source selection, with no owner reseed, edited-descendant
retention, automatic trigger or public API. This design supplies the missing
source-backed promotion contract.

## 3. Alternatives

### A. Fresh Session capture run, new original run/pool

Contract shape:

- Create a new continuity-enabled `Session` over the actual current cwd/output
  root and source. `Session::start` captures the current local baseline once,
  initializes the derived world from captured facts, mints a fresh request
  epoch, and allocates a new original `RunToken`
  ([mod.rs:590](../../../crates/lrs-vm/src/session/mod.rs#L590),
  [mod.rs:629](../../../crates/lrs-vm/src/session/mod.rs#L629),
  [mod.rs:713](../../../crates/lrs-vm/src/session/mod.rs#L713)).
- One progressive run pauses at actual boundaries and captures originals with
  a fresh `SourceOpen` receipt. Continue it to normal completion and commit.
- Retain into a newly constructed `SnapshotRetention`; drop or retire the old
  Session/pool. The new Session identity makes an old pool return
  `NeedsNewSession` because `same_session` compares the session pointer
  ([snapshot.rs:534](../../../crates/lrs-vm/src/session/snapshot.rs#L534),
  [retention.rs:476](../../../crates/lrs-vm/src/session/retention.rs#L476)).
- Old strong leases belong to the old Session; they cannot be selected through
  the new Session. A caller must not keep using the old owner. Cross-owner
  publication retirement is a caller-serialization obligation, not a new global
  registry.

Does the capture run need a preceding clean pass?

- **No for publishing the one-pass current result.** The capture run is itself
  a normal one-pass compile from actual source and actual aux/outputs. It
  observes them through the normal `SourceOpen`/`Read`/`Stat` path and publishes
  its own result at commit. A second pass is not required to make that
  publication factual.
- **Yes if the caller needs checkpoints based on newly changed aux.** The
  capture run's page-boundary checkpoints retain the aux observations read at
  its start. If the source edit changes semantic aux, those checkpoints are
  useful only for the old aux. An ordinary pass must first produce/commit the
  new aux; only then can a capture run produce useful new checkpoints. The
  clean pass is not a settling proof: multiple passes may still be required.
- **No general settling guarantee and no automatic pass.** A caller that wants
  a fixed-point aux must run ordinary passes until it chooses to stop and
  accepts the exact current bytes. That is outside the safe refresh slice and
  cannot be automatic.

B has the same semantic-aux boundary: it reuses the branch's already-read aux
and checkpoints; if that branch changes aux, the next admission refuses and a
fresh pass is required.

Tradeoffs: simple, uses a genuinely fresh physical `SourceOpen`, strongly
isolates old/new sessions, and is recovery after B promotion failure. Costs a
full VM/format/run and duplicate typesetting; old Session retirement is a caller
obligation, not enforced by a shared generation.

### B. Staged replacement snapshots during the admitted edited branch

Contract shape:

- The branch is already derived by `instantiate_edited`/`edit::derive`. It has
  an actual admitted edit request epoch `E`, expected pre-commit head `H`, and
  an `EditGuard` carrying the parent readset, original source baseline and the
  admitted edited digest/length.
- While the branch pauses at page boundaries, a new capture path creates
  **staged replacement** snapshots. It proves the source is the original
  `SourceOpen` plus the admitted edit, not a new physical open.
- Staged snapshots are not selectable and not "original". Their lineage is
  `StagedReplacement`; ordinary `retain` still rejects descendants.
- On branch commit success at head `H+1`, with no newer request and no change
  in source/head/generation/current world, promotion builds a new bounded
  checkpoint pool at generation `g+1`. Old generation/pool/leases become
  stale.
- The next late edit requests epoch `E+1`, selects the new near-page checkpoint,
  and commits at `H+2`.

Tradeoffs: reuses mandatory branch work; adds derived-source provenance,
generation, staging memory and promotion logic. It is only valid for a branch
that is actually going to be published; it cannot cover a branch that is
discarded, refused or Unknown. It does not make changed aux reusable.

### C. Third alternative considered

No third mechanism is simpler or safer. A speculative background/cadence
capture was rejected because the brief forbids automatic cadence, daemon,
parallel typesetting and a universal refresh system. Relabelling descendants or
reseed owner/world was rejected because it would invent source receipts and
bypass the exact checks the accepted source is built around.

### Comparison

| Dimension | A: fresh Session capture run | B: staged replacement promotion |
|---|---|---|
| Source proof | Genuine fresh `SourceOpen`; simplest | Explicit `DerivedFromEdit`; must not claim a new open |
| Work after early edit | One full fresh run plus captures | Reuses the admission branch's mandatory continuation; adds boundary clones |
| Immediate next late edit | May cost more than the old preamble fallback | Avoids preamble replay; new near-page checkpoint |
| Old pool/leases | Isolated by new Session identity; old owner must be retired by caller | Retired by generation/head/ticket checks in the same Session |
| Semantic aux | One-pass result is exact; no settling guarantee | Same one-pass branch result; changed aux refuses next admission |
| Failure recovery | Natural fallback/recovery | If commit/promotion refuses, old pool remains; use A for clean recovery |
| Complexity | 3-5 h, mostly proof/tests | 10-13 h, new private source provenance/generation/staging |
| Current-source RED | Weak (primitives already compose) | Concrete: edited branch capture refuses today |

B is selected because it is the smallest mechanism that actually avoids the
duplicated branch replay while preserving the accepted guards; A remains the
safe fallback and recovery path.

## 4. Selected contract in one paragraph

A staged replacement set is a bounded, immutable, non-selectable set captured
from one already-admitted edited branch, stamped with `(session, run, key,
generation from/to, request epoch E, head H->H+1, derived source revision)`.
Each snapshot is captured only while the branch is paused at a real boundary and
its `EditGuard` is unpoisoned. Capture re-reads the actual admitted source bytes,
verifies the guard digest/length, verifies the full translated line bank and
current unread prefix/cursor, and records `DerivedFromEdit` provenance; it never
fabricates a `SourceOpen`. Commit remains the unchanged production commit. Only
after `CommittedAttempt.continuity_head == Some(H+1)`, owner `Current`, same
request epoch, source unchanged and world valid, promotion builds the complete
new pool and then advances generation. All-or-nothing; failure leaves the old
pool and generation untouched. Stale generation/head/request/source/world/
partial-Unknown all refuse before any new durable write. No automatic trigger,
public API, cadence, COW/fork, capsule or schema change.

## 5. Complexity and estimate

| Slice | Estimate |
|---|---:|
| derived source baseline/provenance + refusal reuse | 2.5 h |
| staged capture, generation fields, branch-only guard | 2.5 h |
| bounded staging, atomic promotion, pool/generation retirement | 2.5 h |
| controlled stable-aux green/red, real02010 control, negatives/oracles | 4 h |
| focused pre-review/repairs | 1.5 h |
| **total** | **10-13 h across two windows** |

For comparison, A is estimated at 3-5 h including fresh-session proof and
recovery tests, but it does not satisfy the refresh reuse objective by itself.
No performance improvement is claimed by either estimate.

## 6. Decisive future proof, not a current claim

The first future RED is already present in source:

- `retention_edited_branch_is_flagged_descendant_and_capture_refuses`
  ([retention_tests.rs:186](../../../crates/lrs-vm/src/session/retention_tests.rs#L186))
  performs an edited branch capture and requires `SnapshotError::Unsupported`
  because its ledger still describes the original `SourceOpen` while its file
  lines are the admitted edited revision. The existing `capture_edit_baseline`
  compares `vm.files[0].lines` against the original source's
  `line_count`/`translated_lines_sha256`
  ([edit.rs:1735](../../../crates/lrs-vm/src/session/edit.rs#L1735)).
- No staged lineage, derived-source receipt, staged set, promotion or
  generation exists today.

The first future GREEN must show, on a controlled stable-aux article:

1. original P0 capture and publish;
2. early edit admitted from the preamble capture, branch continued through
   page10/page20/page25 and staged at those actual pauses;
3. branch continues, finishes and commits at `H+1`, exact actual-input ordinary
   oracle;
4. promotion of the staged set; old generation/lease/pool refusal;
5. next late edit selects the newly staged near-page checkpoint, not the old
   preamble, and commits at `H+2`, exact actual-input oracle;
6. no extra startup/`\everyjob`/preamble replay inside either branch.

Then repeat on the real 2401.02010 stable-aux fixture, and run the changed-aux,
stale source/head/request/generation, roots/aliases/lookup/absence/import/stat/
read/digest/range/raw-main/second-open and partial-Unknown negatives listed in
`PROOF-PLAN.md`. No timing exit is assumed.

## 7. Remaining unproven questions

1. **Actual end-to-end exactness after promotion.** Source facts support the
   derivation, but only the future green test can prove that a snapshot captured
   before the branch commit, rebound after it, continues to the exact ordinary
   output for the next edit. No fake claim is made now.
2. **Memory-source and chained-promotion scope.** The first slice can safely
   scope promotion to disk main sources and an original parent; memory-source
   refresh and a second promotion from a promoted parent stay on A. If memory is
   included, the owner's latest memory request digest and staged source hash must
   be the proof; there is no disk `SourceOpen` to re-check. A chained promotion
   needs explicit prior-provenance retention.
3. **Aux settling.** Stable aux is a fixture precondition, not a guarantee. A
   changed-aux branch is expected to refuse at the next admission and require a
   fresh pass. Whether a caller wants one or more settling passes is outside
   this contract.
4. **Memory/capture cost.** Snapshot count is bounded, but no byte/RSS bound is
   implied. A future production decision needs separate measurement; none is
   authorized here.
5. **Real02010 overhead.** The real fixture is a correctness control. Its
   capture overhead is not to be optimized or used as a performance exit.

No other model, child, Arena call, review, test, build or implementation is part
of this slice.

## 8. Non-claims and preserved guarantees

This is a **new future contract**, not permission to retain current edited
descendants. Existing `RetainError::EditedDescendant` and all old lineage
exclusions remain unchanged in source. This design does not claim that any old
snapshot becomes valid.

No public API, editor surface, daemon, automatic cadence, parallel typesetting,
COW/fork, new capsule or schema change is proposed. No performance exit, PDF
comparison, memory bound, crash atomicity or race-free guarantee is added. No
Arena reserve was consumed. Corpus 106, accepted 14505 bug / 08149 NO VERDICT /
font-six deferral and schema 33 are unchanged; no corpus, reference or format
work was run.

The disabled ordinary path, original snapshot path, full `Stat`/scalar/read/
digest/range/import/lookup/absence/retarget/raw-main/second-open/alias/runtime/
commit guards and exact pdfTeX-compatible output requirements remain unchanged.
