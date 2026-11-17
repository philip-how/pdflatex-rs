# Repeated-refresh P1: checked 3-generation staging/promotion (UNMERGED)

Status: **P1 implementation/proof only. No source GO, merge, PR or positive
claim beyond the focused controlled evidence below.** P0 source `860e4778` was
reviewed by root; P1 continues the same branch/checkout.
Actual UTC start 2026-11-17 21:52Z; focused final evidence 22:23–22:24Z.
Branch `t3/bounded-g0-refresh-witness`; merge `e0cba043` of root plan
`19a62cd2f4fda7dab6ec742a31429445451ada1c` (plan/notes only, history preserved);
P1 source/tests commit `53d2ca51ae04aada6186d50586e941a929bf2657`.
Protected accepted engine `fc4cfa5730a540d51a5e044aef74f7b57255d323` /
crates `34e9563d1e1cfae064061d9ffe2638d34ce18989` and
823passed/0failed/66ignored/schema33 are unchanged and not rerun.

Authoritative full plan read: `ROOT-REPEATED-REFRESH-P1-PLAN.md`. No manager or
root PLAN edit; no P0 redo, new worktree, manual SourceOpen guard port or root
engine change.

## 1. Implemented P1

1. **Generalized checked derived capture.** `capture_derived_edit_baseline_with_parent`
   validates the checked parent witness against the branch guard source, ticket
   generation, current raw/line facts, and the one immutable file-0
   `SourceOpen` anchor. `g0` keeps the accepted literal receipt comparison,
   values and refusal categories. At `g>=1` the immutable anchor is compared to
   the original physical receipt while the selected parent's current raw and
   full translated-line facts come from the checked revision witness, never
   from the original raw. Actual admitted raw/full line bank/cursor/prefix,
   source request, single-link/alias/second-open/raw-utility checks and late
   closure remain exact.
2. **Current line facts are witness data.** `DerivedFromEdit` now also carries
   `admitted_translated_lines_sha256/line_count`; `SourceRevisionWitness`
   exposes `current_line_facts`, and child/anchor/source checks bind raw **and**
   line facts. Still fixed-size O(1), no history vector/parent Arc chain/
   cumulative digest/owner handle.
3. **Positive generation guards replace zero-only restrictions.** `begin_staged`
   requires owner/pool/ticket/branch-parent generation equality, live affinity
   revision equality, branch guard source path/origin/raw/line equality,
   current owner world, key/session/run/head/request equality, and checked
   `g+1`/`H+1`. `snapshot_staged_replacement` performs the same positive check
   before and after the clone. Staged snapshots remain `StagedReplacement`;
   branches remain `EditedDescendant`; no fake SourceOpen/Original relabel.
4. **Atomic staged-set publication.** `capture_staged` now performs every
   fallible check (child provenance, continuity, source/main, capacity,
   duplicate, prefix) before publishing source/main/revision/entry together.
   A capacity error leaves `staged_len` and the cached revision unchanged.
5. **Promotion guard completion.** `promote_staged` requires the live pool
   source/revision equality, exact checked child of the staged parent,
   `to == from+1` checked, owner/seal/key/generation/head/epoch/source/main/
   world equality, current source/world/root validation; it builds the new pool
   offside, advances generation once, then performs only infallible moves.
   Refusal preserves the preexisting pool/staged set/branch and actual
   post-commit world/head.
6. **Late obligations unchanged.** The existing `install_derived_edit_guard`
   move of resources/lookups/scalar probes/bytes/hash/request counters/poison
   and the strong inherited lookup entry/symlink/canonical/inode/nlink validator
   are untouched. The new alias proof exercises them across both promotions.
   Scalar selected-field semantics and imports/full Stat remain unchanged.
7. **Ordinary/unsupported paths unchanged.** `ContinuityPolicy::Disabled`
   remains `None` with no owner/Arc/hash/walk; memory sources remain unsupported
   for staged refresh.

## 2. Actual focused verification

Executed on exact committed source `53d2ca51`, canonical target
`/var/tmp/hyperref-canonical-role-2026-11-15/target`, serial `-j1`,
`CARGO_INCREMENTAL=0`, `TMPDIR=/var/tmp`, genuine retained format, normal stack.

**49 focused tests executed / 49 passed / 0 failed**:

- `session::refresh_tests`: **29/29 passed** (`focused.log`).
- `session::retention_tests`: **20/20 passed** (`retention.log`).

The full list has **534 names / 29 refresh names** (`test-list.txt`). No full
suite, corpus, reference, format or performance campaign was run; the accepted
823/schema33 counts above are not claimed as rerun.

### 2.1 Controlled 27-page two-promotion green

`refresh_green_stages_early_branch_promotes_and_selects_next_page` on a
deterministic 27-page article with actual stable aux and real page boundaries:

- P0 original pool preamble/page10/page20/page25, exact ordinary oracle,
  commit head1/generation0.
- early1 from the original preamble: begin then **stage the DERIVED PREAMBLE
  immediately while paused**, then actual page10/20/25 (cap 4 total), exact
  prepass oracle, commit head2, promote g1. Seal, witness, prefix/cursor,
  request epoch, generation and output inodes asserted.
- late1 selects the new C1 page25, exact oracle, commit head3; the positive g1
  staging guard is entered then cancelled, so late1 remains commit-only.
- early2 from the **promoted C1 preamble**: a claimed original/g0 parent is
  refused with no staged entry; exact C1 parent begins staging; derived
  preamble + page10/20/25 (cap 4), exact prepass oracle, commit head4. A late1
  seal cannot promote this C2 set (`WrongBranchSeal`) and changes nothing.
  Promotion advances to g2 with the C2 witness and C0 anchor unchanged.
- late2 selects the **new C2 page25**, not C1/page25 or the preamble, exact
  prepass oracle, commit head5/generation2.
- Every pass checks the full named-output union/terminal/status/pages and
  original output inodes; `assert_oracle` checks the everyjob marker exactly
  once; one original file-0 `SourceOpen` is asserted at C1 and C2 staging.
- Retired g1 lease refuses before clone; old g1 id is `WrongPool`; old g0 direct
  admission is `StaleGeneration`; no durable write on refusal.
- Retained actual candidate/oracle bytes, terminals, status, selections, source
  revisions and output facts under
  `/var/tmp/lrs-refresh-p1-final-2026-11-17/controlled-g2`,
  `/pass-bytes/controlled-g2`-labelled sets, and `facts/`.

### 2.2 Third generation

`refresh_third_generation_boundedness_control` continues a tiny 3-page source
through g1, g2 and g3: each generation stages the derived preamble immediately
plus page1 (cap 2), exact prepass oracle/commit/promotion, then late3 selects
the new C3 page1 and publishes head5/generation3. Each promotion asserts the
C0 anchor unchanged, parent generation `g-1`, bounded pool length 2, seal
`H -> H+1`, and preserved output inodes. Retained under
`/var/tmp/lrs-refresh-p1-final-2026-11-17/third-generation` and
`pass-bytes/third-*`.

### 2.3 External TFM alias through both promotions

`refresh_alias_survives_two_promotions_and_refuses_at_g2_edges` acquires an
actual external TFM alias exactly once in early1 before staging, never looks it
up again, and tests three cases:

- **stable**: exact early1/late1/early2/late2 oracles; alias survives g1 and g2;
  late2 selects the new C2 page2; the cumulative ledger has exactly one alias
  lookup and the inherited late resource/read budget is present.
- **before-g2-admission**: absolute-to-relative same-canonical symlink text
  mutation refuses selection with `LateLookupIdentityChanged`; no staged entry,
  no head/generation/durable change.
- **after-g2-admission-before-commit**: mutation after admission causes
  `EditEpochChanged` containing `LateLookupIdentityChanged` before durable
  effects; no seal/promotion; head3/generation1 and staged set behaviour
  preserved (set cancelled).

The full alias matrix at every edge remains explicit P2 work.

### 2.4 Focused negatives preserved / added

Parent missing/malformed/mismatched (g0 and g1), original-claimed-at-g1,
witness anchor/current raw/current line/generation/overflow, original receipt
counts, wrong branch seal at g2, retired lease/direct snapshot, stale
generation, stale head/request/source/world/root (accepted g0 controls), staged
capacity atomicity, cancel/retry and two-coordinator generation staleness.
Accepted g0 green/real-02010/late-lookup/lifecycle controls pass; the old
g1-staging refusal assertions were mechanically replaced by the positive
parent-gated behaviour now proven above, not relabeled as historical GO.

## 3. Pins / storage / evidence

- One new final focused helper:
  `/var/tmp/lrs-refresh-p1-final-2026-11-17/helpers/lrs_vm-refresh-p1-53d2ca51`
  108704680 B, SHA-256
  `9401a0e1b525897736fbb4f0f2c36090f67639c0d3a38e3c6c66cd4a4b904802`
  (`helper-pin.json`). Prior helpers/format were not overwritten.
- Genuine format unchanged: 11326570 B, SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Free storage was 4.35GB before the final build/run and 4.22GB after; canonical
  target serial, no competing writer/duplicate target, hard stop not approached.
- 27 retained pass-byte sets include candidate/oracle bytes, terminals, status
  and published proof facts, not only digests. `facts/` in this packet contains
  the controlled/late2/third selection source, prefix, cursor, witness,
  head/request/generation facts.

## 4. Limits / P2

- Not independently reviewed and not a source GO/merge/PR. P0 remains
  UNMERGED; P1 is a candidate for root review.
- Real 2401.02010 remains a one-promotion accepted neighbor, not a
  two-promotion real control; full real control can P2.
- Full g>=1 stale head/request/source/world/root negative matrix and the full
  transitive alias before/after-each-edge matrix remain P2, as planned.
- Changed semantic aux still requires a fresh pass/Session; no settling claim.
  No global byte/RSS bound; witness is O(1), ledger/resources remain cumulative,
  pool count-bounded per coordinator.
- Full coherent DS pre-review, final native-genuine/frozen helper+list and Sol
  HIGH remain root-owned. No automatic next stage.
