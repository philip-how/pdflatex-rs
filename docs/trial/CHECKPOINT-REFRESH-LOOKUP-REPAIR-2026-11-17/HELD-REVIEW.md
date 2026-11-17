# Final independent correctness review: HOLD

Actual UTC start: **2026-11-17 19:23:29 UTC**. First actions were actual UTC and the compact root MANAGER-NOTES.md, followed by both authoritative root refresh plans. Final report: **2026-11-17 19:29:29 UTC**. This is one read-only final review of the private feature, not a merge or source edit. Root owns repairs.

**Scoped verdict: HOLD. One material inherited-lookup-provenance regression remains.** The successful controlled and real-paper proofs are valid; the finding concerns a state transition outside those successful cases. No output-corruption, hostile-caller, race-free or authentication claim is made.

## Exact candidate and review scope

- Candidate: `/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8`, branch `t3/checkpoint-refresh-design`.
- Docs HEAD and both locally recorded remote refs: `332b66e8ebf8d40abc374d63630fbfa738611187`.
- Final source: `fdfc0610bbddaa858aa062fa01e8e5e04f36d930`; crates tree `99a0d184a93f98adbf31b7e621a751fdabdf41a9`.
- Entire accepted `18e582204eb3560b441f59fd089b689de14fdae8..fdfc0610` source diff reviewed: **8 files, +2996/-46**, including tests, host seam, continuity, edit, IO, session, retention and snapshots. Separately reviewed root `1d6e9b55..fdfc0610`: **3 source files, +573/-85**, plus the supplied root-delta patch and dispositions. Prepared checkout was not mistaken for the candidate.
- Worktree clean; protected source/config tail `fdfc0610..HEAD` empty. No fetch or remote mutation. P0/P1 ancestry retained; no feature merge or source GO.
- Read final REPORT, ROOT-REPAIRS, complete PRE-REVIEW, root-delta.patch, helper pin, proof checker and commands. Final packet and supplied fresh archive each independently verified **135/135** manifest entries. Old reports remain historical.

## F1 — inherited late lookup loses exact entry/symlink validation after refresh

**Material / medium priority; blocks the stated no-lost-guard-dependency contract.** Static end-to-end source finding, with an executed production-validator probe confirming the crucial behavioral difference. A complete staged-promotion symlink mutation scenario was not executed; that composition follows the source paths below.

Before refresh, a late lookup is validated by [EditGuard::revalidate](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:736), which invokes [validate_late_lookup](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:1358). After canonical resolution/origin checks, that validator additionally requires the **same selected entry path, same symlink text, and target physical identity** at [lines 1381 onward](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:1381). The exact receipt can therefore represent a dependency stronger than canonical target plus bytes.

Staged closure does match the exact lookup receipt to the ledger at [late_receipts_match](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:2200), but matching stored facts is insufficient to preserve their validation semantics. On the next promoted-snapshot edit:

1. [build_readset](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:2627) copies ledger observations.
2. [derive](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:2665) installs a new EditGuard via `EditGuard::new`; its inherited late-lookup list is empty at [line 321](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:321). The cloned old guard is replaced.
3. The inherited ledger Lookup is replayed at [line 1078](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:1078) through [validate_lookup_observation](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:1319). That function checks resolved canonical target and origin only, and returns success at line 1355. It does **not** compare captured entry path or symlink text, or invoke `validate_external_identity` for the Lookup.
4. Resource read replay independently checks bytes and canonical target inode/nlink; [validate_external_identity](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/edit.rs:1248) does not restore entry/symlink checks. Local-world validation covers cwd/output roots ([IO capture](/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8/crates/lrs-vm/src/session/io.rs:588)), so an external font alias outside those roots is not rescued by the publication world.

### Concrete reproduction

Use a stable external TFM alias outside the document/output roots, e.g. `external/second/review.tfm -> /absolute/external/a.tfm`, with a valid TFM read during the admitted early edited branch before a staged page capture. Let the exact branch commit and promote normally. Then change only the alias text to `../a.tfm`, preserving the resolved canonical file, bytes, file inode/nlink, resolver origin/config/database, main source and document world. Make a compatible unread main edit and register its request.

Expected under the existing late-lookup contract: inherited lookup provenance refuses with `LateLookupIdentityChanged` before publication. Actual source path after promotion: the old lookup list is discarded, ledger replay accepts the unchanged canonical target/origin, resource replay accepts the unchanged canonical file, and no inherited entry/symlink check remains. If the suffix never looks up that cached font again, there is no new late receipt to restore the old check. Even a new lookup records the new alias rather than revalidating the inherited old alias.

The same loss can affect a changed selected spelling/search entry that resolves to the same canonical resource with the same origin. This finding does not rely on fabricated receipts, forged fields, a main-source exemption, scalar inode semantics, or files inside a root whose world check would already refuse.

### Executed independent probe

[lookup-probe.gdb](/var/tmp/review-refresh-final-332b66e8/lookup-probe.gdb) runs the frozen final helper's existing `edit_review_late_font_lookup_revalidates_request_and_alias_identity` control under GDB. At the first stable case's production `validate_late_lookup`, it changes **only that newly created inferior's scratch symlink** from its absolute target text to `../a.tfm` and preserves the same canonical target. No repository or retained proof/helper/format was changed.

[lookup-probe.log](/var/tmp/review-refresh-final-332b66e8/lookup-probe.log) records this sequence:

```
PROBE same canonical target; changed link text: .../external-search/a.tfm -> ../a.tfm
PROBE ledger lookup validator reached Ok return at edit.rs:1355
PROBE late lookup validator reached LateLookupIdentityChanged at edit.rs:1386
```

The backtrace confirms `validate_late_lookup -> EditGuard::revalidate -> FileLayer::commit`. GDB intentionally exits at the refusal branch; this is **one bounded semantic probe**, not a completed extra passing/failing test. The 34-control unmodified run separately passes this control normally.

Root repair direction: preserve the inherited late-lookup validation obligations when building a promoted admission/new guard, or replay the relevant ledger Lookup receipts with equivalent exact provenance checks. Add an external same-canonical alias mutation negative across actual promotion and a stable-alias legal neighbor. Preserve accepted scalar selected-field semantics; this finding does not ask for scalar inode/nlink binding.

## Other reviewed invariants

No additional material finding was identified in the checked disk/original-parent g0→g1 slice:

- Derived capture preserves the original physical SourceOpen, validates the actual ticket/source/job and parent raw/xord/line facts, compares the entire current translated bank, and captures raw prefix/cursor/pending-token state. The final F1/F2 pre-review repairs are present before clone/provenance recording.
- Resource closure uses exact target/hash/external phase or disk SourceOpen; scalar closure uses value, phase, canonical/entry/symlink provenance without scalar inode/nlink overcapture. Missing/unread/poison/overflow remains refused. The finding above is specifically about replay after exact closure.
- Exact branch token and private verified-commit witness gate the seal; promotion checks owner/key/branch/request/generation/H→H+1/source/main/current world and current physical source/root. Offside entry construction precedes the one checked generation advance and pool swap; ordinary validation failures preserve old pool/staged state and postcommit head.
- One staged set/capacity per coordinator is enforced; transient clones, caller leases and extra coordinators are excluded from global memory claims. Retired admission/lease generation is checked before instantiate clone; old IDs are pool-bound. Normal retain still rejects descendants. No ordinary disabled owner/branch/generation coordinator allocation/walk/hash was introduced.
- Controlled and real02010 proofs independently reproduce actual page25/g1 selection and exact ordinary-oracle publication, with everyjob once, controlled prefix once, matching terminal/status/full output union and write-through inodes. These are genuine successful proofs, not fixture skips.

## Supplied versus independent verification

| Evidence | Supplied final candidate | This review independently executed/checked |
|---|---:|---:|
| Full native suite | 822 passed / 0 failed / 66 ignored, 25 sections | Parsed/reconciled raw log; **not rerun** |
| Refresh tests | 26 / 0 / 0 | **26 unique / 0 / 0**, 52.64s |
| Affected existing controls | Prior owner/root logs retained | **34 unique / 0 / 0** |
| Total completed helper tests in this review | — | **60 unique / 0 failed / 0 ignored** |
| Bounded GDB semantic probe | — | **1**, validator discrepancy demonstrated; intentionally stopped before test completion |
| Fresh exported six-pass proofs | Supplied proofs | **45 checks / 0 failures** on fresh own output |
| Supplied six-pass proof checker | 45 / 0 | **45 / 0**, supplied packet rechecked |
| Fresh vs supplied exact artifacts/terminal/status | — | **30 comparisons / 0 mismatches** |
| Final packet/archive manifest | 135 entries | **135/135 each** |

Historical DS **39 unique / 0** belongs to source1d6/docs5a56 and is not counted as this review or final coverage. Test counts are separate from proof checks, manifest entries and comparisons.

Helper independently hashed: **108149936 bytes**, SHA256 `100cc358bd716d5330e2a32c66d6de455221ffe31362699a4a7d513837fb4e90`. Inspected actual `--list` before filters: **528 names**, **26 refresh** (3 closure + 23 session). Genuine format independently hashed: **11326570 bytes**, SHA256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

Environment: LRS_SESSION_FORMAT and LRS_CHECKPOINT_FORMAT set to the pinned format; LRS_SNAPSHOT_PROOF=1; LRS_REQUIRE_REAL_ARTICLE=1; RUST_MIN_STACK unset; --test-threads=1. Fresh export was the previously nonexistent `/var/tmp/review-refresh-final-332b66e8/evidence-independent`. Logs contain no skip messages; real fixture presence and full real exports establish execution of that early-return branch's positive path. Logs and exact selected names: [refresh.log](/var/tmp/review-refresh-final-332b66e8/refresh.log), [controls.log](/var/tmp/review-refresh-final-332b66e8/controls.log), [refresh names](/var/tmp/review-refresh-final-332b66e8/refresh-names.txt), [control names](/var/tmp/review-refresh-final-332b66e8/control-names.txt).

No children/models/Arena, build, checkout setup, source edit, format operation, full suite, corpus/reference/performance campaign, cleanup, commit, push or PR. Own evidence/report files and newly created test scratch only were written. Existing source/history/helpers/formats/proofs preserved; free space stayed about **4.59 GB**, above the 1.5GiB floor. Accepted18e/796/schema33 and unrelated gates remain unchanged. HOLD is scoped to closing F1 before root considers this unmerged feature complete.
