# Independent final review: GO

Reviewed 2026-11-17, approximately 11:03–11:08 UTC, as the requested Sol HIGH review sub-agent. Work performed directly, read-only against the candidate; no children, other models, builds, source/test edits, broad-suite reruns, corpus/reference/performance/format campaigns, commits, pushes, PRs or merges.

**GO for exact source `c8a03d1695760c2ed06b732cded00d88c80b543f`, with documentation HEAD `123b10a59889afa35059adc2d23c3b32c4332aa9`, within the stated private scope.** No blocking correctness or regression finding. This is an independent final review result, not the implementation owner's self-approval or an instruction to merge.

## Candidate and method

Candidate: `/home/philip/.t3/worktrees/latex-rs/t3-280bfabf-c090f48dd579d931`, branch `t3/field-sensitive-metadata`. Inspected this checkout explicitly with `git -C`/candidate working-directory commands, not the inherited review checkout. HEAD is exact and candidate status was empty at start and finish. Both local remote-tracking refs `origin/t3/field-sensitive-metadata` and `local-origin/t3/field-sensitive-metadata` resolve to that HEAD; no network fetch was performed. Protected `crates` tail from c8a03d16 to HEAD is empty.

Reviewed the complete feature production diff from accepted base `a5450f4276abb621b7fbbd1580b9aada48d1e812`, affected callers, surrounding admission/runtime/commit code, and decisive tests across all eight changed lrs-vm files: host.rs, pdfutil.rs, session/{io,observation,edit,observation_tests,edit_admission_tests,continuity_tests}. Production changes are confined to five files; the other three contain the feature tests. Read the final REPORT, ROOT-REPAIRS, PRE-REVIEW, COMMANDS, helper pin, manifest and source patch, P2 packet, and the three specified root implementation/activation/assessment contracts. Did not rely on PRE-GO to cover the later root repair.

Verified:

- Final helper: 105994648 bytes; SHA256 `dd52a250c8d819a9b72d50bf5872ba42a511890d57e909b84579f99e1eb10e97`; actual `--list` has **476 test names**, and matches the packet list byte for byte.
- Genuine format: 11326570 bytes; SHA256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Final manifest **85/85**, corrected P2 manifest **43/43**, both against checkout files and independently against committed HEAD blobs. Final packet has **72 evidence files / 18 summaries**, plus other packet files. Manifest is self-excluding.
- Retained source-diff.patch exactly equals `git diff beed3fc5 c8a03d16 -- crates`; source-head.txt names the complete c8 source SHA.
- Supplied final raw native log sums to **770 passed / 0 failed / 66 ignored in 25 sections**. This is supplied owner execution, not an independently rerun full suite. Its reported delta is accepted 738 + 32 active feature tests. Retained RED shows the new late-resource date assertion failing because old revalidate returned Ok; GREEN and final-helper execution cover the repair.

Machine-readable checks and pair hashes: `verification.json`. Raw independent logs: `field-sensitive.log`, `controls.log`, `date-policy.log`; controls selection and exact invocation code: `run-controls.py`. Verification code: `verify-review.py`. Independent files are entirely under this review directory.

## Independently executed focused checks

Used only the frozen final helper, normal stack, serial `--test-threads=1`, genuine `LRS_SESSION_FORMAT`, `LRS_REQUIRE_REAL_ARTICLE=1`, and `LRS_SNAPSHOT_PROOF=1`. TMPDIR and all exported evidence were reviewer-owned paths below this directory; frozen packet/evidence was not overwritten.

| Selection | Result |
|---|---|
| `field_sensitive --nocapture --test-threads=1` | 30 passed / 0 failed / 0 ignored |
| 22 exact compatibility/publication controls in run-controls.py | 22 passed / 0 failed / 0 ignored |
| Four `continuity_field_sensitive_moddate` tests with SOURCE_DATE_EPOCH=1600000000 and FORCE_SOURCE_DATE=1 | 4 passed / 0 failed / 0 ignored |
| Total executions | **56 passed / 0 failed**, **52 unique tests** |

The 30-test run includes the new synthetic bounded late-resource test (unchanged date, date-only rejection, size-only unchanged-byte/changed-mtime legal neighbour, unknown-path rejection and scalar receipt overflow), live PDF-import Stat+MetaProbe coexistence, captured Unavailable, runtime phase/profile guards, explicit failed metadata shapes, selected-field/provenance replay, main raw utility refusals, scalar inode neighbour versus real-read inode refusal, digest/range/zero-length binding, lookup absence, late size change, changed aux/fresh C2, local-world and three-stage root replacement.

The 22 exact controls include ordinary Disabled and Enabled seams, raw utilities, PDF import reread, late-font lookup/alias revalidation, partial/unexpected commit owner Unknown, hardlink/source-output aliases, strict old-aux/full-Stat refusal, owned tamper before/after admission, exact receipt replay refusal, output-parent and root replacement, same-byte memory ticket revocation, stale publication head and uncovered outputs. Exact names and exit codes are retained in controls-result.json; each control actually ran one test.

Normal article C→P0→E1→E2 **actually ran** and passed with real stable aux. Source inspection confirms no nofiles/reset, separate ordinary oracles copied from each actual prepass directory, complete in-memory artifact/terminal/status/page/durable-byte equality, distinct PDF edits, heads 1→2→3 and unchanged capture fingerprint/identity. Real 02010 **actually ran**, printed `edited admission succeeded`, and passed P0 plus **one** edited old-C E1 publication with stable aux and head2. Required-fixture mode prevents fixture absence or edited-admission refusal from counting as success.

I independently compared saved full artifact bytes, terminal bytes, status/page/hash summary fields and durable inventory names/lengths/content hashes for normal P0/E1/E2 and real02010 P0/E1 against their respective saved clean oracles. All five pairs match. Each pair has three output artifacts. Each of the ten candidate/oracle artifact sets and its summary also matches the frozen final evidence. Physical inode/mtime fields differ between independent directories as expected and were not treated as equality evidence. Clean-oracle evidence comes from real committed oracle passes; a copied prepass disk was not assumed to contain expected postcompile output. Real E1 artifact aggregate is `01ab96bcea3f904d709125b4d8d4269573aa9a23a0cd1a3b44a46ac441d8c226`; normal E2 aggregate is `6eb61ab94aba07acd4c0ae173cddbada81d1b00861652ec418ec806f6b46948e`.

## Source assessment

The scalar seam records the actual metadata result that supplies the primitive return; a subsequent identity stat does not manufacture its value. FieldSensitive switches only size/date consumers; generic imports retain full Stat. Disabled still selects the original generic route and returns before observation maintenance, and Enabled retains full metadata checking. The ordinary absence path remains a negative lookup; a failed stat after a supplied target is an explicit Unavailable event. Captured Unavailable refuses edited reuse and runtime external Unavailable poisons; valid ModDate None remains distinct and falls back through the retained session epoch/date policy.

EditReadset captures ledger policy. Immutable same-session/snapshot identity retains profile and date settings through derivation; scalar receipts under another profile refuse. Runtime selection includes kind and external phase and checks entry/canonical/symlink provenance. Fresh scalar replay checks full canonical resolution even when the final entry is a symlink, then compares only the selected field. Real source/open/read/import/digest/range facts retain their own strict checks, independently of scalar equivalence.

The c8 strengthening is sound in context. Only a previously registered bounded late resource can reach its branch; registration still requires the existing allowed resource lookup path and preserves late lookup receipts. Each external scalar event stores its actual result and provenance. The 4096-event bound poisons on excess. Fresh commit checks poison, source, every late lookup, read-required and actual byte hash, then **every retained late scalar result**, before validating captured readset/local world. A date-only mutation can no longer escape through unchanged bytes. Unknown late scalar targets remain refused. Generic late metadata policy is unchanged.

Semantic captured observations are not rewritten by continuity publication. A separate expected world is derived from verified publication state; scalar support does not waive roots, request/head/owner/ticket, source aliases, output coverage, read identity or commit receipts. The guard is revalidated in FileLayer::commit before durable publication. No new race-free or crash-atomic property is inferred from that ordering.

## Actionable blocking findings

None. No required source repair for this exact candidate.

## Nonblocking comments / coverage observations

1. **Low, stale source comment**, `crates/lrs-vm/src/session/io.rs:1271`: still says “admission/activation stays unavailable.” Repro: read that comment and the active FieldSensitive admission path; the live mixed-readset and article tests demonstrate activation. Minimal repair: remove the obsolete staging clause. No runtime effect; does not change GO. This is one comment left after the reported stale-comment cleanup.
2. **Low, optional regression coverage**, `crates/lrs-vm/src/session/observation_tests.rs:1227`: the provenance test covers ancestor retarget with a regular final entry and final symlink text retarget separately, but does not directly construct an unchanged final symlink text plus retargeted ancestor. The unconditional fresh canonical comparison at edit.rs:1152 covers the combined case by inspection. Minimal follow-up: add that combined fixture as a dedicated negative; no source defect reproduced and no additional test/source edits were made in this gate.

## Scope and handback

GO applies to private opt-in fixed-clock/captured-terminal/closed-stdin serial Session, one job and single-link covered outputs. It does not establish arbitrary-paper aux stability, repeated real02010 edits, public API/editor readiness, performance, concurrency, authentication, crash atomicity or race freedom. Normal article proof has no new direct prefix/everyjob marker-count claim. Complete in-memory session snapshots were assessed on their own contract, without imposing old pre-first-shipout capsule restrictions.

No schema33/format change or selector/pool/COW/daemon/settler/new-capsule work was found in the feature source. Corpus106 verification, accepted14505bug, 08149 NOVERDICT and font-six deferral remain outside this gate and unchanged.

Candidate remained clean and exact. Review artifacts occupy approximately 2.4 MB. Final free space checked at 2992025600 bytes (about 2.79 GiB), above the 1.5 GiB floor. No cleanup or helper/proof deletion was performed.
