# Independent pre-review — repeated-refresh P0+P1+P2 (READ-ONLY)

Reviewer: independent review sub-agent. Review start 2026-11-17T23:06Z.
Review basis: actual owner checkout only, read-only. I did not edit, build,
commit, push, merge, clean, or create a worktree.

## Verdict

**PRE-GO (source); HOLD (P2 packet archive finalization).**

- **PRE-GO for the production feature** — I found no production source/test
  blocker in the P0+P1 implementation or the P2 tests, and the supplied evidence
  reproduces independently.
- **HOLD on the P2 final evidence packet** — the fresh `git archive` manifest
  validation fails for one ignored file (`verify-p2.log`), and the owner docs
  tar is a pre-addendum archive that lacks `POST-PUSH.txt`. These are
  evidence-packaging defects, not production defects. Root should repair them
  before treating the P2 packet manifest/archive as verified.

This is not a final source GO. Final native/genuine execution, frozen-helper/list
sign-off, root Sol HIGH, and the packaging repair remain root-owned.

## Review identity (verified, not assumed)

| Item | Verified value |
|---|---|
| Owner checkout | `/home/philip/.t3/worktrees/latex-rs/t3-88632aea-d4049e290b24aeda` |
| Branch / HEAD | `t3/bounded-g0-refresh-witness` / `3fdb998c86ce53ab0f7c32d870f2c7e2c5257ad9` |
| Candidate source/tests | `41cc4554d22dbd793dc1fecab4f939ceb37da9df` |
| Candidate docs | `3fdb998c86ce53ab0f7c32d870f2c7e2c5257ad9` |
| Candidate crates tree | `475c6a7c95fa465717e14f961f71ddf933defe3e` |
| Accepted base source | `fc4cfa5730a540d51a5e044aef74f7b57255d323` |
| Accepted base crates tree | `34e9563d1e1cfae064061d9ffe2638d34ce18989` |
| Remotes | both `local-origin` and `origin` at `3fdb998c` |
| Worktree | clean; only ignored `verify-p2.log` present |
| P2 source change | tests-only: `refresh_tests.rs` `+687/−18` vs P1; no production file in `53d2ca51..41cc4554` |
| Overall crates diff | 5 files, `+2706/−126` (`edit.rs`, `mod.rs`, `refresh_tests.rs`, `retention.rs`, `snapshot.rs`) |

P0/P1/P2 source commits are `860e4778` / `53d2ca51` / `41cc4554`; root plan
merges `e0cba043` and `0523422d` are plan/docs only. The P2 `41cc4554` tree has
the exact `source-head.txt` pin and the `session-source` tarball blobs match
`41cc4554` for all 16 included session sources.

## What I independently ran

Frozen helper, no compilation:

```sh
env -u RUST_MIN_STACK \
  LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt \
  LRS_SNAPSHOT_PROOF=1 LRS_REQUIRE_REAL_ARTICLE=1 \
  LRS_REFRESH_EVIDENCE_ROOT=/var/tmp/review-repeated-refresh-pre-3fdb998c/evidence \
  TMPDIR=/var/tmp \
  /var/tmp/lrs-refresh-p2-final5-2026-11-17/helpers/lrs_vm-refresh-p2-41cc4554 \
  session::refresh_tests session::retention_tests \
  refresh_closure_tests field_sensitive_scalar raw_digest_and_range_reads \
  enabled_size_and_date_seams_keep_full_stat_unchanged \
  field_sensitive_pdf_import_identity_keeps_full_stat \
  field_sensitive_size_and_date_probes_record_actual_scalar_results \
  --test-threads=1
```

Result: **68 passed / 0 failed** (35 refresh + 20 retention + 13 preservation),
171.36 s. The real 02010 control executed, not skipped; it produced
`real-02010-g2/` and `real-02010/` evidence with the real fixture source hash
`8ecf590f...4375` (fixture `/home/philip/.cache/latex-rs-perf-fontfor-2026-11-14/
verification/runs/arxiv-2401.02010/candidate/main.tex`).

Independent verifier on the **new** evidence root:

```sh
python3 docs/trial/REPEATED-REFRESH-P2-MATRIX-2026-11-17/verify_p2_evidence.py \
  /var/tmp/review-repeated-refresh-pre-3fdb998c/evidence
# PASS: 909 actual evidence checks; 48 pass sets
```

The same verifier also passes on the supplied owner evidence root
`/var/tmp/lrs-refresh-p2-final5-2026-11-17`.

Independent fact checks beyond the verifier:

- 48 pass-set labels; 144 candidate/oracle artifact pairs compared directly,
  0 mismatches; 0 terminal mismatches; 48/48 status.txt pairs equal.
- 432 files under `pass-bytes/` are byte-identical to the owner's supplied
  evidence root (same paths, same SHA-256); only scratch-path/id text in
  `commit.txt`, `inodes.txt`, `alias-result.txt` differs.
- All 10 real-control aux before/after hashes are identical
  (`d34aa778...faca` on both sides of P0/early1/late1/early2/late2). The test
  records these but does not itself assert equality; this independent check
  confirms the report's "no unexpected aux change" statement.
- Each of the 8 retained selection-fact files is internally coherent: witness
  generation equals the recorded generation; admitted raw/line hashes and line
  count equal the selected source baseline; derived parent generation is
  `g-1`; epoch > capture head. Where a prior-generation selection fact exists
  (controlled-g2 and real-02010-g2), the g2 parent raw hash matches it; the
  third-generation control has only the late3 selection fact, and its test
  asserts anchor/current raw directly.
- Helper hash/size and format hash/size match the pins:
  - helper `986bb74c...94c9`, 108792672 B
  - format `a527f09a...eaea`, 11326570 B
  - list: 540 test names, 35 refresh names, 20 retention names.

The frozen helper is a pinned binary; my run proves the behavior of that exact
helper, not an independent compile from `41cc4554`. Source-archive blob
identity and the pin make the helper provenance strong, but this is not a
native source build.

## Production source review

I reviewed the complete `fc4..41cc` production diff (only `edit.rs`,
`mod.rs`, `retention.rs`, `snapshot.rs`) and the relevant accepted controls.

### Witness / provenance

- `SourceRevisionProvenance` is crate-private fixed-size data: `OriginalOpen`
  carries the actual open seq/raw/full line bank/count/xord; `DerivedFromEdit`
  carries the immutable original anchor, immediate parent generation and parent
  raw, request epoch and admitted raw/line facts. `SourceRevisionWitness` adds
  only the generation. No `Vec`, parent Arc chain, cumulative-history object,
  live owner, disk read, or serialization surface was added
  (`crates/lrs-vm/src/session/edit.rs:201-379`).
- `validate` enforces original⇒g0 and child_generation == parent_generation+1
  with checked overflow. `check_revision_child` binds parent generation/current
  raw, unchanged original anchor, exact admitted raw/line and request epoch
  (`edit.rs:381-445`).
- `revision_from_snapshot` reconstructs the parent witness from the selected
  immutable snapshot (original baseline or staged binding), not from caller
  hashes; it rechecks staged continuity head/epoch/generation, source raw/line
  and the child relation (`edit.rs:447-510`).
- Admission builds `SessionEditAdmission.parent_revision` only on the
  continuity path (`edit.rs:2885-2900`); `SessionSnapshot::instantiate_edited`
  carries it into `CompileAttempt` (`snapshot.rs:780-824`); ordinary disabled
  attempts stay `None` (`mod.rs:744,808,860`; test
  `refresh_ordinary_admission_carries_no_revision_witness`).

### Positive parentage and live-pool proof

- `begin_staged` requires owner state/key/head/request/owner-generation,
  ticket generation, pool generation and `affinity.revision` generation to
  agree; then requires exact equality of the branch admission witness with the
  live pool affinity revision, plus branch guard-source equality with the pool
  source affinity. The old `g == 0` restriction is replaced by this positive
  check, not removed (`retention.rs:430-533`).
- `capture_staged` requires the snapshot's staged binding to be the checked
  child of the set's parent, exact equality of the cached revision across all
  entries, same source/main, capacity and duplicate checks; it publishes
  `source`/`main`/`revision`/entry only after all fallible checks
  (`retention.rs:537-653`).
- `promote_staged` rechecks live affinity vs staged parent, exact `from+1`,
  the child witness against the staged source, owner/seal/key/generation/head/
  epoch/source/main/world, current source/world/root; it builds the new pool
  offside, calls `advance_generation` exactly once, then makes only infallible
  moves (`retention.rs:662-821`).
- `advance_generation` validates `Current`, exact `from`, `to == from+1`, head
  and epoch before changing generation (`continuity.rs:596-637`). A failed
  promotion therefore leaves pool/head/world actual; the post-commit head is
  never rolled back.

This is a real live-pool parent proof: a caller-supplied hash or generation
alone cannot pass `begin_staged`/`promote_staged`, and admission is pinned to
the selected snapshot's actual immutable binding. The g0 special case retains
the accepted original-receipt comparison (`edit.rs:2157-2173`); g≥1 compares
the immutable original anchor to the one physical receipt while taking current
parent raw/line facts from the checked witness (`edit.rs:2174-2198`).

### Inherited guards, resources, budgets, poison

- `install_derived_edit_guard` still moves the previous guard's late resources,
  hashed bytes, lookups, lookup bytes, scalar probes and poison into the new
  guard (`edit.rs:635-642`, `io.rs:639-644`). Nothing in the new witness path
  resets them.
- `capture_derived_edit_baseline_with_parent` rechecks actual disk bytes vs the
  guard admitted hash/len, full line bank vs `split_lines`, prefix/cursor,
  single file-0 `SourceOpen`, second-open/raw-utility/output-alias/hardlink and
  late closure (`edit.rs:2046-2332`). Staged snapshots remain
  `StagedReplacement`; branches remain `EditedDescendant`; no observation is
  appended and no `OriginalOpen` relabel exists.
- The accepted ordinary/full-admission, readset, resolver, world/root/ticket/
  request/head/main/alias/TCX/clock/seal/verified-receipt paths are not replaced
  by this diff.

### G0/P0/P1/P2 discipline

- P2 is tests-only; the production diff is P0+P1. No public/API/editor/schema/
  capsule/cadence/COW/fork change; the new items are `pub(crate)`.
- The controlled 27-page two-promotion test, real 02010 two-promotion test,
  third-generation test and alias matrix all stage the **derived preamble
  immediately while paused**, then actual page10/20/25 (cap 4) or tiny page1
  (cap 2); no reset/delete/mtime repair or extra production clean pass.
- Real 02010: early1 line 178 classical→classic01, late1 line 1520
  variety→varie01, early2 line 178 classic01→classic02 from the promoted C1
  preamble, late2 line 1520 varie01→varie02 selects the new C2 page25; exact
  ordinary prepass oracles and output inodes are asserted/retained.
- Third generation proves g3 with bounded pool length 2, parent generation g-1,
  original anchor unchanged and head 5/generation 3.
- Alias matrix covers stable, before early2 admission, after early2 admission,
  after g2 promotion before late2 admission, after late2 admission before
  commit, resource changed after g2, and resource changed after late2
  admission; each required refusal is asserted with no head/generation/durable
  (record_files) change, and the stable case preserves the inherited alias and
  exactly one ledger lookup.

## Evidence findings (not production defects)

### E1 (Medium, evidence integrity): manifest names an ignored log absent from `3fdb998c`

The committed P2 packet manifest names `verify-p2.log`, but that file is
ignored by `.gitignore:10 (*.log)` and is absent from `3fdb998c`.

Reproduction (read-only; my extraction was outside the owner tree):

```sh
git archive 3fdb998c docs/trial/REPEATED-REFRESH-P2-MATRIX-2026-11-17 \
  | tar -x -C /var/tmp/review-repeated-refresh-pre-3fdb998c/archive-check
cd /var/tmp/review-repeated-refresh-pre-3fdb998c/archive-check/docs/trial/REPEATED-REFRESH-P2-MATRIX-2026-11-17
sha256sum -c MANIFEST.sha256
# ./verify-p2.log: FAILED open or read
# sha256sum: WARNING: 1 listed file could not be read
```

Fact:

- The git archive contains 19 of the 20 final manifest-named files; all present
  entries verify, including `POST-PUSH.txt`. Only `verify-p2.log` is missing.
- In the packed worktree, all 20 entries verify, because the ignored file still
  exists on disk. `git cat-file -e 3fdb998c:.../verify-p2.log` is absent.
- Root's retained failure directory `/var/tmp/lrs-repeat-p2-root-archive-wmfmqbjj`
  shows the same failure; I did not treat that manifest as root-verified.
- The owner's external packet archive
  `/var/tmp/lrs-refresh-p2-final5-2026-11-17/archive/p2-docs-packet-41cc4554.tar.zst`
  (SHA-256 `491e9d2d...9672`, matching `POST-PUSH.txt`) has its own 19-entry
  manifest fully OK, including `verify-p2.log`, but it **does not contain
  `POST-PUSH.txt`** or its final 20th manifest line. It is the pre-addendum
  packet snapshot. Therefore no single fresh archive is the complete final
  packet: git `3fdb998c` has `POST-PUSH.txt` but lacks `verify-p2.log`; the
  owner tar has `verify-p2.log` but lacks `POST-PUSH.txt`; only the working
  tree has both, with `verify-p2.log` ignored.
- Root cause is visible in `COMMANDS.sh:24`: the verifier is run without a
  redirect to `verify-p2.log`; the one-line log was generated separately, then
  listed in the manifest after it was already ignored. Root should force-add the
  log (or record the result in a tracked non-ignored file and update the
  manifest), regenerate the final packet archive including `POST-PUSH.txt`, and
  run `sha256sum -c` on that final archive.
- P0/P1 packets are complete: their manifests have no missing non-manifest
  entries other than the manifest itself. This is a P2 packet issue only.

### E2 (Low, evidence strength): verifier coverage is narrower than "909 checks" sounds

The independent verifier passed on both the supplied and my fresh evidence, and
it is useful, but it is an evidence checker, not a code/VM GO:

- `verify_p2_evidence.py:56` checks only that `status.txt` exists. It does not
  compare the candidate/oracle status pair; the real test's `assert_oracle`
  does compare status/pages. I independently found 48/48 retained status pairs
  equal.
- `verify_p2_evidence.py:175-181` checks aux fact *presence* per phase, not
  before==after. I independently confirmed all 10 hashes are identical.
- `verify_p2_evidence.py:154-173` checks refusal category/head/generation text
  and the count of published `*-durable` directories, not a pre/post file
  inventory. The no-effect claims are actual test assertions (`record_files`
  equality plus head/generation checks), not standalone verifier proofs.
- `verify_p2_evidence.py:151-152` accepts a source digest matching any
  `main.tex` under the proof directory; it does not itself prove which
  generation/parent source was selected. My selection-fact consistency check
  closes part of that gap.
- Published `commit.txt`/`inodes.txt` are retained but not independently
  verified; `verify_p2_evidence.py:95-120` checks candidate/oracle artifact
  bytes and terminal bytes, which are the strong parts.
- The pass bytes are deterministic and byte-identical to my independent run,
  including all 144 candidate/oracle pairs, so the 909 check count is not
  masking a byte-level divergence.

### E3 (Low, coverage): some P2 matrix edges are mapped, not newly exercised at g≥1

The P2 report is honest that these are mapped to existing g0/P1 controls, but
the following are coverage gaps rather than independent g≥1 proofs:

- No new g≥1 test for a changed **scalar** late probe across promotions with a
  legal same-result neighbor. The selected-field tests pass in
  `preservation.log`, and `inherit_late_obligations` moves scalar probes, but
  there is no g2 scalar mutation/refusal artifact.
- No new g≥1 test for inherited **poison/overflow**, capacity/duplicate,
  cancel/retry, or two-coordinator promotion; these map to the g0 lifecycle
  test, the 20 retention tests and code inspection. The P1 capacity assertion
  is g0. This leaves the proof-plan items `negative_repeated_poison`,
  `negative_repeated_budget`, `negative_repeated_second_coordinator`,
  `negative_repeated_cancel_retry`, `negative_repeated_double_promote` and the
  g1 capacity case without a dedicated new-generation test
  (`PROOF-PLAN.md:237-251`). `inherit_late_obligations`
  moves poison/budgets and the g1 guard tests cover stale generation, but I did
  not find a new g1/g2 poison or inherited-lookup-overflow test.
- The proof plan's alias section also asks for an equivalent leaf/ancestor
  spelling mutation in addition to absolute→relative symlink text; the P2 alias
  matrix exercises the absolute→relative same-canonical mutation (plus resource
  byte changes), not a separate ancestor/leaf spelling variant.
- The new g1 stale-head/request/source/world/root tests exercise **promotion**
  refusal; begin/capture stale states are covered by accepted g0 controls and
  code, not new g1 tests.
- The g1 negative tests do not call `retain_refresh_proof`; they pass/fail in
  `focused.log` but do not leave retained negative artifacts. The real/alias/
  third/controlled positives do retain pass bytes/facts.
- The real two-promotion test retains the late2 commit seal in `commit.txt` but
  does not assert its fields directly (the controlled-g2 and third-generation
  tests do assert seal fields). Aux stability is recorded, not asserted, as
  noted above.
- The alias stable case's budget check is `late_resources.len() >=
  alias_budget.0 && late_hashed_bytes >= alias_budget.1`
  (`refresh_tests.rs:3294-3298`), not exact counter equality. The code's
  `inherit_late_obligations` move supports non-reset; the assertion alone could
  not distinguish a reset-and-refill.

### O1 (Info): poison/one-receipt checks occur at capture, after one deep clone

`begin_staged` checks parent/witness/source/owner/ticket/pool but not
`guard.poisoned`, ledger one-receipt/overflow, actual disk bytes/prefix.
`capture_staged` calls `snapshot_staged_replacement`, which deep-clones the VM
before `capture_derived_edit_baseline_with_parent` checks poison and closure
(`snapshot.rs:558-642`, `edit.rs:2058-2107`). This has no durable or owner
effect, and the staged set remains empty on refusal; it is only a
fail-before-clone/early-refusal ordering preference from the P1 plan. Not a
production defect in my assessment.

## Objections / required repairs

1. **Required evidence repair (E1):** do not treat the P2 committed packet
   manifest as verified until `verify-p2.log` is tracked (or removed from the
   manifest and its result recorded in a tracked file), the final packet archive
   includes both `verify-p2.log` and `POST-PUSH.txt`, and a fresh archive passes
   `sha256sum -c MANIFEST.sha256`. Keep the existing external tar.zst pins; they
   are valid for their own pre-addendum 19-entry snapshot but are not the final
   packet.
2. **No production source repair requested.** I found no semantic or
   false-refusal defect in the reviewed P0/P1 production paths and no P2 test
   change that weakens production behavior (P2 is tests-only).
3. Optional hardening (not blockers): assert aux before==after in the real
   test; make the standalone verifier compare status pairs and fail on aux
   mismatch; add a g≥1 scalar/poison/capacity/two-coordinator focused matrix;
   consider checking poison/one-receipt at begin or before the capture clone;
   strengthen the alias budget assertion to exact retained counters if the
   contract intends exact equality.

## Limits

- I reviewed the complete production diff and the key P2 matrix tests, but did
  not line-by-line re-review every one of the 2,025 changed test lines or redo
  root's 135 P1 retained checks across 27 sets.
- I did not build from source, run the full suite, corpus, reference, format or
  performance campaign, and did not rerun the accepted 823/0/66/schema33. The
  independent run used the pinned frozen helper; source-archive blobs match
  `41cc4554`, but this is not a fresh native build.
- The negative no-effect claims are strongly asserted by the tests but are not
  independently witnessed by a retained pre/post filesystem inventory; the
  retained negative directories mainly prove refusal text, head/generation and
  published-pass counts.
- The supplied owner evidence root was read only and not overwritten. My
  independent evidence is under `/var/tmp/review-repeated-refresh-pre-3fdb998c/
  evidence` (48 pass sets, ~57 MiB); owner source, history, proofs, helpers,
  formats and old runs were preserved. Storage was ~3.45 GiB free at review end;
  no build or cleanup was performed.
- No merge, PR, push, source edit, docs edit, schema change, Arena, child agent,
  corpus/reference run, or final source GO is claimed or performed here.

## Bottom line

The repeated-refresh production feature is coherent under the requested
invariants: fixed-size original-anchor + immediate-parent witness, checked
reconstruction from immutable snapshots, live-pool parent equality, atomic
staged metadata, one offside generation advance with infallible moves,
inherited guard/resource/poison preservation, ordinary `None` fast path, and
bounded g0→g1→g2→g3 behavior. The real 02010 control, controlled green, alias
transitive matrix and third generation all pass independently through the
pinned helper, and the P2 evidence bytes reproduce exactly.

The only review objection that should gate packet acceptance is P2 final-packet
archive completeness: the git archive omits the ignored `verify-p2.log`, while
the owner docs tar predates and omits `POST-PUSH.txt`. Root can repair both
packaging omissions without source changes. Coverage gaps listed above are
improvements, not observed defects.
