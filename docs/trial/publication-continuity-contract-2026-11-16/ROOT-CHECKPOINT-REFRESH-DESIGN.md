# Design slice: fresh useful checkpoints after an early edit

Root verified the real02010 measurement:625checks/0failures, medians independently
recomputed, packet42/external491 entries hash-valid, protectedsourceexact18e.
Research corrected0d51201e merged7cb0501a. Accepted executable796/0/66/schema33.
An early prose edit keeps semanticaux stable but invalidates every later raw
prefix in the original pool. A subsequent late edit therefore continues from
the preamble. This is the next material bottleneck; micro-optimizing admission
is deferred. No code or new architecture is approved by this design brief.

## Decision required

Specify the smallest SAFE useful refresh mechanism, with source-backed owner,
provenance, lifecycle and publication contract. Challenge a fresh-clean-run-only
wrapper: it is safe building blocks, but could pay almost a full compile after
every early edit and duplicate work the edited continuation already performs.
Compare at least these alternatives without implementing or timing them:

A. Explicit caller refresh via fresh Session/new original run/new pool from
actual current source/filesystem. Clean pass vs directly start capture run:
which is actually required? Can the capture run itself publish the current
result exactly without an extra preceding clean compile? Do not assume aux
stability/settling, same-Session stickyworld reseed, or staleowner retirement.

B. Capture staged replacement checkpoints WHILE the admitted edited branch
already continues through page boundaries, then make them usable only after
that branch's successful verified current-head commit. This would require a
NEW scoped generation/promotion contract, not flipping EditedDescendant to
Original or dropping retention affinity. Evaluate whether exact actual source
receipts/readsets/runtime late resources/owned-output generations can be bound
without inventing semantic observations or rescanning disk and adopting it.
If safe, this can avoid an otherwise duplicate full pass. If not, identify the
exact failing seam, owner and proof needed. A third alternative is allowed if
source evidence shows it is simpler/better; no speculative universal system.

Existing read-only selection/admission/runtimeguard/commit semantics, exact
pdfTeX-compatible outputs and ordinary disabled path must retain their guarantees.
An edited VM contains history from its parent plus new execution: explicitly
separate immutable parent observations, derived main unread-suffix identity,
actual newly observed resources, and current physical world. New main source
baseline is not equivalent to a SourceOpen that never happened; define the
provenance proof if a logical derived-main receipt is proposed. Unchanged-prefix
admission proof may be usable but cannot waive raw wholefile utility refusals,
secondmain opens, aliases, lookupabsence/retarget or mtime/fullStat/read checks.
Current edit::derive rewrites FileData unread lines/sourceoverlay but installs
an EditGuard with original source baseline; capture_edit_baseline/SourceOpen,
ContinuitySnapshot.verify_source_request, and late-resource ledger ownership
need actual source audit. Source clues are hypotheses, not findings yet.

## Required deliverable

Docs-only CONTRACT, SOURCE-MAP and PROOF-PLAN with exact current files/fields/
functions versus proposed changes, selected recommendation, rejected options,
risks, staged implementation estimate and settling criteria. No code/test/
build/campaign/model/Arena/child/review/PR or manager/root-plan edits.

Explain: sameSession/publication owner versus newSession; request/head/source
revision and generation identity; original vs edited vs staged/promoted lineage;
source/cursor/pendingtoken/provenance; retained snapshots and active leases;
what clears/invalidate old pools; semanticaux changes/freshpass; exact end-to-end
result; publication failure/Unknown/discard/cancel/stale request/head; no owner
reseed/arbitrarydisk adoption/cross-job overwrite/stale background publication.
Countcap applies to live and staged checkpoints HOW? Do not smuggle an unbounded
second pool or claim Arc leases imply a globalbytebound. Capture/generation
failure must leave current accepted pool usable, with no partially promoted set.
No auto trigger/cadence/daemon/UI/paralleltypesetting/COW/fork/publicAPI.

First decisive future proof: real stableaux controlled earlyedit -> finish and
commit -> next lateedit selects a newly valid near-page checkpoint -> exact
per-pass actual-input ordinary oracles, same production directory/no resets,
immutable old captures, stale-old-lease refusal, head/request/generation facts.
Then real02010 control, changedaux invalidation/freshpass, source/rawutility/
read/digest/range/fullStat/import/lookup/aliases/roots/currentworld/tickets/partial
negatives mapped to affected tests. Minimum actual RED at present source must
be specified (no build now), not relabeling existing positive as newfeature.
Prove no extra preamble/start/everyjob replay within a branch; newcleanrun replay
is normal and should not be falsely forbidden. No performance exit assumed.

This design should settle whether branch-derived promotion is tractable enough
for one coherent source feature, or a fresh-run refresh is the right initial
milestone. Do not mechanically pick the easier wrapper without evaluating the
extra-work cost; do not force branchpromotion if soundness is unclear. If a
crucial invariant needs an execution experiment, propose ONE bounded settling
probe and stop instead of calling it proven. Arena reserves remain for root
when strategic uncertainty actually warrants them; no other modelcalls here.

Budget60–90min/cap120, absoluteSTOP18:45UTC2026-11-17; docs/source reading ONLY,
NO BUILDS/tests/timings/cleanup. Paidguard same75b3 verifiedbeforelaunch; root
owns cancellation/scheduling. Actualfree~3.78GiB, preserve all oldproofs/helpers/
formats/history. The last task missed its explicit4GiBfirstbuild floor; no task
may reinterpret a floor. Any future firstbuild needs statedfloor or root resolves
BEFOREbuild; hardSTOPBEFORE1.5GiB. Canonicalserial buildpolicy unchanged.
Commit/push only own isolated docs branch, sourceprotectedtailEMPTY, compact
selfexcludingmanifest verified from fresharchive, no manager/PLAN files.
