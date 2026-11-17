# Staged-refresh P0: fail-closed source provenance, branch identity and commit seal

Status: **P0 implementation stage only; no selectable promotion, no generation
advance, no source GO.** Actual UTC 2026-11-17 17:10–17:44Z. Feature branch
`t3/checkpoint-refresh-design`; source commit
`2773aeac61f0e6a497db3ccb71ad57def19e1048` plus witness fix
`f64056a02c9aa316ded2214edd1ad7710c4f387c`; parent root constraint commit
`0a406429`. Protected accepted source `18e582204eb3560b441f59fd089b689de14fdae8`
is unchanged. Accepted 796/0/66/schema33 is unchanged and was not rerun.

Authoritative plan read in full:
`docs/trial/publication-continuity-contract-2026-11-16/ROOT-REFRESH-IMPLEMENTATION-PLAN.md`.
No manager, PLAN or root-plan file was edited.

## 1. What P0 implements

P0 is one coherent fail-closed ownership/provenance foundation:

1. **Derived-source provenance**. `SourceRevisionProvenance` and
   `DerivedSourceBaseline` distinguish an original physical `SourceOpen` from a
   derived branch revision. `capture_derived_edit_baseline` proves the branch's
   current full line bank/prefix/cursor is the original open plus the admitted
   edit. It never appends or rewrites a `SourceOpen`.
2. **Edited branch identity**. A continuity edited branch receives an opaque
   `BranchToken`; ordinary and unedited attempts receive `None`. The token is
   process-local and never serialized.
3. **Verified commit seal**. A successful edited continuity commit mints an
   opaque `ContinuityCommitSeal` only inside `FileLayer::commit`, after the
   verified own-write receipt advances the live head. It binds the exact owner,
   key, branch token, request epoch, generation, source, pre/post head, main
   identity and post-commit world digest. A failed, partial or unedited commit
   cannot produce a usable seal.
4. **Checked generation plumbing**. Owner and ticket carry a generation;
   direct snapshot admission checks the captured generation; ticket publication
   checks the live owner generation; checked overflow exists. Production
   generation advance is **not** called in P0; the checked transition is
   test-only.
5. **Focused fail-closed refusals**. Derived capture refuses changed source,
   changed line bank/prefix/cursor, raw main utility, second main open, aliases,
   missing/poisoned guard, unavailable ledger and unavailable local/resolver
   baselines.
6. **Guard-only late-state gate**. Before any staged facts are accepted, P0
   refuses a guard with any late resource, late lookup or late scalar probe.
   This is deliberately conservative: P0 does not claim that guard-only state
   is fully represented in the immutable ledger and future admission readset.

No pool, promotion, generation increment from production, staged set,
`2C` count claim, next-late selection or durable publication path through a
partial feature is added.

## 2. Exact source changes

Source commits: `2773aeac61f0e6a497db3ccb71ad57def19e1048` (P0 foundation)
and `f64056a02c9aa316ded2214edd1ad7710c4f387c` (verified-commit witness).

| File | Change |
|---|---|
| `crates/lrs-vm/src/host.rs` | Read-only `Host::attempt_layer()`. |
| `crates/lrs-vm/src/session/snapshot.rs` | `BranchToken`; mint only for a continuity edited branch; `capture_generation` on `ContinuitySnapshot`. |
| `crates/lrs-vm/src/session/edit.rs` | Derived-source types/capture; parent `SourceOpen` association; raw/line/prefix/cursor/utility/second-open/alias/source-change refusals; guard-only late-state refusal; direct snapshot generation check. |
| `crates/lrs-vm/src/session/continuity.rs` | Owner/ticket generation; checked test-only transition and overflow; stale-generation error; `ContinuityCommitSeal`. |
| `crates/lrs-vm/src/session/io.rs` | Seal minted only after verified receipt/head advance; seal carried in `Committed`. |
| `crates/lrs-vm/src/session/mod.rs` | `CommittedAttempt.continuity_seal`; `CompileAttempt.branch_token`; guard wiring; ordinary path remains `None`. |
| `crates/lrs-vm/src/session/retention.rs` | New continuity errors classified as `NeedsNewSession`; no promotion/retention activation. |
| `crates/lrs-vm/src/session/refresh_tests.rs` | 11 focused P0 tests. |

Source stat: 8 files, 1,032 insertions, 20 deletions across the two commits.

## 3. Source/provenance proof and refusal reuse

`capture_derived_edit_baseline`:

- obtains the branch guard without mutating the ledger;
- requires one file-0 `SourceOpen` and exact agreement between that receipt and
  the guard's parent source (`open_seq`, canonical id, raw length/hash, xord,
  origin);
- re-reads the actual disk source, requires the guard's admitted raw hash/length,
  single-link regular current metadata and canonical path;
- requires the full `files[0].lines` to equal `split_lines(actual, identity)`;
- reuses `capture_prefix` for current line, buffered line, endline char, pending
  token, reswitch, cursor/input-stack and prefix hashes;
- checks main raw utility (`Read` digest/range/whole/source, `Stat`, `MetaProbe`),
  second main `OpenInput`, output alias and `main_is_unambiguous`;
- records `DerivedFromEdit { parent_open_seq, parent_raw_len,
  parent_raw_sha256, request_epoch, admitted_raw_len,
  admitted_raw_sha256 }`;
- refuses memory sources in this first slice with a typed `Unsupported`;
- refuses any guard-only late resource/lookup/scalar until P1 closure.

The original `SourceOpen` remains unchanged. The test asserts exactly one file-0
`SourceOpen` and the original raw digest after derived capture.

## 4. Actual late-ledger/guard audit

Producer seams audited in `crates/lrs-vm/src/session/io.rs`:

- `find_file` / `find_file_bytes` call `guard_lookup` and `record_lookup` together
  when the ledger is enabled; continuity Sessions require observation enabled.
- `read_file` calls `guard_read` before `observe_read`; `observe_read` reserves
  the ledger hash budget and records a `Read`.
- `observe_metadata` calls `guard_metadata` or `guard_scalar_probe` before
  recording `Stat`/`MetaProbe`.
- `OpenInput` records its own ledger receipt.
- `ObservationLedger::reserve_hash`/`record` become sticky-overflowed; an
  overflow makes `edit_admission_available()` false, which derived capture
  refuses.
- `EditGuard` can still hold early guard-only state: an allowed late resource
  registered but not read, a late lookup before its read, or a late scalar probe.
  Existing commit revalidation checks it, but a newly derived admission would
  otherwise copy only the ledger.

**P0 disposition:** `capture_derived_edit_baseline` refuses any guard with
non-empty `late_resources`, `late_lookups` or `late_scalar_probes`. This is not a
closure proof and not a claim that such observations are preserved. P1 must
prove the exact ledger/readset mapping (including inherited guard-only state,
event-time phases/generations, unread resources, scalar + full-Stat provenance,
lookup absence/retarget and overflow) before promotion can use late-observed
branches.

## 5. Actual tests

No full suite, corpus, reference, format or performance campaign was run.

Focused command and result:

- `cargo test -j1 -p lrs-vm --lib refresh_ -- --nocapture`
  **11 passed / 0 failed / 0 ignored / 502 filtered out**.
- Affected accepted controls:
  `continuity_one_checkpoint_p0_p1_p2_smoke`,
  `continuity_stale_head_after_admission_refuses_without_writes`,
  `continuity_source_request_scope_and_digest_mismatch_refuse`,
  `continuity_normal_aux_old_c_refuses_and_fresh_c2_captures`,
  `continuity_field_sensitive_changed_aux_bytes_refuse_and_fresh_c2_recovers`,
  `retention_edited_branch_is_flagged_descendant_and_capture_refuses`,
  `retention_selected_lease_survives_capacity_eviction`,
  `edit_plain_disk_endpreamble_matches_clean`
  **8 passed / 0 failed / 0 ignored / 505 filtered out**.

P0 rows cover:

- original open + derived edit association, unchanged original `SourceOpen`;
- changed source, line bank, prefix/cursor and hardlink alias refusals;
- main raw utility and second main open refusals;
- exact branch seal and rejection of a second independent branch's token;
- no seal on pre-write refusal or partial/Unknown commit;
- stale generation on ticket and direct snapshot, plus checked overflow;
- ordinary attempt has no branch token/ticket/lineage/seal/owner;
- accepted ordinary, continuity P0/P1/P2, stale head/request, aux and retention
  controls still pass.

Raw logs and the exact test list are in this packet. No claim that the accepted
796-suite is unchanged by execution: it is unchanged because it was not run and
no accepted source was modified outside the feature branch.

## 6. Still closed / exact remaining work

P0 does **not** open any of the following:

- selectable promoted pool installation or promotion activation;
- production generation `g0 -> g1` advance;
- active staged set ownership/count cap (no `2C` claim is made);
- pool/lease/id retirement after promotion;
- staged snapshot creation at page boundaries;
- guard-only late-observation closure;
- next-late-edit selection from a promoted checkpoint;
- controlled stable-aux early-edit → commit → promote → next-late green;
- real 02010 control, changed-aux promotion behavior, root/lookup/metadata/
  import/partial lifecycle proofs;
- memory source or chained promotion (explicitly unsupported in this slice);
- public API, editor, daemon, cadence, COW/fork, capsule or schema.

P1 must consume the seal through a pool-owned transactional promotion that
preserves the old caller pool on failure, verifies owner/head/request/generation/
source/world/seal/branch association, installs only a fully built pool, then
advances generation. P1 must not call the test-only generation helper.

## 7. Storage, pins and no-claims

- First P0 check/run preflight: free `4,772,499,456 B` (above the 4 GiB
  first-build floor plus allowance), canonical target only, serial,
  `CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp`.
- After P0 source commits: free `4,531,535,872 B`; later evidence/pin copy
  remains above the 4 GiB floor. No cleanup, no duplicate target, hard stop
  1.5 GiB never approached.
- Frozen format unchanged: 11,326,570 B SHA256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- P0 test helper: `/var/tmp/lrs-refresh-p0-2026-11-17/helpers/lrs_vm-refresh-p0-f64056a0`,
  107,342,248 B SHA256
  `170186b202c23d49db6aaabe70c2036ad1dbd57bb0ada5c0a7c27f6219b7820e`.
- Raw logs/source patch/baseline are retained at
  `/var/tmp/lrs-refresh-p0-2026-11-17/`.

No public API, editor, speed, memory/RSS, corpus, reference, format, schema,
crash-atomic or race-free claim is made. No Arena reserve was used. Root owns
P1 continuation, reviews, final native genuine helper and Sol HIGH.
