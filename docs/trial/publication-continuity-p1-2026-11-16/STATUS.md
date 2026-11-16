# Publication-continuity P1 status and exact handoff

Actual UTC: P1 launch handoff read 2026-11-16T21:18Z; code/tests through
2026-11-16T22:00Z. Branch `t3/publication-continuity-p0`, same checkout.
P1 source commit **`372f504f79ba4a1edafa2f5d078ac7750747948b`**; docs commit is
this file's commit (record the child SHA from the push/log). Unmerged,
default-off WIP; no support/GO claim.

History on this feature (preserved, not rewritten):

- P0 source `6ec71a0c`, P0 docs `1880a1e8`.
- Merge `ddba332e` of accepted root trial `cef91ea3` (parent `e2a07e2f`,
  exact approved line-digest source `37581f62`/merged `427fcdd2`,
  supplied 705/0/66, plus `ROOT-P0-ASSESSMENT.md`). No manual SourceOpen copy.
- P1 source `372f504f`.

## What P1 now implements

- **Initial expected world from captured facts.** A continuity
  `Session::start` captures the bounded local baseline once and derives
  `ExpectedLocalWorld`; `initialize_world` accepts it only for
  `Uninitialized` or the identical digest. Later starts compare or refuse and
  never reseed from arbitrary disk.
- **Snapshot binding.** A continuity checkpoint `C` carries plain-data
  `ContinuitySnapshot { key, capture epoch/head, world digest, actual main
  identity }`; no owner handle enters the deep clone. Unedited snapshot
  instantiation remains explicitly refused. Snapshot capture verifies the
  actual main `SourceOpen` baseline, actual job, declared path and digest and
  validates the current disk against the derived world (main excluded).
- **Explicit latest-request/current-head admission.** `C` admission requires a
  request epoch newer than the capture epoch, reads the latest explicit request
  and current verified head/world, and mints a fresh **Bound** ticket. It does
  not reject `C` merely because its capture epoch is old. Registration is
  separate and does not advance during ticket construction. Same-byte memory
  requests remain distinct epochs.
- **Actual source binding.** Request paths are now the caller's exact absolute
  spelling, not a guessed/defaulted `.tex` or canonicalized replacement.
  Snapshot, admission and commit match the request to the actual main
  `SourceOpen` target/job/origin and, where present, declared digest to the
  actual executed/admitted bytes. Disk requests bind their actual digest at
  admission/commit; token A cannot authorize file B.
- **Derived-world runtime guard.** Current bounded local scan is compared to
  the derived world (all entries except the separately-bound main source), never
  adopted. `EditReadset.expected_world` drives `revalidate_local`, late local
  reads/lookups/metadata. Captured semantic `SourceOpen`/`Read`/`Stat`/
  `OpenInput`/`Lookup`/absence facts remain unchanged and authoritative.
- **Commit guard before the first durable write.** Owner/request/head/world/
  source/main conditions are checked in `FileLayer::commit` before any write,
  after read-only guard/preflight work. All output roles are checked against
  the main canonical path, entry path and captured/admitted inodes, including
  the original attempt before any `EditGuard` exists.
- **Verified receipts and Unknown.** Own-write receipts now prove the exact
  bounded directory **entry** delta (names, kind, inode, nlink, len, mtime;
  unexpected new/replaced entry => `ContinuityUnknown`), not metadata only.
  Receipt application uses deterministic lexical captured-root associations
  (no `fs::canonicalize`), strips the separately-bound main entry, enforces
  captured `max_entries`/`max_hashed_bytes` with checked arithmetic, and
  advances head only after exact application. Partial/failed post-verification
  marks the owner `Unknown`; no rollback or repair.
- **Narrow physical rebind.** Edited branches rebind only
  `target.inode`, `base.kind` (`Regular{nlink:1}`) and `publication_parent` for
  output entries. Buffers, positions, logical mtime, generations, aliases,
  journal and ledger remain untouched.
- **Ordinary/disabled path unchanged.** No owner, local scan, hash, receipt or
  rebind work is constructed unless continuity is enabled; ordinary and
  untracked/CLI behavior is the existing path. Incomplete continuity state
  remains `ContinuityNotReady`/typed refusal, never a positive-only shortcut.

## Focused evidence actually run

Build target only
`/var/tmp/hyperref-canonical-role-2026-11-15/target`, `CARGO_INCREMENTAL=0
-j1 TMPDIR=/var/tmp`; headroom checked, no cleanup or duplicate target. Free
after final runs/copy: `2849271808 B` (~2.65 GiB), above the 1.5 GiB stop.

P1 continuity suite (16/16 passed, 11.75 s), raw stdout packaged at
[evidence/focused-stdout.txt](evidence/focused-stdout.txt):

```
cargo test -p lrs-vm --lib session::continuity_tests -j1 -- --test-threads=1
test result: ok. 16 passed; 0 failed; 0 ignored; 411 filtered out; 11.75s
```

Includes `continuity_one_checkpoint_p0_p1_p2_smoke` (same immutable `C`,
explicit requests, P0/P1/P2 heads 0→1→2→3, same directory, no reset/delete/
timestamp rewrite; PDF/log inode continuity across P1/P2), memory-source
P0→P1, pre/post-admission same-size/inode PDF tamper refusals, main-output
alias refusal, stale request/head, scope/overflow, directory-entry/cap and
partial/post-verification negatives.

Final focused neighbours, all on this source (raw logs under
`/var/tmp/lrs-publication-continuity-p1-2026-11-16/evidence/`; edit-admission
also packaged here):

- `session::edit_admission_tests`: **37/37** (99.70 s)
- `session::tests`: **40/40** (42.08 s)
- `session::snapshot_tests`: **7/7** (14.93 s)
- `session::progressive_pause_tests`: **6/6** (5.80 s)
- `session::page_threshold_tests`: **6/6** (7.98 s)
- `session::observation_tests`: **17/17** (0.77 s)

Supplied full native **705/0/66 was not rerun**; no full suite, corpus,
format, performance or timing campaign. Frozen real focused libtest helper,
built from source `372f504f`:

```
/var/tmp/lrs-publication-continuity-p1-2026-11-16/helpers/lrs_vm-libtest-continuity-p1
size 103701504 B
sha256 132746288ccc2df06ca8417bf9132effa3db9c75d87dd9caecb238f548139370
--list: 427 tests; the 16 continuity names are present (not a 0-test binary)
```

Full list: [evidence/test-list.txt](evidence/test-list.txt).

## Known limits / honest evidence caveats

- The P0→P1→P2 smoke uses a minimal `\nofiles` two-page article because the
  ordinary LaTeX aux is captured as a `Stat` with an old mtime; P0 legitimately
  rewrites aux and changes that mtime, so strict captured-metadata validation
  refuses old `C`. That is the required fail-closed behavior, not a waived
  fact. The full proof must pick an honestly stable fixture (or require a
  fresh pass/`C2`), not add a receipt/path mtime waiver.
- The smoke proves head/inode/output transitions but does **not** yet compare
  each pass to independent real prepass oracles, terminal equality, exact
  named-output/PDF bytes, or a retained real article. No repeated-publication
  or public support claim follows.
- Unedited snapshot instantiation under continuity remains refused; one
  checkpoint and one document/job only. No selector/pool/VFS/daemon/COW/
  settling/API/editor work.
- A typed scope-change refusal remains `ScopeChanged` with state unchanged,
  not sticky `Unknown`; this is documented and tested. Checked overflow stays
  sticky `Unknown`.

## Remaining before any review/support claim

1. Full decisive C→P0→E1→E2 matrix with independently copied real prepass
   oracles in separate contexts, exact artifact/terminal equality,
   same-directory/no-reset/inode evidence, and honest stable-input fixture (or
   explicit old-C refusal + fresh `C2`).
2. Semantic negatives: changed aux/read/stat/lookup absence and metadata,
   source path/job/digest mismatch/alias, stale request/head at commit,
   partial/failed continuity commit => `Unknown`, and ordinary/disabled path.
3. A retained real-article control; focused continuity helper/list and raw
   logs refreshed for the coherent packet.
4. One independent DS pre-review, final full native suite/genuine proofs, then
   root Sol HIGH. No intermediate GO/merge/support claim.

No manager/PLAN edits, main/trial/sibling pushes, history rewrite or PR were
made. Same branch/feature continues at 04:00 (bounded, STOP 05:45) if needed;
10:00 integration/proofs as fits. Total architecture estimate remains 11–12 h.
