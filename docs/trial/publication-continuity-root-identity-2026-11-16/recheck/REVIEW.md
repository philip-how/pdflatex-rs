# Focused independent R1 physical root-lineage recheck

**GO for exact candidate `9ac3de7ab797e9d22c15312ee8e45efdddcbf0f2`, within the existing private publication-continuity contract. R1 is closed. No new material affected-invariant finding.**

Source `a5450f4276abb621b7fbbd1580b9aada48d1e812`; crates tree `be17fb8e97b76474e91de00c576677d1ab82f4c1`. HEAD and tree independently matched; source-to-candidate crates tail is empty. This is the requested focused follow-up to the whole-feature HIGH HOLD, not a fresh broad review. The prior report was read in full, including F1/F4 acceptance, R1 reproduction and limitations. Actual UTC start: 2026-11-16 23:34:20; compact MANAGER-NOTES read immediately afterward. Native Codex / Sol HIGH, no child/model work.

The feature remains unmerged in this review checkout. Accepted trial remains `37581f62` / 705 passed, 0 failed, 66 ignored until the manager performs its separately authorized post-GO action. I made no merge, PR or push.

## R1 closure and affected invariant assessment

Reviewed the complete source delta `2b4cfd3f..a5450f42` and affected capture, clone, initialization, admission, runtime-observation, rebind, commit, receipt and head-transition callers.

- `observation.rs:404–550`: bounded capture establishes canonical, sorted/deduplicated non-overlapping roots; captures each retained root's path/dev/ino before walking its children. An unavailable/non-directory canonical root makes the baseline unavailable. Root metadata identity capture occurs only in an enabled observation capture; ordinary default-off sessions still capture nothing. Existing canonicalization precedes identity capture: the identity refers to the retained canonical root, not a caller's alternate spelling.
- `continuity.rs:1241–1278`: world construction is pure from captured data. It requires exact root identity count/path/order coverage, copies the identities, and hashes paths/dev/ino into the world binding. It performs no live establishment/re-establishment. Plain baseline/ledger/world cloning retains the vector; the Session owner remains outside the VM. `initialize_world` accepts an existing world only for the same digest, so a later start cannot silently reseed a replacement root.
- `continuity.rs:1285–1313,1418`: `validate_current` first compares current root type/dev/ino to captured facts; unchanged descendants cannot hide replacement. Admission reaches this through readset validation; snapshot capture and commit also use it. Scans are compared and discarded. Root len/mtime are not newly asserted facts. Existing descendant metadata and semantic Stat/read/lookup/aux/absence checks remain intact; neither this delta nor the callers waive them. In particular, `edit.rs` still compares observed Stat len/mtime/inode/nlink and reports ExternalMetadataChanged. The existing Stat-only, ordinary-aux and captured-absence negative controls passed.
- `io.rs:482–555`: rebind independently checks roots at entry. Existing outputs now get publication_parent from the established root identity or a captured non-symlink nested directory entry. It no longer adopts live parent metadata. Nested directory identity comes from the retained world, whose inode cannot be replaced by an own directory-metadata delta. Still-absent outputs retain their original parent precondition. Only inode/base.kind/publication_parent are rebound; source origin/semantic facts, buffers and read guards are unchanged.
- Commit still revalidates the edit epoch and all publication preconditions before any durable write; it checks current world/root plus ticket/request/head/main and publication coverage. The root branch in coverage now validates established identities. For nested paths, current-world validation and the existing parent preflight protect the captured parent identity. Source alias and uncovered/symlink-parent negatives passed again.
- Receipt application clones the prior world, applies only verified file/directory changes, recomputes the digest using the same root identities, then advances head. No root assignment from postscan or receipt metadata exists. Nested len/mtime changes remain justified by exact directory deltas and unchanged inode. Root len/mtime were absent from the old root facts; leaving them absent is not a waiver of an old semantic observation. Prewrite refusal leaves Current/head/request unchanged; postwrite failure/Unknown behavior is unchanged.

No schema, capsule, public API, editor, format or performance change was found in this source delta.

## Independent executions

All runs used the frozen executable, TinyTeX PATH, review-only unique TMPDIR, TZ=UTC, SOURCE_DATE_EPOCH=946684800, FORCE_SOURCE_DATE=1, LRS_SNAPSHOT_PROOF=1 and serial libtest execution. Exact commands are retained in `COMMANDS.sh`; no build occurred.

1. `session::continuity_tests::`: **33 passed / 0 failed**, 43.42 s (`focused.log`). This includes the new root regression, all earlier coverage/alias controls, normal aux refusal/recovery, Stat mtime refusal, captured absence, real02010 (executed, no skip), and the actual no-reset positive.
2. Selected baseline/observation/parent neighbors: **21 passed / 0 failed**, 2.52 s (`neighbours.log`): all 17 `session::observation_tests::`, one bounded-baseline unit test, new-local-file admission refusal and both ordinary replaced/retargeted-parent refusal tests.

**54 unmodified focused tests passed, no failures.** These are independent executions, not a rerun of the supplied full suite.

### Original stopped-executable recipes, held versus repaired

Adapted the original `root-replacement.gdb` and `post-admission-root.gdb` to this review's unique scratch paths. Function breakpoints bind in the NEW helper. The inferior is stopped while the reviewer renames run to run-old-root, creates a new run directory, and moves all children back. Every child inode/size/nanosecond-mtime/hash is asserted identical; no copies, touches, source edits, memory/register/return/assertion changes or output normalization occur.

| Stage | Held helper, rerun here | New helper |
| --- | --- | --- |
| Before E1 admission | Accepts replacement; complete positive test passes | ReadsetChanged / LocalBaselineChanged / root identity changed |
| After admission, at rebind entry | Accepts replacement; complete positive test passes | SnapshotError::Unsupported / stale publication world / root identity changed |
| After E1 execution, before E1 commit | Not needed for old counterexample | CommitError::EditEpochChanged / LocalBaselineChanged / root identity changed |

The first two held controls independently reproduced the original defect again (`held-control/*.log/json`). On NEW, original-probe root inodes changed 11321781→11452871 and 11452873→11582187; the third-stage probe changed 11846083→11967294. In every NEW experiment the complete child inventory after process exit equals the inventory immediately after the swap. No subsequent publication or repair occurred.

Additional read-only panic-boundary inspections repeated the first two NEW stages and inspected the third. Typed owner data shows **head 1, request epoch 2, PublicationOwnerState::Current**. Preservation of the original captured root identity across receipts is established by the source review; the raw Vec dump is not claimed as a decoded root-tuple inspection. The inspector reads typed DWARF data and never calls an inferior function or alters its memory. `owner-probe.log`, `post-owner-probe.log` and `before-commit-root.log` retain these reads. `head-probe.log` is an earlier inspection that printed only the Rc pointer; it supplies no independent counter assertion. `probe-assessment.json` records all six NEW perturbed executions and the two held controls.

The NEW positive harnesses intentionally panic at their success `expect` after correct refusal (inferior exit 101). These are successful negative experiments, **not unmodified-regression failures or extra passing tests**. GDB itself exits 0; the report uses typed refusal, actual inferior exit, owner state and final inventories, not the debugger exit as a correctness oracle. The unmodified new regression separately passes all before-admission/before-rebind/before-commit cases, asserting unchanged complete file inventory, head 1/request 2 and no Unknown.

### No-reset positive remains honest and green

The unmodified independent-oracle test ran one immutable C through actual P0→E1→E2 without reset/deletion/timestamp repair/prefix replay. I additionally compared retained candidate/oracle artifact bytes, names, terminal bytes and summary fields for all three passes (`positive-proof-assessment.json`). Every artifact set is main.log/main.pdf/main.side and exactly equals its own ordinary oracle; the side inode remains 11321786 while its contents change. Existing executed ticket/head/request/fingerprint assertions still establish heads 1→2→3 and requests 1→2→3. No content was normalized. Real02010 is the unchanged-P0 exact plus old-C refusal/fresh-C2 control, not a repeated real-paper positive claim.

## Provenance and supplied evidence

Independently SHA-verified before any execution:

- NEW helper: 105300392 B, `d11ba13ff0bf4fa9557b427700ab5284885188ad17859e1230dcf1d266a3ca82`; actual `--list` has 444 names / 33 continuity tests.
- HELD helper: `cd353351ec0256bec04b0625fd2d4267cf83e0337ccae87586b87050140bf61d`.
- Retained genuine format: `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

The root-identity packet manifest independently verifies **6/6** files. I reconciled the supplied exact-source full log to **738 passed / 0 failed / 66 ignored across 25 result sections**, with trace/reload and genuine proof results present (`provenance.json`). I did not rerun that full suite or rebuild the helper; source/helper association remains supplied build provenance plus independently verified pins/tree/tail. The earlier whole-feature review's 126 passes and accepted F1/F4 conclusions remain prior evidence, not new execution counts.

## Scope and limitations

GO closes the reproduced physical lineage defect within the same serial, fixed-clock, captured-terminal, closed-stdin, one-Session/job, covered single-link-output prototype. No semantic PDF mismatch was alleged by R1 or observed here. This does not expand approval to concurrent filesystem races, hostile-input security, rollback/crash atomicity, editor integration or performance. No new actionable blocker was found in the affected invariants; no source fix is requested.

No source/docs edits, builds, full suite, corpus, benchmarks, format generation, child/model launches, PRs, merge or push. All reviewer artifacts are outside the checkout under this directory. Original scripts/proofs/helpers/source/format were preserved. Checkout is clean.

Review completed actual UTC: 2026-11-16T23:39:58.619851+00:00.
