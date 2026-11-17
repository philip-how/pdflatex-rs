# Inherited late-lookup repair — final recheck pending

This packet supersedes the held candidatefdfc0610/docs332b66e8 for final review.
The prior822/0/66 suite and135manifest remain valid historical evidence, NOT a GO.
Held finalSol report is copied verbatim in HELD-REVIEW.md: one material F1,
inherited exact entry/symlink validation lost when replacing the old edit guard.
Originalreview60passing tests/45freshproofchecks/30bytecomparisons do not erase F1.

New sourcefc4cfa5730a540d51a5e044aef74f7b57255d323,
crates34e9563d1e1cfae064061d9ffe2638d34ce18989, SAME isolated feature branch,
no roottrialsource merge/GO. Only3files+236/-1 sinceheldsource, mostly a new
end-to-end regression. Rootread FULL heldreport and reproduced the complete
promotion scenario, not just the difference between two isolated validators.

## Repair

build_readset copies actual inherited late lookup obligations from the captured
guard as well as the cumulative ledger. validate_readset replays those through
the SAME validate_late_lookup entry/symlink/target/origin/absence checks before
admission, with inherited count/requestbyte bounds. Generic baseline Lookup
semantics remain unchanged; no unrelated scalar/lookup tightening.

Derived guard installation MOVES prior late resources/lookups/scalar receipts,
resource-hash/requestbyte counters and poison into the new guard. No stronger
check or budget is reset. New main identity/admitted bytes/readset/current-world
remain from the fresh admission. Ordinary/test fresh guard installation stays
unchanged. This preserves the old exact lookup contract at both admission and
commit, rather than merely retaining facts with weaker replay semantics.

No fake SourceOpen, owner reseed, disk adoption, guard waiver, memory/chained
refresh or public API. Existing generation/seal/source/root/runtime/receipt
checks and disabled ordinary path retain their scope. No performance claim.

## Actual RED to GREEN

New refresh_promoted_late_lookup_keeps_external_alias_provenance executes a
real stable-aux4page originalpool/P0; earlybranch uses actual lookup+read
producers for an external validTFM alias BEFORE staging page2, commits and
promotes. That resource is not looked up again in the next unread suffix.
It changes ONLY alias text from an absolute target to ../a.tfm, keeping canonical
file, bytes, dev/inode/nlink unchanged. File is outside document/output roots.

Held engine plus new regression fails at admission (RED0pass/1fail,528filtered):
the changed alias was incorrectly selected. Stable legal neighbor ran first.
REDhelper and exact test-only patch retained; original held finalhelper untouched.
Initial build used an incorrect resolver method name; compile diagnostic is
preserved and was corrected before the RED execution.

Repaired focused27/0/0,502filtered passes. Before-admission change now gives
exact LateLookupIdentityChanged via full admission. After-admission change gives
actual CommitError::EditEpochChanged with that category before durable effects;
head2/generation1 and production inventory remain unchanged. Stablealias publishes
byte-exact ordinary clean oracle with full durable output union. The test asserts
exactly one alias Lookup (none in nextsuffix) and preservation of inherited
resource count/hash budget after instantiation.

The original controlled27page/real02010 early-refresh-late proofs still pass
all45independent artifact/publication/terminal/inode/cursor checks. New alias
facts/rawcases are separate, with stable plus both refusal stages. No production
reset/delete/mtime repair/hiddenfreshcompile; old snapshots/helpers preserved.

## Verification and scope

Revised full native result and final helper/source pins are recorded alongside
this report after completion. A NEW focused Sol HIGH recheck must clear F1 and
affected semantic/budget/provenance neighbors before root considers source GO.
No extra broad campaign or stale held-helper success is substituted.

Disk original-parent g0→g1 stagedrefresh only; no memory/chaining/cadence/daemon/
COW/fork/publiceditor/API/racefree/crashatomic/auth claim. Corpus106+accepted
14505bug/08149NOVERDICT/font-six deferral/schema33 unchanged. Roottrial remains
accepted18e/796 until final GO/merge. All held reports/source/history/proofs and
formats preserved. Canonicaltarget serial CARGO_INCREMENTAL0/-j1/TMPDIRvar/tmp,
normalstack/genuineformats, hard1.5GiB floor respected; no cleanup for thisrepair.

## Actual revised final execution

COMMITTED sourcefc4cfa57: **823passed/0failed/66ignored/25sections**, exit0,
normalstack/genuineformats/LRS_SNAPSHOT_PROOF1/LRS_REQUIRE_REAL_ARTICLE1.
trace_logs+format_reload_equivalence passed. Accepted796+27refresh tests; prior
held822 suite is historical, not this result. Focused27/0/0 and full-run
originalsix-pass proofchecker45/0 plus newlookuprepairchecker8/0 pass.

Final helper /var/tmp/lrs-refresh-inherited-lookup-repair-2026-11-17/helpers/lrs_vm-refresh-repaired-fc4cfa57,
108300376B SHAd05407f2a903cb897e0e1e9f8b637802268bd4ae7ff3bce046aff2a10e68270e,
529actualtestnames/27refresh. Exactpins/list retained. No oldhelper/format
overwrite. SourcecommittedBEFOREthisbroadsuite; no sourcechangesafterexecution.

New proof bytes/facts under proofs,8checks standalone. Newfull-runcontrolled/
real45check evidence remains /var/tmp/lrs-refresh-inherited-lookup-repair-2026-11-17/full-evidence,
and oldfdf selfcontainedpacket remains separate135manifest archive.
New aliases are actualexternal lookup/read producers beforestaging, not forged
lookup records; no repeatedlookup afterpromotion. Immediatebefore/afteradmission
refusals preserve outputs/head/generation, unchangedalias ordinaryoracle exact.

Root expects only a focusedHIGH F1andaffected-obligation recheck next, not a
redundant broad campaign. No sourceGO/merge before scopedGO. Fullrawhistory
including failedRED/compilelog and all oldreports is preserved.
