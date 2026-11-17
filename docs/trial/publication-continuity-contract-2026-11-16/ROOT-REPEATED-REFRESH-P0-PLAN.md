# Repeated refresh P0 — checked witness foundations, activation CLOSED

Root accepted the design direction, not its every sentence. Engine remains reviewed
fc4cfa57/crates34e9563d/823passed0failed66ignored/schema33. Read compact notes,
REPEATED-REFRESH-DESIGN-2026-11-17 full packet and actual current code first.
One isolated feature branch/checkout across future windows. No implementation
GO, merge, positive repeated staging or source-gate waiver in this P0 stage.

## Root corrections / invariant clarifications

The design proof sections staging only10/20/25 omit a necessary checkpoint:
capture the DERIVED PREAMBLE IMMEDIATELY while each early branch is still paused
at its selected preamble, THEN10/20/25 (cap4TOTAL). Without it C1/C2 cannot offer
the asserted next early fallback. Same for third-generation proof; use tiny pages
when sufficient. Do not pretend later captured page10 is a preamble.
A scalar Size result must NOT start binding inode/nlink/mtime merely because the
fullStat identity consumer does. Import identity remainsfullStat. ChangedfullStat
negative means a fullStat event, not any metadata event. Source witnesses do not
reset any inherited budgets/ledger/poison. Late aliases require actualproducer+
onlyone lookup before first stage, not forged events or relookup in later suffix.
No O(1) totalVM/readset/globalmemory claim: only witness representation isconstant;
ledger/resources remain capped cumulative and pools count-bounded percoordinator.
Current SourceOpen path/inode facts vs current raw/line facts must be distinguished,
never copied blindly into a fake original. Live affinity is authority alongside
actualcheckedticket/branchseal; arbitrary caller hash/generation isn't proof.

## Authorized P0 only

1. Add crate-private plain-data fixed-size original-anchor + immediate-parent
   revision witness representation. Original anchor binds actual sole file0
   SourceOpen seq/raw/translated-lines/count/xord and existing path/origin facts.
   Derived current raw comes from admitted revision, immediate parent from the
   selected snapshot revision. No Vec/history/parentArc chain/cumulative digest
   authority/liveowner insideVM. Generation checked, no skipping/overflow.
2. Provide checked reconstruction from actual immutable original/staged snapshot
   bindings and its edit baseline, not a free unchecked public constructor.
   Validate Original generation0 vs staged from/to+admitted/source+anchor shape.
   Carry checked parent witness via admission -> instantiated attempt (or guard
   if simpler) and live pool affinity. Install new pool revision on accepted
   first promotion. Match branch-parent vs pool revision at the existing g0
   staging/promotion seams; fail before mutation/clone where possible.
3. Keep existing literal g0-only begin_staged and snapshot_staged_replacement
   restrictions in force. Do NOT generalize capture_derived_edit_baseline's
   original receipt guard yet or enable second staged capture/promotion. Existing
   g0 checks/values/refusal categories retained; an optional internal parent-aware
   validator can exist only as closed helper, not an activated edited path.
4. Ensure ordinary disabled/untracked attempts have None/no new owner/Arc/hash/
   filesystem walk. Default API/CLI, schema/format/capsule/publicsurface unchanged.
   Preserve all accepted suffix rewrite, strong inheritedLookup admission/commit,
   install_derived_edit_guard MOVE of resource/lookup/scalar/counters/poison, world/
   root/request/head/verifiedreceipt/seal behavior. Do not fix unrelated seams.
5. Meaningful focused tests for witness Original/Derived legal shape, mismatched
   anchor/currentraw/generation/parent/pool, overflow, missingwitness, branch
   isolation and ordinaryNone. Genuine unchanged original->g1 controlled/real
   neighbors and current g1->g2 refusal remain true. No relabeling that refusal
   as a newly passing repeatedrefresh proof. Synthetic malformedwitness tests
   complement actual original/staged reconstruction, not replace it.

Reasonable type/plumbing choices are owner's; if provenance/source-anchor needs
more than this window, preserve untested WIP honestly rather than open the gate.
Aim coherent source/test commit + docs evidence handoff. No support/GO claim.
No pre-review child this foundational partial stage, no othermodel/Arena/children.
No fullsuite/corpus/reference/format/performance campaign. Frozen helper/list/pins
only once after final focused source if safe; never overwrite historical helper.

## Later stages NOT authorized here

P1 samefeature generalizes only checked parent-aware baseline/staged binding/
commitsealed promotion+generation retirement, with decisive2promotions andthird
boundedness control, still inherits allguards. P2 exhaustive affectednegative
matrix/real02010 stableaux proof, actual artifacts/terminal/oracles/marker/head/gen
facts; one coherentDSpre-review, repairs, finalnativegenuine/frozenhelper+list,
rootSolHIGH. No source integration before coherentGO. Changedsemanticaux still
requiresfreshpass/Session, no automaticsettling or reuseddisk adoption.

## Time / storage

Budget100–120min, cap140, absoluteSTOP23:45UTC2026-11-17 earliercapwins, safely
before00:55paidbuffer. Root owns SAME75b3 guard boundmanagerc5ec verifiednext
2026-11-18T00:55 before paidlaunch. No providerbypass/fallback/polls.
Roottwenty-first cleanupNOWRITERS1257171608B/566inactivecompilerfiles/303executable+
formatpinsunchanged, free4799385600B21:20UTC. Firsttaskbuild>=4GiBPLUSrealistic
peak/artifacts; later>=3GiBPLUSallowance, actualbeforeEACHbuild/run/evidencephase.
HardSTOPBEFORE1.5GiB, no floorreinterpretation/childcleanup. UnsafeSTOPhandoffWIP.
Solecanonical /var/tmp/hyperref-canonical-role-2026-11-15/target serial
CARGO_INCREMENTAL0/-j1/TMPDIRvar/tmp, no competingwriter/duplicatetarget.
PreserveALLsource/history/proofs/helpers/formats/oldruns, no formatrebuild.
Ownfeaturebranch origin/local-origin pushes only; no roottrial/main/PR/history
rewrite/managerPLAN/rootplan edits. Separate source and docs commits, exactheads/
source-tail/testsactuallyexecuted/list and commands/manifests fresharchive evidence.
