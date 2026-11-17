# Repeated-refresh P2: complete affected proofs, real 02010, transitive alias (UNMERGED)

Status: **P2 tests/evidence only. No source GO, merge, PR or public claim.**
Actual UTC start 2026-11-17 22:30Z; final evidence 23:01–23:02Z.
Branch `t3/bounded-g0-refresh-witness`; P1 base source
`53d2ca51ae04aada6186d50586e941a929bf2657` / docs `5dea850e`; merge
`0523422d` of root plan `73f0723b1b7bb7df0dfc709e2be23228f7350499` (plan/notes
only); P2 source/tests commit `41cc4554d22dbd793dc1fecab4f939ceb37da9df`.
Protected accepted engine `fc4cfa57/crates34e9563d` and 823/schema33 remain
unchanged and not rerun.

Authoritative full `ROOT-REPEATED-REFRESH-P2-PLAN.md` read. No root engine
change, P0/P1 redo, new worktree, manager/root PLAN edit or fixture substitution.

## 1. Actual verification

Executed on exact committed source `41cc4554` with the canonical target,
serial `-j1`, `CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`, genuine format and
normal stack:

- `session::refresh_tests`: **35/35 passed** (`focused.log`).
- `session::retention_tests`: **20/20 passed** (`retention.log`).
- Focused scalar/full-Stat/import/read/digest/range preservation: **13/13 passed**
  (`preservation.log`).
- **68 focused tests executed / 68 passed / 0 failed.**
- Standalone evidence verifier: **909 actual checks / PASS, 48 pass sets**
  (`verify-p2.log`); it requires the real fixture and verifies candidate vs
  oracle bytes, terminals, published durable/oracle bytes, source digests
  against retained sources, selection/aux facts and negative refusal state
  counts. It is not skip-tolerant for the claimed real control.

Full test list: **540 names / 35 refresh names** (`test-list.txt`). No full
suite, corpus, reference, format or performance campaign.

## 2. Real 2401.02010 two-promotion control

`refresh_real_02010_two_promotions_selects_new_c2_page25` on the retained real
fixture, original pool preamble/10/20/25 and P0:

- early1 line 178 `classical -> classic01`, first explicit request, select the
  original preamble, **stage the derived preamble immediately** then actual
  page10/20/25 (cap 4), exact prepass ordinary oracle, commit, promote g1.
- late1 line 1520 `variety -> varie01`, selects the new C1 page25, exact
  oracle, commit head3.
- early2 line 178 `classic01 -> classic02` from the **promoted C1 preamble**,
  stages derived preamble + page10/20/25, exact oracle, commit, promote g2.
- late2 line 1520 `varie01 -> varie02`, selects the **new C2 page25**, exact
  oracle, commit head5/generation2.
- Every pass has an independent ordinary oracle copied from that pass's actual
  edited pre-attempt inputs; full candidate/oracle/published output union,
  terminal bytes, status/pages, output inodes and source/prefix/cursor/witness/
  head/request/generation/seal facts are asserted or retained.
- `aux-facts.txt` records actual aux SHA-256 before and after every pass; the
  run completed with no unexpected aux change, reset, delete, mtime repair,
  extra production clean pass or oracle-output adoption.
- Verified pass sets: `/pass-bytes/02010-g2-P0`, `02010-g2-early1`,
  `02010-g2-late1`, `02010-g2-early2`, `02010-g2-late2`; proof root
  `real-02010-g2`.

## 3. Transitive external TFM alias — complete P2 edges

`refresh_alias_survives_two_promotions_and_refuses_at_g2_edges` acquires and
reads one actual external TFM only in early1 before staging, never relooks it
up later, and keeps canonical bytes/dev/inode/nlink unchanged while mutating
only symlink text (absolute -> relative) at each required edge:

| Case | Result |
|---|---|
| stable | exact early1/late1/early2/late2 oracles; alias survives both promotions; exactly one alias lookup receipt; C2 page2 selected at head5/gen2. |
| before early2 admission | `LateLookupIdentityChanged` at selection; no branch/entry/durable/head/gen change (head3/gen1). |
| after early2 admission before commit | `EditEpochChanged` containing `LateLookupIdentityChanged`; no seal/promotion/durable effect (head3/gen1); staged set cancelled. |
| after g2 promotion before late2 admission | `LateLookupIdentityChanged`; no late2 admission/entry/durable change (head4/gen2). |
| after late2 admission before commit | `EditEpochChanged` containing `LateLookupIdentityChanged`; no durable change (head4/gen2). |
| inherited resource bytes changed after g2, before late2 admission | precise admission refusal (`ExternalInputChanged`/`LateResourceChanged`); no effects. |
| inherited resource bytes changed after late2 admission before commit | `EditEpochChanged` containing `LateResourceChanged`; no effects. |

The stable case also preserves the inherited resource hash exactly and the
cumulative resource count/byte and lookup counters without reset. Original
readset replay and the strong inherited lookup validator remain both active;
no lookup facts are forged and the alias is never relooked up.

## 4. g>=1 state / failure coverage added or mapped

New actual generation-1 tests:

- `refresh_g1_stale_head_refuses_promotion`
- `refresh_g1_stale_request_refuses_promotion`
- `refresh_g1_stale_source_refuses_promotion`
- `refresh_g1_stale_world_refuses_promotion`
- `refresh_g1_root_replacement_after_commit_refuses_promotion` (root replaced
  preserving child files/inodes after commit, before promotion; `StaleWorld`,
  pool/generation/staged set unchanged).

Existing proofs mapped explicitly (not blindly cloned):

- wrong branch seal / owner / key / branch: accepted g0
  `refresh_wrong_branch_seal_preserves_old_pool_and_live_head` plus P1 g2
  wrong-seal control in the controlled green.
- missing/forged parent, anchor/current raw/line/generation, overflow:
  `refresh_promoted_preamble_parentage_requires_live_g1_parent`,
  `refresh_revision_witness_legal_shape_anchor_current_raw_and_overflow`.
- retired old pool/id, direct snapshot, selected lease/admission before
  clone/write: controlled green C1/C2 and alias retirement checks.
- cancel/retry/capacity/duplicate/two coordinators/atomic set metadata:
  `refresh_staged_lifecycle_capacity_cancel_and_single_active` plus the 20
  retention tests; the P1 atomic capacity check asserts cached revision and
  staged length are unchanged on `Capacity`.
- partial commit -> `Unknown` / no seal: `refresh_failed_commit_mints_no_seal`.
- poison/guard-only late closure: `refresh_guard_only_late_receipts_must_be_ledger_closed`.
- scalar selected-field negative and same-result legal neighbor:
  `refresh_scalar_closure_binds_value_provenance_and_phase`,
  `field_sensitive_scalar_replay_compares_only_actual_selected_field`; Size does
  not bind inode/nlink/mtime.
- full Stat/import/read/digest/range:
  `enabled_size_and_date_seams_keep_full_stat_unchanged`,
  `field_sensitive_pdf_import_identity_keeps_full_stat`,
  `raw_digest_and_range_reads_bind_result_and_whole_hashes`,
  `continuity_field_sensitive_digest_range_and_zero_length_stay_exact`
  (all passed in `preservation.log`).
- changed semantic aux: controlled green refuses the old C2 candidate on the
  changed aux, then a new continuity Session on the actual changed aux
  completes a fresh pass; no settling/rebind claim.

## 5. P1 evidence-path correction

The P1 report wording referenced `pass-bytes/controlled-g2`-labelled sets.
The actual P1 pass sets are `/pass-bytes/P0`, `early`, `late`, `early2`,
`late2` (and the other pass labels); `controlled-g2` is the retained proof
directory, not a pass-bytes prefix. The historical P1 packet is preserved
unchanged; this P2 report is the correction. P2 evidence uses the actual
labels above and the verifier resolves published `*-durable`/`*-oracle`
directories back to those pass sets.

Fingerprints are diagnostics only; no complete cryptographic VM hash is
claimed. No global byte/RSS bound is claimed; witness is O(1), ledger/resources
remain cumulative and pools count-bounded per coordinator.

## 6. Pins / storage / limits

- New final focused helper:
  `/var/tmp/lrs-refresh-p2-final5-2026-11-17/helpers/lrs_vm-refresh-p2-41cc4554`
  108792672 B, SHA-256
  `986bb74c542e379df6d2b7c5cb7cb796c330df13567deffab2fa38ef7e5794c9`.
- Format unchanged: 11326570 B, SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Free storage was 3.91GB before the final run and 3.80GB after; canonical
  target serial, no competing writer/duplicate target, hard stop not approached.
- P2 does not self-approve. No merge/PR/main-trial-sibling push/history rewrite.
  Full coherent DS pre-review, repairs, final native-genuine/frozen helper+list
  and root Sol HIGH remain root-owned.
