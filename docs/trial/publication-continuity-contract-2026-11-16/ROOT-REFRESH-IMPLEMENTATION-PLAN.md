# Root implementation plan: staged checkpoint refresh

Design32bfb2fa source-audited and docs merged3396142e; archive4/4 verified.
Root read REPORT/CONTRACT/SOURCE-MAP/PROOF-PLAN plus current snapshot(), derive,
validate_readset/build_readset, Guard late resources and Host ledger producers,
CommittedAttempt/commit. Alternative B is the next bounded implementation
DIRECTION, not source GO. Accepted18e/796/0/66/schema33 remains unchanged.
No Arena session is needed for this tractable ownership problem yet.

## Root corrections take precedence over design prose

1. Successful commit must provide an OPAQUE branch-bound promotion seal, tied
   to owner/key/session/branch token/request/source/pre-head/post-head. A bare
   CommittedAttempt.continuity_head=H+1 is NOT proof that THIS staged branch
   committed: two independently instantiated same-request branches can share
   H/E/source. Promotion must reject the other's commit result. Keep this
   process-local beside VM state, mint only at actual verified commit success;
   never from caller-supplied head, formatted receipt text or test marker.
2. Failure must preserve the caller's old pool. Proposed promote(self,
   pool:SnapshotRetention)->Result loses pool on Err; use &mut active pool and
   swap ONLY after complete validation/build, or return BOTH oldpool and staged
   set on error. Consumption may drop staging, but old accepted pool cannot
   disappear on an ordinary validation failure. If commit already succeeded,
   failed promotion leaves post-commit H+1 unchanged, not pre-commit H.
3. Full admission algorithms/checks remain authoritative; adding explicit source
   provenance/closure validation at capture/admission is a real new check, not
   a claim every function is byte-unchanged. validate_readset currently skips
   file0 SourceOpen; originals remain immutable ledger receipts. Derived baseline
   must have a typed verifiable link to original open+admitted derivation and
   current branch line bank/prefix. No fake SourceOpen, mainpath exemption,
   restat/disk-adoption fallback or blindly overwriting raw identities.
4. Audit actual late-resource LOOKUP/Read/MetaProbe production and guard-only
   state at staged capture. Future build_readset copies ledger only; prove all
   semantic dependencies used to construct staged VM survive into admission
   and every new commit (including inherited guard-only observations). Original
   poison, overflow, unread late resource, late scalar+fullStat/provenance and
   event-time output generation checks are never dropped by installing a new
   guard. Record exact source seams and focused closure tests.
5. At most ONE active staged set per coordinator if claiming activeC+stagedC
   count bound. Enforce begin/drop/failure/retry ownership or explicitly weaken
   to per-set bounds; do not allow arbitrary begin_staged calls and claim2C
   session memory. Caller-held Arc leases still exclude globalbyte/RSSbound.
6. Ordinary disabled snapshots/attempts must not acquire a new Arc/generation
   coordinator allocation/walk/hash. Owner generation is opt-in; compare live
   owner explicitly, do not confuse immutable SessionIdentity pointer with
   changing generation. Old direct snapshot/admission/lease paths must refuse
   stale generation as well as old-pool selection. Overflow checked before
   mutation, no wrapped generations/ids/epochs.
7. First source slice is DISK main and original-parent generation0→1 only.
   Existing EditedDescendant ordinary retention stays refused; a separate
   staged/promoted origin remains distinct, no relabel Original. Chained
   promotion/memory remain explicit unsupported, future design not forever
   architectural promise. Newlateedit may use promoted snapshot normally; it
   simply cannot stage a further generation yet. No hidden fresh clean pass.
8. Oracle must include the edited source as it exists at that pass's ACTUAL
   pre-attempt state, not pre-edit original bytes. Compare independent ordinary
   in-memory outputs then real committed bytes. No production reset/mtime repair,
   no inference from matching label/page numbers. Capture after old prefix
   edit + nextlateedit uses actual cursor/line bank and pendingtoken proof.

## P0 now: fail-closed ownership/provenance foundation

Continue SAME design feature branch/checkout, merge forward root plan if needed
preserving ancestry; no new worktree. Substantial implementation slice2–3h,
cap3.5h, STOP21:00UTC2026-11-17 (earliercapapplies). Do not redo accepted core.

Implement explicit derived-source provenance/baseline validation internals and
refusal reuse; edited branch token + successful commit seal ownership; opt-in
checked generation stamp/check plumbing and bounded staging owner if needed.
Add focused real negative and ordinary/default controls. Preserve the original
physical SourceOpen ledger unmodified; derived data is clearly not physical.

All public(crate) staged selection/promotion activation remains CLOSED with a
typed NotReady/Unsupported until complete source/epoch/head/world/guard closure/
seal/generation/cap checks and end-to-end proofs land. No positive-only new API.
P0 can exercise pure internals or staged capture facts, but cannot install a
selectable promoted pool, advance live generation or permit durable publication
through a partial promotion mechanism. Ordinary commit remains as accepted.
No need to force all planned fields into this stage; preserve coherent tested
source WIP and report exactly which later guards remain. Do not weaken existing
capture or validator to get a positive test. No full suite before coherent
feature/pre-review; no interim support/GO/merge/source gate waived.

Required P0 units/control focus: original/derived source provenance and parent
association, actual raw/translatedline/prefix/cursor agreement, changed source/
mainutility/secondopen/alias refusal, wrong branch commit-seal association,
failed/partial commit cannot mint usable seal, stale generation/request/head,
checked overflow, no new ordinary owner/allocation; existing snapshot/retention/
continuity/FieldSensitive affected tests. Full ordinary/genuine controls only as
needed to verify touched paths; no blanket campaign. Pin one actual helper/list
if meaningful; never overwrite old frozen helpers/formats.

## Later same feature, not in P0

P1: staged capture full observation closure, bounded set, checked generation,
seal-bound transactional promotion and oldpool/lease/id retirement; all guards
before activation. Controlled earlyedit→branchpagecaptures→verifiedcommit→
promote→nextlateedit exact, no duplicateproductioncleanrun. Real02010 control,
changedaux/freshSession, all staged lifecycle/poison/partial/source/root/lookup/
metadata/rawutility/read/import/epoch/head/alias negatives. Only then independent
coherent DS pre-review, owner repairs, final native genuine helper and SolHIGH.
10–13h design estimate is not permission to omit guard or claim finished early.
At00:55 paid cancellation boundary preserve coherent WIP; resume same feature
04window appropriately bounded or10fullwindow. Root owns stage continuation.

## Storage / guard

Root eighteenth compiler-only cleanup after NO cargo/rustc/writabletargetFDs:
1027925124B/491files,155 executable/formatpins unchanged;
/var/tmp/latex-rs-cache-maintenance-2026-11-17-eighteenth.json.
Free4791984128B(~4.46GiB), above taskfirstbuild4GiB. No proof/source/helper/
format deletion; canonical target untouched by cleanup. Actualfree+realisticpeak
before EACHbuild/run/evidence stage. TaskFIRSTbuild>=4GiB, later>=3GiB PLUS
peak/artifactallowance, STOPBEFORE1.5GiB. If unsafe STOP/handoff root; never
reinterpret floor or improvise childcleanup. Canonicaltarget ONLY serial
CARGO_INCREMENTAL0/-j1/TMPDIRvar/tmp. No duplicate target/parallel writers.

PaidDS guard SAME75b3enabled/boundc5/next2026-11-18T00:55 updated+verified BEFORE
launch. Root controls cancellations. No children/models/Arena/reviews/PR/main/
trial/sibling pushes/manager-or-plan edits. Own feature source+docs commits
separate, exact remoteSHAs/cleantail/source attribution/rawtestlogs. No public
API/editor/speed/COW/fork/capsule/schema/corpus/format campaign. TwoArena
strategic reserves root-owned, notroutine. Corpus106+accepted14505/08149+font6
unchanged. END after coherent stage handoff, not automatic nextstage work.
