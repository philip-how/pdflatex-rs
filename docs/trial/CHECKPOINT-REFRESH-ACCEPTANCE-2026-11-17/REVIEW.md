# Independent focused HIGH recheck: scoped GO

Actual UTC start **2026-11-17 19:46:29**; completion **2026-11-17 19:49:45**. One new read-only recheck of F1 from the full held report, plus the repair's affected invariants. **F1 is closed on source fc4cfa57. No new material finding in this focused scope. Root owns integration and any further repairs.** This is not a new whole-feature review or an expanded product claim.

First actions were actual UTC, compact root docs/trial/MANAGER-NOTES.md, and the full held /var/tmp/review-refresh-final-332b66e8/REVIEW.md. The SAME pricing task 75b3d8e5-e3ff-45ee-bf56-ee5278c612be was updated before helper launches; its returned state and subsequent list independently verified enabled=true, boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47, nextRunAt=2026-11-18T00:55:00.000Z. No paid DS or other delegate was launched.

## Exact candidate and evidence

Candidate is `/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8`, branch `t3/checkpoint-refresh-design`; the prepared review checkout was not treated as the candidate. Direct existing candidate reads and git -C were used.

- Docs HEAD: **149f07567bceac00f5c29d5f4a6c93aeb64912e9**.
- Production source: **fc4cfa5730a540d51a5e044aef74f7b57255d323**.
- Crates tree: **34e9563d1e1cfae064061d9ffe2638d34ce18989**.
- Held source: fdfc0610bbddaa858aa062fa01e8e5e04f36d930; held docs332b66e8.
- Clean working tree before and after; both locally recorded remote feature refs equal docs HEAD. No fetch or remote write. Protected crates/Cargo/config tail fc4..HEAD empty.
- Actual held-to-repaired source delta: **3 files, +236/-1**, including the new E2E regression. Packet repair.patch was verified byte-identical to the actual git crates diff.

Read the new REPORT, HELD-REVIEW, complete production/test diff and repair.patch, RED/GREEN logs, red-test-only.patch, both helper pins and verify_lookup_repair.py. HELD-REVIEW is byte-identical to the full original held report. Independently verified **36/36 manifest entries each** in the candidate packet and supplied fresh committed archive `/var/tmp/lrs-refresh-lookup-repair-archive-h40ky90u`. The RED patch changes only refresh_tests.rs; GREEN adds stronger metadata/proof assertions, so the RED and GREEN tests are not claimed text-identical.

## F1 closure and affected-invariant audit

The original failure was a loss of validation semantics: an exact late lookup survived as a cumulative ledger Lookup, but generic ledger replay compared only canonical target/origin and derivation discarded the original late vector. An external same-canonical alias spelling/link-text change could therefore pass without another lookup.

The repair addresses both admission and runtime publication:

1. [build_readset](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:2658) copies the actual captured guard's late lookup vector into EditReadset. Original captures without a guard retain an empty vector. Promoted capture still requires the real derived guard and exact ledger closure; no reconstructed/fake lookup or source receipt is substituted.
2. [validate_readset](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:925) uses a fresh resolver view, checks inherited count and saturating request-byte totals, and calls the SAME [validate_late_lookup](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:1389) before ledger replay. This restores exact selected entry, link text, canonical target, origin, absence and physical identity obligations. Runtime capacity 4096 and 1MiB bounds align with admission: exactly-at-capacity is valid, another receipt poisons; saturation cannot wrap into acceptance.
3. [derive](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:2708) installs the newly constructed guard through [install_derived_edit_guard](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/io.rs:639). It takes the guard from the cloned FileLayer and [moves all six late-state fields](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:335): resources, hashed bytes, lookups, scalar probes, request bytes, poison. A field-by-field audit of EditGuard found no late-state omission. The only production caller supplies EditGuard::new, so overwriting initially empty late fields loses no fresh observations. Source snapshots retain their own cloned state.
4. Fresh admission's readset, main baseline, admitted hash and length remain fresh. Expected current-world state is not replaced by the old readset. The ledger stays cumulative. New observations append under inherited budgets; no resource/request/scalar allowance is reset and first poison remains sticky. Actual runtime resource count/hash-budget equality across instantiate is asserted by the regression; remaining transfer/budget/poison conclusions are source audit, not a claim of separate executable boundary tests.
5. [EditGuard::revalidate](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:699) checks poison, admitted main bytes, exact late lookups, resource hashes, scalar probes and full readset. [FileLayer::commit](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/io.rs:2429) executes this before durable writes. A mutation after admission is therefore caught even without a suffix lookup.

Affected neighbors remain consistent. Generic baseline Lookup semantics are unchanged; scalar replay still compares selected value/phase/path/link provenance without new inode/nlink binding. Actual reads/import/full Stat retain stronger checks. Preserved late resources do not double-charge known readset reads; inherited hash/count state remains conservative. Ordinary fresh install_edit_guard is unchanged. New no-guard derivations keep the original empty initialization. No promotion, generation, lineage, seal, owner, source-open or coordinator code changed. No legal false-refusal was identified within these existing obligations; stable alias publication, date fallback and size-only inode/mtime legal neighbors passed.

## Independent executed RED and GREEN

[Independent RED log](/var/tmp/review-refresh-lookup-recheck-149f0756/red.log): the hash-verified held engine plus its test-only regression exits101, **0 passed / 1 expected failure / 528 filtered** at `inherited alias change must refuse admission`. Its stable legal neighbor executes first. This reproduces actual early branch commit, promotion and next-edit false admission, beyond the prior isolated GDB probe. It is counted separately from repaired passing tests.

[Independent refresh log](/var/tmp/review-refresh-lookup-recheck-149f0756/refresh.log): **27 passed / 0 failed / 0 ignored**, 502 filtered, 58.01s. The new full E2E test passed all three cases. A real valid external TFM is looked up and read through actual FileLayer producers before staging page2; the resource is not looked up again in the later suffix (exactly one alias ledger Lookup). Only alias text changes absolute→../a.tfm; canonical file, bytes, dev/inode/nlink are asserted unchanged outside captured roots.

- Stable alias commits head2→3 at generation1 and matches the ordinary clean oracle's exact artifacts, terminal/status and full durable union.
- Before-admission change gives exact Admission(ReadsetChanged(LateLookupIdentityChanged)), with unchanged production inventory/head2/generation1.
- After-admission change gives actual CommitError::EditEpochChanged containing LateLookupIdentityChanged before publication, with unchanged production inventory/head2/generation1.

[Independent controls log](/var/tmp/review-refresh-lookup-recheck-149f0756/controls.log): **23 passed / 0 failed / 0 ignored**, 506 filtered, 44.27s. Exact names are in [control-names.txt](/var/tmp/review-refresh-lookup-recheck-149f0756/control-names.txt). These cover original late-font identity/search-shadow/alias controls, new-relative absence, byte-filename suffix/precedence, late resource scalar values and overflow, selected-field scalar runtime/overlay/profile behavior, mixed readset, date Some/None/fallback transitions, size-only inode/mtime legal neighbors, post-admission cached/external changes, poisoned new input, and unchanged disabled/full-stat producer behavior.

## Supplied versus independent counts

| Evidence | Supplied | Independently executed/checked in this recheck |
|---|---:|---:|
| Revised full native suite on fc4 | 823 passed / 0 failed / 66 ignored, 25 sections, exit0 | Parsed all 25 result sections: 823/0/66; trace_logs and format_reload_equivalence pass; no full rerun |
| Repaired refresh tests | 27/0/0 | 27/0/0 |
| Affected controls | Prior logs | 23/0/0 |
| Total repaired completed tests | — | **50 unique / 0 failed / 0 ignored** |
| Held engine new regression | Expected RED 0/1 | **1 expected-failure reproduction**, separate |
| Alias proof checker | 8/0 | **8/0 fresh own proofs**, plus 8/0 supplied packet recheck |
| Original six-pass proof checker | 45/0 | **45/0 fresh own controlled+real02010 proofs** |
| Fresh versus supplied exact comparisons | — | **35/0 mismatches**: candidate/oracle full artifact unions, both terminal streams, status for seven passes |
| Repair packet/archive manifests | 36 each | **36/36 each** |

Fresh export root was unique and nonexistent before launch: `/var/tmp/review-refresh-lookup-recheck-149f0756/evidence-independent`. [proof-checks.log](/var/tmp/review-refresh-lookup-recheck-149f0756/proof-checks.log) records all checks and comparisons. Six-pass checks confirm actual page25/generation1, candidate/oracle/durable bytes, terminal/status, everyjob once, controlled prefix once, and write-through publication inodes. The real fixture executed, with no format/fixture skip. Historical previous-review 60 tests, 45 checks and 30 comparisons are not counted again as new execution.

Before filtering, independently inspected helper --list: **529 actual test names / 27 refresh (3 closure +24 session)**. Independently verified repaired helper **108300376B SHA256 d05407f2a903cb897e0e1e9f8b637802268bd4ae7ff3bce046aff2a10e68270e**, RED helper **108230696B SHA256 f8e43dc4c2183d66436115c713d8c4a6287cdc53e7d9a587582170193bbb472b**, format **11326570B SHA256 a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea**. Source association is the supplied frozen-helper pin; no recompilation was performed. Pins and actual list are retained locally.

All helper tests used the pinned genuine format in LRS_SESSION_FORMAT and LRS_CHECKPOINT_FORMAT, LRS_SNAPSHOT_PROOF=1, LRS_REQUIRE_REAL_ARTICLE=1, RUST_MIN_STACK unset, --test-threads=1. Free storage measured 4100796416B before evidence and 4071919616B after, above the 1.5GiB hard floor with ample allowance for this bounded execution.

No source edits, builds, children, models, Arena, checkout setup, commits, pushes, PR, broad suite, corpus/reference/format/performance campaign or cleanup of retained data. Only own report/evidence and helper-created scratch were written; all historical source/helpers/formats/proofs remain preserved. Accepted root18e/796/schema33 and corpus106/14505 bug/08149 NO VERDICT/font-six deferral are unchanged.

**Scoped GO closes F1 and its affected neighbors for the private disk original-parent g0→g1 feature.** Existing one bounded active staged set per coordinator C+activeC scope remains; caller leases, extra coordinators, transient clones and global byte bounds remain excluded. Existing main/source/cursor/current-world/request/head/generation/root/read/runtime/metadata/receipt guards remain required. No memory/chaining, editor/cadence/COW/fork/capsule/schema/performance/corpus/auth/race/crash claim is added. Root retains the prior valid whole-feature review conclusions, reads this report, and owns subsequent integration.
