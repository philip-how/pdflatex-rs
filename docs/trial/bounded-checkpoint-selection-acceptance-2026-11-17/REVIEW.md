# Independent final HIGH correctness review

**Verdict: GO, scoped to the private bounded checkpoint retention/selection feature at source/test `18e582204eb3560b441f59fd089b689de14fdae8`, crates `ae1e1f8efe2ec940529134b48c2d8125b42839c9`, documented by HEAD `510b0cd9e3138a98e65906fac6c9830479246f0b`. No material correctness finding.**

This is one independent final read-only review, including the entire base-to-final feature and the root repairs. It does not authorize broader product, performance, memory, corpus or public-API claims. One nonblocking test/evidence precision comment is recorded below; it does not require a source HOLD.

Review performed 2026-11-17 UTC. Candidate: `/home/philip/.t3/worktrees/latex-rs/t3-000b4c9e-387786b4eb5ea748`, branch `t3/bounded-checkpoint-selection-docs`. I used `git -C` and direct candidate-file reads; the prepared review checkout was not treated as the feature. No children, other models, Arena, source edits, builds, broad suite/corpus/reference/format/performance campaigns, commits, pushes, PRs, cleanup or checkout setup were performed. Only new review artifacts and test-created scratch data were written.

## Objects and scope verified

- Read the root checkout's compact `docs/trial/MANAGER-NOTES.md` and authoritative `docs/trial/publication-continuity-contract-2026-11-16/ROOT-RETENTION-IMPLEMENTATION-PLAN.md`. The plan is present in the root checkout, not the candidate's historical docs tree.
- Read candidate final REPORT, ROOT-REPAIRS, PRE-REVIEW, COMMANDS, helper-pin, root-delta and verifier; also the original implementation REPORT/EVIDENCE. Prior PRE-GO was context, not substituted for this review.
- Reviewed full `d530aa082b0365e8bf6017efe8a7f11921bad8c4..18e58220` source: five files, +2623/-1, confined to `crates/lrs-vm/src/session/{mod,snapshot,retention,retention_tests,continuity_tests}.rs`. Read the entire new retention module and new tests, lineage changes, and surrounding existing admission/instantiation/publication/resolver paths.
- Separately reviewed `63a2a4b5..18e58220`: unused variant/diagnostic removal, formatting, and three new tests; no admission, runtime, continuity-owner or commit algorithm changes. The patch agrees with `root-delta.patch`.
- HEAD and both local remote-tracking refs (`origin` and `local-origin`) equal `510b0cd9...`; candidate status was clean. `18e58220..HEAD` is docs-only; crates diff is empty and HEAD crates tree is the expected `ae1e1f8...`.
- Independently read both packet directories from a **fresh, scoped `git archive HEAD` into memory**: final manifest **148/148** and corrected implementation manifest **136/136** hash-valid with unique paths. No new worktree/extraction was needed. All **137** small final evidence facts also match the supplied external final raw evidence bytes.
- Frozen executable SHA256 independently verified: `ea7503ecdb8089e26bfc4f2cee02812adcb9d3d52051ce5b24db5c2b37716c62`; format SHA256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`. Executable list exactly matches packet list: **502 actual `: test` names**, including **26** new retention names. Source-to-binary attribution uses the supplied committed-build pin; I did not rebuild it.

Provenance and archive results: [logs/provenance.txt](logs/provenance.txt).

## Correctness assessment

**Lineage and ordinary behavior.** `Session::start` mints an opaque token only at the end of successful continuity startup (`mod.rs:707`); the `Option::map` closure does not run on ordinary starts. No new ordinary token/Arc allocation or pool bookkeeping is introduced. Lineage lives beside the VM and remains absent from State, format and schema. Captures carry the original run; edited instantiation preserves the group but marks descendants. Ordinary/manual instantiation remains supported, and unedited continuity instantiation retains its existing refusal (`snapshot.rs:493`).

**Affinity, IDs and lifetime.** Retain checks session identity, original lineage, continuity binding, actual job name, document key, canonical/entry/symlink/origin and original source version before insertion (`retention.rs:306`). Existing-capture duplicates do not consume IDs or evict. Checked monotonic IDs are bound to a strong opaque pool identity, preventing cross-pool removal and address-reuse aliasing. Overflow returns before mutation. FIFO removes the smallest ID; insertion retains at most the positive configured entry count. Remove-all leaves affinity bound; clear unbinds it while preserving pool identity/counter. Selected snapshot Arcs and admissions survive eviction/remove/clear. This bounds retained pool entries only, not caller-held leases/IDs, all snapshots, bytes or RSS.

**Selection authority and purity.** Selection uses `&self`, checks current owner scope/state and expected run, then ranks by raw-prefix length, next line and newer ID. Its length/hash/epoch screens are necessary conditions already required by full admission. Every returned selection calls unchanged `admit_main_suffix_edit` (`retention.rs:623`); each entry can reach that call at most once. Disk screening bytes are not adopted as authoritative admission bytes: full admission freshly reads and checks the source identity. Memory bytes remain explicit. No VM clone, compile, request registration, publication, durable write, admission cache, resolver-cache clear or owner reseed is added by selection. Existing resolver fresh views share immutable state and have separate memo caches.

**Live publication and guard preservation.** `edit.rs:2040` still performs snapshot/prefix/suffix, source identity, continuity request, readset, environment and current-world validation. `build_continuity_admission` and `ContinuityTicket::mint_admission` use the live latest request, head and verified world, without requiring equality to captured head/world. Selected instantiation consumes the admission and retains the capture-ID check and existing clone/derive/rebind path. Runtime and final commit guards are unchanged; stale leases and post-selection tampering cannot obtain durable publication through this feature. Unknown owners refuse without selection mutation. Selection is admission, not a guarantee that the unread suffix will be runnable.

**Fallback and recovery.** The nearer-resource failure genuinely reaches full readset validation and selection falls back to the older admitted capture. The bounded late-map-resource variant publishes exactly against its ordinary clean oracle. The external TeX-input variant correctly reaches the unchanged `UnreceiptedExternalLookup` refusal before publication. Sticky-world same-Session startup still refuses, and explicit fresh ordinary Session/C2 recovery is exercised. No automatic clean/reset/reseed is introduced.

Root N1–N8 dispositions are consistent with the final diff. In particular, the same-boundary two captures have distinct capture identities, newer-ID tie selection, agreeing full admissions and continued artifact/terminal bytes; remove-all/clear/new-run behavior is positively exercised through commit. No material issue was found in these repairs.

## Independently executed evidence

The frozen final executable was invoked serially, with `RUST_MIN_STACK` unset, the genuine format in **both** `LRS_SESSION_FORMAT` and `LRS_CHECKPOINT_FORMAT`, `LRS_SNAPSHOT_PROOF=1`, `LRS_REQUIRE_REAL_ARTICLE=1`, and `--test-threads=1 --nocapture`. New evidence was isolated under `/var/tmp/review-bounded-selection-final-510b0cd9/evidence-independent`; supplied/old evidence was never overwritten. Filters were inspected against `--list` first. Full invocation record: [COMMANDS.md](COMMANDS.md).

| Independent filter | Passed |
|---|---:|
| `session::retention_tests::` (all owner/root units) | 20 |
| `session::continuity_tests::retention` (all new integrations) | 6 |
| `session::snapshot_tests::` | 7 |
| `session::progressive_pause_tests::` | 6 |
| `field_sensitive` | 30 |
| Exact partial-commit/Unknown, disabled ordinary, one-checkpoint repeated publication, root replacement at every stage, main-source output alias controls | 5 |
| **Total executions / unique names** | **74 / 74** |

**0 failed, 0 ignored, no skipping messages.** Every invocation exited 0. The field-sensitive set includes the existing changed-aux/readset/fresh-C2 control and real-article control. Raw logs and computed accounting are in [logs/independent-accounting.txt](logs/independent-accounting.txt).

The fresh controlled 27-page proof independently reproduced P0 plus five persistent later-to-earlier edits: IDs **3,2,1,0,0**, raw prefixes **791,641,341,62,62**, next lines **52,42,22,3,3**, and heads **2 through 6**. I checked actual candidate/oracle PDF/log/aux artifact and terminal bytes directly, summary status/pages, durable lengths/digests, and output-name sets. Actual output bytes also match the supplied final raw evidence. Aux bytes remain stable, PDF bytes change at each edit, and production PDF/log/aux inodes remain unchanged across each pass. The source harness constructs each oracle from that actual pass's pre-input directory, compares unnormalized bytes, asserts immutable captures, and never resets production outputs. The fresh positive resource-fallback candidate/oracle bytes likewise match each other and the frozen final raw evidence. Details: [logs/artifact-verification.txt](logs/artifact-verification.txt), with actual artifacts retained under `evidence-independent/`.

Separately, the **supplied** final full-suite log (not independently rerun) parses to **25 result sections, 796 passed / 0 failed / 66 ignored**, exactly baseline 770 + 26 new tests. `trace_logs` and `format_reload_equivalence` both pass. See [logs/supplied-suite-accounting.txt](logs/supplied-suite-accounting.txt). Prior DS 70-execution results remain supplied historical evidence, not this review's execution count.

## Material findings

**None.** No repair is required to clear this scoped source correctness gate.

## Nonblocking comment T1: aux selector test overstates its specific rejection proof

Location: candidate `crates/lrs-vm/src/session/continuity_tests.rs:3922` through `3947`, `retention_changed_aux_needs_clean_and_fresh_session_checkpoint`; report claims about selector aux invalidation should be read with this qualification.

The test changes aux bytes but deliberately leaves the main source unchanged. Full admission returns `NoUnreadSuffix` for unchanged main bytes at `edit.rs:2080–2083`, before `build_readset`/`validate_readset` at `2085–2090`. The test only asserts broad `NeedsClean | NeedsNewSession` and nonempty candidate errors, so its **selection refusal assertion** would pass even if aux validation were bypassed. Its subsequent actual `StaleWorld` startup refusal and fresh-Session/C2 recovery assertions are useful and genuine.

Suggested small follow-up: also make a prefix-compatible unread-suffix source edit, register that revision, and assert a candidate `Admission(ReadsetChanged(...))` aux-related category; alternatively qualify this test's evidence description. Do not weaken any guard. This is an optional coverage/evidence correction, **not a demonstrated production defect** and **not a HOLD**: the existing `continuity_field_sensitive_changed_aux_bytes_refuse_and_fresh_c2_recovers` (`continuity_tests.rs:2680`), independently run here, already makes that suffix edit and asserts the exact readset failure, and the selector forwards unchanged full admission for every candidate.

## Limits and hygiene

GO covers the private count-capped original-run feature only. It makes no byte/RSS/global snapshot bound, suffix-runnability, public API/editor/cadence, COW/fork/daemon, speed, schema, real-02010 multi-location selection, race-free or crash-atomic guarantee. Existing full-stat/raw utility/read/import/lookup/root/request/head/ticket/receipt rules retain their scope. Strict Enabled aux metadata can still refuse; the primary proof uses accepted FieldSensitive semantics. Sticky-world recovery can require a fresh Session. Corpus106, accepted14505 reference bug, 08149 NOVERDICT, font-six deferral and schema33 were not re-evaluated or waived.

No candidate or protected source was edited. No build/format helper was created, replaced or deleted. No old evidence/history/source/helper was removed. Storage remained about 4.35–4.36 GB free during this review, above the 1.5 GiB floor. Review artifacts occupy about 3.1 MiB; archive verification was in memory. Root owns any optional follow-up and integration; no merge/push was performed.
