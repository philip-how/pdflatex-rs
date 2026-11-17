# FINALHIGH review: complete private repeated refresh P0+P1+P2

Review started 2026-11-17 23:42:46 UTC. First actions were actual UTC and the compact manager notes. Candidate was read through explicit owner paths and pinned git objects, not the prepared checkout's HEAD. No children, compilation, source/test/docs edits, commits, pushes, cleanup or integration.

## Verdict

**GO** for the exact candidate identified below, scoped to private bounded repeated DISK-main, one-job, serial-Session staged refresh. No blocking production/test or final-packet finding. No source repair requested. This is the one coherent final review; root owns integration and any follow-up.

## Candidate and scope

- Read-only owner: `/home/philip/.t3/worktrees/latex-rs/t3-88632aea-d4049e290b24aeda`, branch `t3/bounded-g0-refresh-witness`.
- HEAD/docs `198903dc41f733e15f811786991086a1d030b849`; source/tests `41cc4554d22dbd793dc1fecab4f939ceb37da9df`; crates `475c6a7c95fa465717e14f961f71ddf933defe3e`.
- Accepted base `fc4cfa5730a540d51a5e044aef74f7b57255d323`, crates `34e9563d1e1cfae064061d9ffe2638d34ce18989`. Full crates delta is five files +2706/-126. P2 changes only refresh_tests.rs; production is P0/P1. No crates/Cargo.toml/Cargo.lock tail from source commit to final HEAD.
- Both actual remote refs (`origin`, `local-origin`) equal final HEAD; working tree clean.
- Read all three authoritative root plans, design contract and seams, full independent pre-review report, complete four-file production delta and key new tests plus accepted controls. Coverage is a full production review, not a claim to line-review every changed test line.

## Production assessment

No material correctness, false-refusal or ordinary-path regression found.

1. `edit.rs:201-516`: witness data are fixed-size, crate-private, and contain only original anchor, immediate-parent generation/current raw, admitted raw/full translated-line facts and epoch. Shape validation uses checked generation arithmetic. Snapshot reconstruction checks actual immutable baseline/staged bindings; it does not accept disk hashes as parent authority. There is no history vector, parent Arc chain, synthetic receipt, or Original relabel. The staged binding retains one plain parent witness, not another staged binding.
2. `edit.rs:2885`, `snapshot.rs:780`, `mod.rs:803`: continuity-only admission carries the reconstructed parent to the attempt. Ordinary admission/attempt paths carry None; reconstruction is inside the Some(continuity) branch, so the ordinary disabled path adds no owner, Arc, hash or tree walk.
3. `retention.rs:430-533`: positive live affinity, branch parent, source, owner/pool/ticket generation, run/session/key/head/epoch checks replace zero-only restrictions. `source_matches_affinity` binds paths/origin/open seq/current raw/full line bank/xord alongside exact revision equality. Same-run identity and immutable session/run construction prevent a legal foreign-session branch from satisfying this edge.
4. `edit.rs:2046-2332`: g0 retains the accepted receipt comparison. At g>=1 the immutable anchor is compared to the original physical receipt, and selected current parent raw/line facts to the checked witness. Actual admitted bytes, full line bank, cursor/prefix, request, identity xord, disk-only origin, single file-0 receipt, second-main/raw utilities/aliases/hardlinks and late ledger closure remain required. The derived source copies original path/open facts and replaces only current raw/line facts.
5. `retention.rs:537-653`: capture checks child/parent agreement, generation/head/epoch/branch/run/source/main/revision consistency, prefix, capacity and duplicate before publishing any cached source/main/revision or entry. Refusals cannot leave partially initialized metadata. Capturing may perform a transient VM clone; that is outside the pool count bound.
6. `retention.rs:662-821`: promotion rechecks live parent, exact g+1, current owner, opaque branch/owner/key seal, H->H+1, request, source/main and current world/root. It builds replacement entries and affinity offside; the existing checked `advance_generation` is called once, then only infallible field moves occur. There is no publication I/O or head rollback in promotion. A failed promotion retains the legitimate post-commit head/world and old pool/staged set.
7. Inherited strong late Lookup validation remains on BOTH admissions (`build_readset` copies all late lookups; `validate_readset` runs the stronger validator) and the NEW runtime/commit guard. `validate_late_lookup` checks entry spelling, symlink text, canonical identity and external inode/nlink after fresh resolver validation. Canonical ledger replay alone is not substituted.
8. `inherit_late_obligations` and `install_derived_edit_guard` remain unchanged and MOVE resources, hashed bytes, lookups, lookup bytes, scalar probes and poison. Guard revalidation checks inherited lookups/resources/scalars and cumulative readset. Scalar selected-field/value/phase semantics are unchanged; no new inode/nlink rule is applied to Size. Original readset, resolver/env/clock/TCX/fullStat/read/range/digest, world/root/request/head, verified receipt and commit paths are preserved.
9. Direct snapshot instantiation checks retired ticket generation before VM cloning (`snapshot.rs:773`); selection checks live owner generation before candidate admission. Ordinary `retain` cannot refill a promoted pool with an original snapshot. Cancellation only drops staged state. Capacity, duplicates and coordinator losers are controlled by shared existing paths rather than special g0 behavior.

## Test/proof design assessment

The controlled 27-page and real 02010 repeated controls actually stage the derived preamble immediately while paused, then actual 10/20/25 within total cap4. Early2 is admitted from the promoted C1 preamble; late2 selects the new C2 page25. Tiny third-generation control stages preamble/page1 within cap2, proves unchanged original anchor and immediate parent g-1, then selects g3 page1 for late3. These are real ordinary PREPASS oracles, created before candidate publication in independent copied directories. Production directories are not reset, deleted, mtime-repaired or given an extra clean pass.

The test assertions cover full named published union and bytes, artifacts, terminal/status/pages, marker once, output inodes, source selection/cursor/prefix, head/request/generation, parentage and commit seals. Exact-source receipt count is checked in controlled repeated execution. Fingerprints are diagnostic only.

The transitive alias test obtains/reads a real external TFM only in early1 before staging. Its symlink changes absolute->relative while canonical target bytes/dev/inode/nlink stay fixed. It tests four mutation edges around early2/late2 admission and commit, plus inherited resource changes before/after late2 admission. Stable neighbors publish exact ordinary outputs. Refusals assert categories, durable file equality and head/generation preservation. This is substantive inherited-guard proof, not a new relookup that masks loss of provenance.

## Pre-review objections and residual gaps

- E1 packaging HOLD is closed: fresh `git archive 198903dc` bytes independently validate P2 21/21 and final packet 10/10. The final P2 archive includes BOTH tracked verify-p2.log and POST-PUSH.txt. Historical external pre-addendum archive was not relabeled or changed.
- E2 status/aux checker repairs are present: exact status-pair equality and valid 32-byte before/after aux digest equality. Negative verifier category/head/generation/pass-count checks still are not independent before/after filesystem inventories. No-effect evidence comes from actual test assertions; do not inflate the checker count into an independent no-effect proof.
- E3 remains a nonblocking coverage limitation: no dedicated g>=1 scalar changed/same-result pair, inherited poison/budget overflow, cap/duplicate/cancel-retry/two-coordinator/double-promotion matrix, or separate ancestor/leaf alias variant. Existing tests/code cover the shared mechanisms; controlled repeated tests additionally exercise g1 cancellation and wrong-branch-seal refusal, and retired g1 admission after g2. These are not claimed to close every missing case. Inspection found no generation-conditioned reset/skip in inheritance, no conditional capacity bypass, and no weaker shared coordinator generation guard. The gaps do not establish a concrete material defect under legal use.
- Begin performs fewer checks than actual capture. Poison/one-receipt/full source closure can refuse after capture's single deep clone; no staged metadata, owner mutation or durable effect has occurred. This remains an early-refusal ordering limitation, not a correctness blocker or a claim that every refusal occurs before cloning.
- Witness fields and owner counters are plain crate-private data in a trusted, nonhostile context, not an authentication boundary against malicious crate code.

## Native and provenance evidence

Independently checked helper size 108792672 and SHA256 `986bb74c542e379df6d2b7c5cb7cb796c330df13567deffab2fa38ef7e5794c9`; genuine format size 11326570 and SHA256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`. Fresh helper list has 540 tests /35 refresh and exactly equals final packet list. Source archive's 16 session source blobs exactly equal pinned 41cc4554 git blobs.

Root full-suite stdout independently parses to 25 result sections, 834 passed, 0 failed, 66 ignored; trace_logs and format_reload_equivalence pass. Its 1190-entry native evidence manifest matches actual files. This is root's actual native execution using validated canonical artifacts, not my independent clean-room build. The frozen helper is byte-identical to the reviewed owner P2 helper. My independent execution proves that pinned binary; source provenance and root native execution supply the source linkage.


## Independent final execution and checks

The command in COMMANDS.txt completed with exit 0: **68 passed / 0 failed / 0 ignored**, 472 filtered, 170.50 seconds: 35 refresh, 20 retention, 13 preservation tests. RUST_MIN_STACK was unset; genuine LRS_SESSION_FORMAT, LRS_SNAPSHOT_PROOF=1 and LRS_REQUIRE_REAL_ARTICLE=1 were set. Evidence was written only to the new review root. Real 02010 one- and two-promotion tests both executed; required real-control artifacts and selection facts exist, not a skip.

- Fresh repaired verifier: **PASS 967 actual evidence checks /48 pass sets** (verify-evidence.txt).
- Independent direct comparisons: 144 candidate/oracle artifact pairs, 48 terminal pairs and 48 complete status pairs exactly equal. All 432 pass-byte files exactly equal the owner P2, root native and independent pre-review evidence. 85 published artifact sets have exactly the matching artifact names and bytes (excluding explicit commit/inode metadata). See independent-comparison.txt and compare.py.
- My first published-set comparison used generic labels for the historical one-promotion real test and therefore compared it to controlled P0/early/late. That diagnostic failed; inspecting the test showed its oracle labels are 02010-P0/early/late. The retained comparison script explicitly maps those labels and passes. There was no candidate artifact mismatch.
- Separate copied evidence probes with a corrupted status pair and corrupted aux-after record both make the repaired verifier exit nonzero for the expected reason. These are checker probes, not extra VM tests; originals were preserved (negative-verifier-status.txt, negative-verifier-aux.txt).
- Fresh committed archive validation: P2 21/21, final packet 10/10, including POST-PUSH and verifier log. Archive validation was performed from in-memory git archive members, so no owner files or external historical archives were rewritten.

## Findings, reproduction and limits

**No blocking findings; no required repair or reproduction of a production failure.** The residual coverage and ordering observations above are informational/nonblocking, with exact code mechanisms and limits stated. They are not claimed as newly executed g>=1 negatives.

Reproduce the independent run with COMMANDS.txt and the pinned helper/format in helper-pin.json, choosing a new evidence root because tests refuse overwrite. Run the candidate packet's verify_p2_evidence.py on that root; run compare.py here for the retained independent comparisons. focused.log contains all actual test names and results. archive-check.txt records committed manifest verification.

No independent compilation, broad suite, performance/timing campaign, corpus/reference/format build, new schema, public API/editor/cadence/daemon/COW/fork/capsule, authentication, race-free or crash-atomic claim. No global memory/RSS or total-VM O(1) claim: only witness shape is fixed-size, inherited readsets/resources are cumulative capped, active+staged snapshot counts are per coordinator and exclude caller leases, extra coordinators and transient clones. Memory main remains unsupported. Changed semantic auxiliary input requires a fresh pass/new Session; no settling promise.

Root's final native totals are checked supplied execution, not my rerun of the full suite. The independent focused helper run is not a fresh source build. Negative no-effect inventories are test assertions, not independently retained before/after inventories. The source review covers all production changes and key new tests, not every changed test line.

Final identity recheck at 2026-11-17 23:48:14 UTC: owner clean, exact HEAD198903dc/crates475c6a7c unchanged. Free storage 4,037,636,096 bytes (start 4,215,062,528); stayed well above 1.5GiB stop. No cleanup. All source/history/proofs/helpers/formats/older runs preserved. Review is complete before the absolute stop. Root trial integration remains root-owned; this review performed none.
