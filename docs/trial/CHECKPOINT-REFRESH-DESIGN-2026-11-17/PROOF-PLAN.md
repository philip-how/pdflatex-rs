# Proof plan: staged replacement refresh

Status: future test design only. No test was added or run; no build. Source base
`24aa681b`, protected source `18e58220`, accepted suite 796/0/66/schema33. This
plan does not authorize implementation.

## 1. Minimum current RED (no build now)

The existing test
`retention_edited_branch_is_flagged_descendant_and_capture_refuses`
([retention_tests.rs:186](../../../crates/lrs-vm/src/session/retention_tests.rs#L186))
already demonstrates the actual current refusal:

1. start a continuity P0, pause, capture an original snapshot;
2. edit the disk source, request the revision, admit and instantiate an edited
   branch;
3. call `branch.snapshot()`;
4. current result: `SnapshotError::Unsupported` containing main-edit-baseline/
   continuity refusal.

The source reason is `capture_edit_baseline`: it requires the original
`SourceOpen` line count/translated hash and raw hash
([edit.rs:1735](../../../crates/lrs-vm/src/session/edit.rs#L1735)), while
`edit::derive` has created the admitted full line bank and installed a guard with
the parent source baseline
([edit.rs:2294](../../../crates/lrs-vm/src/session/edit.rs#L2294),
[edit.rs:2314](../../../crates/lrs-vm/src/session/edit.rs#L2314)). There is no
staged lineage, derived source revision, generation, staged set or promotion
today.

Future RED cases must fail before implementation, not be rewritten after a
refusal:

- `red_staged_capture_absent`: the branch capture refuses; no staged entry.
- `red_no_promotion`: no API accepts a staged set; old pool only.
- `red_no_generation_retirement`: an old selected lease/pool has only
  request/head checks today, so a future promotion test cannot assert
  `StaleGeneration`.
- `red_no_derived_source_receipt`: `capture_edit_baseline` has only
  `Original Open` provenance; there is no `DerivedFromEdit` record.

No existing positive is relabelled as new-feature evidence.

## 2. Controlled stable-aux fixture

Use the existing deterministic small article/real-format helpers from
`snapshot_tests`/`retention_tests`, private test modules only. Extend the
accepted 27-page controlled article or a small multi-page article with a marker
after the preamble prefix and before page10, and a late marker after page25.
Fixed clock, batch/closed terminal/stdin, normal stack, one serial owner, cap4.

The fixture must make the actual cursor/raw-prefix facts visible; do not infer
page locations from printed labels.

### Green sequence: early edit -> commit -> new late checkpoint -> next late edit

1. **P0 original run**
   - Continuity Session, cap4, one original `RunToken`.
   - Pause at actual EndPreamble/page10/page20/page25; capture originals `Cpre`,
     `C10`, `C20`, `C25`; retain exactly four.
   - Copy actual pre-P0 inputs to a separate oracle dir; run an ordinary clean
     oracle; compare in memory. Continue and commit P0 at head 1.
   - Assert captures are head 0/epoch 1, immutable, production directory
     unchanged, no reset/delete.
2. **Early edit**
   - Write one same-length visible prose edit after the preamble raw prefix and
     before the page10 prefix; request revision epoch 2.
   - Select old pool: expect `Cpre`.
   - Instantiate edited branch; P0 head remains 1, request epoch 2.
   - At actual page10/page20/page25 pauses on the branch, call
     `snapshot_staged_replacement` for each boundary. The branch must continue
     without replaying startup/prefix.
   - Assert staged snapshots are non-selectable, lineage `StagedReplacement`,
     stamp `from_generation=0`, `to_generation=1`, `head_before=1`,
     `head_after=2`, request epoch 2, derived source hash/line bank and
     `DerivedFromEdit` provenance. Assert no new `SourceOpen` observation was
     fabricated.
   - Continue to finish; run the exact ordinary clean oracle in a separate
     context copied from this pass's **actual pre-edit** bytes+metadata; commit
     branch; assert head 2, exact PDF/log/full named-output union, terminal,
     status/pages, durable outputs, write-through inodes and receipts.
3. **Promotion**
   - Build `StagedReplacement` from the three staged entries; promote with the
     successful commit result, same Session, current owner.
   - Assert new pool generation 1, capacity 4, entries exactly the new set; old
     pool generation 0, old ids/old leases stale; owner generation 1; head 2;
     request epoch 2; source hash equals staged derived hash.
   - Assert old captures and their fingerprints are unchanged.
   - Assert no refresh-time durable write occurred during capture/promotion
     beyond the branch's already completed commit.
4. **Next late edit**
   - Write one late edit after the page25 prefix; request epoch 3.
   - Select new pool: must return the newly staged page25 snapshot, not old
     `Cpre`/old page25; full admission still runs.
   - Instantiate, continue, commit; assert head 3; exact ordinary clean oracle
     copied from actual pre-edit bytes+metadata; same production directory;
     no reset/delete; captures old/new immutable.
   - Assert no `start_job`, `\everyjob`, source-prefix or preamble replay inside
     either branch (terminal marker/counter exactly one occurrence per branch).
5. **No extra clean pass**
   - Count production `SourceOpen`/start events: P0 has one, early branch has
     the inherited original open plus derived edit, next late branch inherits
     the staged derived open plus next edit. The only ordinary clean Sessions
     are the separate in-memory oracle contexts. Assert the production path did
     not run a duplicate full clean pass between early commit and next late
     edit.
   - This proves B did not secretly use A.

### Real 2401.02010 control

After the controlled green, repeat a minimal real control using the retained
real stable-aux fixture, cap4, actual EndPreamble/page10/page20/page25. The
accepted facts are preamble 4462, page10 46359, page20 75306, page25 92553 raw
bytes; early edit after preamble and next late edit after page25. Require:

- early branch staged at actual page10/page20/page25 and committed exact;
- promotion succeeds at the next head;
- next late edit selects the newly staged page25-equivalent, not old preamble;
- exact per-pass ordinary oracles, same production directory, immutable old
  captures, no resets/retries;
- record but do not optimize capture overhead; no performance exit.

The existing 625-check evidence checker and external artifacts are inputs, not a
new build.

## 3. Required negatives

| Negative | Setup | Required refusal / state |
|---|---|---|
| `negative_old_pool_after_promotion` | Promote at generation 1, call `select` on old generation-0 pool | `NeedsNewSession`/`StaleGeneration`; no admission, no write, head/epoch unchanged. |
| `negative_old_lease_after_promotion` | Select an old-pool lease before promotion; promote; instantiate/commit lease | `StaleGeneration`/`StalePublicationHead` before first write; durables unchanged; old snapshot immutable. |
| `negative_old_id_wrong_pool` | Use an old `RetentionId` on the new pool | `RemoveError::WrongPool`; no entry removed. |
| `negative_stale_source_after_capture` | Change source bytes/path/inode after staged capture, before promotion | `PromotionRefused` (`SourceChangedSinceCommit`); generation/head unchanged; old pool intact; no promoted entry. |
| `negative_stale_head` | Advance head or commit another serial pass between branch commit and promotion | `PromotionRefused` stale head; old pool/generation unchanged. |
| `negative_stale_request` | Register a newer request after branch capture | `PromotionRefused` stale request; no new generation. |
| `negative_stale_generation` | Manually attempt an old-generation ticket/pool after promotion | `StaleGeneration`/`NeedsNewSession`; no write. |
| `negative_guard_poison` | Mutate an external resource/read/stat/lookup/alias observed by the branch before staging/commit | Existing `EditMismatch`/`EditEpochChanged`; no staged entry or no promotion; no waivers. |
| `negative_late_resource_changed` | Read a new allowed font/map/encoding resource in the branch, then change its bytes before commit | `LateResourceChanged` at guard revalidation/commit; no promotion. |
| `negative_late_resource_unread` | Register/retain a late resource but never read it | `LateResourceUnread`; no successful commit/promotion. |
| `negative_aux_changed_semantic` | Source edit changes aux bytes, or rewrite aux after promotion | Next admission `ExternalInputChanged`/`ExternalSourceChanged`/`NeedsClean`; no automatic rebase; fresh pass required. |
| `negative_aux_stable_control` | Same-length visible prose edit with byte-identical aux | Exact reuse; aux/log/PDF inodes and bytes per existing accepted behavior. |
| `negative_changed_aux_fresh_pass` | Changed aux then explicit fresh Session/capture | Old/new staged candidates refuse; fresh ordinary/continuation pass works; no old snapshot resurrection. |
| `negative_changed_stat` | Change only mtime/inode/len/nlink of a captured external file, same bytes | `ExternalMetadataChanged`/`ExternalScalarProvenanceChanged`; full Stat/scalar not waived. |
| `negative_changed_read` | Same size different bytes in a captured `Read`/`OpenInput`/`SourceOpen` external input | `ExternalInputChanged`/`ExternalSourceChanged`; no adoption. |
| `negative_digest_range_import` | Change pdfmdfivesum/pdffiledump/import source bytes/metadata | Existing typed digest/range/import refusal; no raw-main waiver. |
| `negative_lookup_absence` | A negative lookup becomes present, including an own output/shadow | Existing `AbsenceBecamePresent`/lookup refusal. |
| `negative_lookup_retarget` | Symlink/alias ancestor retargets while leaf spelling is unchanged | Existing retarget/alias refusal. |
| `negative_raw_main_second_open` | Branch reads main via raw utility or opens a second occurrence | `MainSourceRawUtility`/`SecondMainSourceOccurrence`; staged capture refuses. |
| `negative_alias_hardlink_symlink` | Source/output symlink, hardlink, multiply linked source, output alias | Existing `MainSourceAliased`/`ContinuityRefused`/preflight; no ordinary-path regression. |
| `negative_root_identity` | Replace cwd/output root, remove/recreate a directory, or change root identity after capture/promotion | `StaleWorld`/`StaleGeneration`/`NeedsNewSession`; no cross-root publish. |
| `negative_current_world` | Change a local output/aux/other entry after commit before next admission | `StaleWorld`/`External...`; no promotion fallback. |
| `negative_partial_unknown` | Inject a post-write failure during branch commit | No promotion; owner `Unknown`; old pool cannot be used; no rollback/delete/restore. |
| `negative_cancel_discard` | Capture staged set, then discard/cancel branch | Staged snapshots drop; old pool/head/epoch/generation unchanged; no durable write. |
| `negative_staging_full` | Attempt more than capacity captures | `StagingFull`; prior entries intact; no partial promotion; branch still usable. |
| `negative_double_promote` | Promote same staged set twice | Second attempt fails by consumed value/generation/head; no duplicate pool/head. |
| `negative_mixed_branch_staging` | Capture from two independently instantiated branches with same source/head/epoch | Branch-token mismatch; no mixed set/promotion. |
| `negative_memory_scope` | Memory main source in first slice if promotion is disk-scoped | Explicit `UnsupportedMemorySource`; A/fresh Session recovery documented, no fake disk path. |
| `negative_chained_parent` | Try to stage from a branch selected from a promoted snapshot, or after generation 1 | Explicit `UnsupportedChainedPromotion`/generation refusal; no fake multi-hop provenance; A/fresh Session required. |

Do not run all historical negatives in one new campaign; map each row to the
existing affected test and add only the staged-specific ones. Existing full
suite/corpus/reference/format gates remain out of scope.

## 4. Exactness and evidence rules

- Every production pass gets an independent ordinary clean Session in a
  separate sibling, copied from that pass's **actual pre-input bytes and
  metadata**. Expected artifacts are compared in memory; committed oracle
  outputs are retained separately and never adopted into production.
- Require exact PDF/log/aux and full named-output union bytes, terminal bytes,
  status/pages and durable file bytes.
- Do not reset, delete, restore, re-copy or rewrite mtimes in the production
  directory between passes. Do not seed a new oracle from stale post-compile
  outputs.
- Preserve and hash old captures, old pool entries, old leases and old receipts.
  A capture fingerprint or a retained original must not change.
- Record actual request epoch, head, generation, source hash/line hash, raw
  prefix bytes, boundary, snapshot capture id and pool id for each pass.
- Record capture/promotion failures as results, not retries. No threshold rescue,
  hidden fallback, duplicate target or automatic clean pass.
- The ordinary/disabled path gets a regression check; no extra walks/hashes or
  owner allocation are allowed.
- No full suite/build is required for the first green design check. Any future
  source build must separately obey the explicit first-build floor, canonical
  target, serial policy and storage stop; this docs task does not reinterpret
  any floor.

## 5. Settling probe

No separate execution probe is needed to choose the design. The key invariants
are source-auditable now:

- the guard binds the admitted edited hash/length;
- `derive` is the only session path that rewrites main `FileData.lines`;
- `capture_prefix` already validates the current cursor/buffer;
- guard late receipts are backed by the observation ledger or force
  overflow/unavailable refusal;
- commit already verifies source/world/receipts before head advance;
- promotion can require the exact commit head/request/generation/source/world.

The remaining uncertainty is end-to-end output exactness after promotion, which
is the future RED->GREEN proof above, not a speculative settling experiment. If
root wants one bounded experiment before authorizing implementation, the only
appropriate probe is the controlled stable-aux green sequence in section 2,
with no real paper, no timing exit and no code change beyond a temporary
unretained harness; this design does not run it.

## 6. Acceptance criteria and estimate

First green acceptance requires:

- the controlled stable-aux early-edit -> commit -> promote -> next-late
  sequence with exact actual-input oracles;
- old generation/pool/lease refusal and unchanged old captures;
- no hidden duplicate clean pass or prefix replay;
- all staged-specific negatives above with typed refusals and no durable
  writes on pre-write failures;
- a real 2401.02010 control with exact oracles and immutable old captures;
- ordinary path regression.

Estimate 10-13 h across two windows: source derivation 2.5 h, staged
capture/generation 2.5 h, bounded promotion/retirement 2.5 h, tests/oracles/
negatives 4 h, pre-review/repair 1.5 h. First green after seams about 4-5 h.
No implementation, test, build, model, child or Arena authorization is implied.
