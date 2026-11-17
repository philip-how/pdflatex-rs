# Independent DS pre-review — guarded staged checkpoint refresh

Review type: one independent READ-ONLY coherent pre-review. **Not final
approval, not a source GO, not a merge/PR review.**

Verdict: **PRE-GO (narrow, non-final).** No material source/correctness defect
was found in the supported private staged-refresh slice. One low-severity
defense-in-depth capture-path gap and two low-severity ownership/audit
hardening items remain for root's small repairs; the disclosed evidence gaps
remain for the final native genuine/Sol HIGH gate. This is not authorization
to activate, merge or claim the accepted 796 suite was rerun.

Actual UTC start **2026-11-17T18:32Z**; first action was the SAME75b3 guard and
compact root `docs/trial/MANAGER-NOTES.md`. Guard
`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` was independently read as
`enabled=true`, `boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`,
`nextRunAt=2026-11-18T00:55:00Z`, `lastRunStatus=succeeded`. No paid launch,
poll, checkpoint or schedule change was performed. Hard stop is 20:15Z; this
review finished well inside it.

## 1. Exact objects

| Item | Exact value |
|---|---|
| Candidate worktree | `/home/philip/.t3/worktrees/latex-rs/t3-3a338072-667cf28564fac7a8` |
| Branch | `t3/checkpoint-refresh-design` |
| Candidate HEAD/docs | `5a56b2959071a84e1876b3ea4c64794f5899b8b5` |
| Feature source | `1d6e9b5557f0e222839198b7d79d7f61fe181f55` |
| P0 source + witness fix | `2773aeac61f0e6a497db3ccb71ad57def19e1048` + `f64056a02c9aa316ded2214edd1ad7710c4f387c` |
| Root docs merge / prior root | `823715a0c07423e0a4fdd18d8beec9a149c71105` / `0a4064296c126a0e28ccbb8e89eeb5dcbe146f68` |
| Final crates tree | `70430c60c8ff16a310052d4f6a963b0984cbaa85` (at both `1d6` and HEAD) |
| Accepted protected source | `18e582204eb3560b441f59fd089b689de14fdae8`, crates `ae1e1f8efe2ec940529134b48c2d8125b42839c9` |
| Feature diff reviewed | `18e58220..1d6e9b55`, 8 files, **+2490/−28** (`crates/` only) |
| P1 commit alone | 7 files, +1482/−32; parent `823715a0` |
| Remotes | `origin/t3/checkpoint-refresh-design` and `local-origin/t3/checkpoint-refresh-design` both exactly `5a56b295` |
| Worktree | Clean; `1d6..HEAD` protected tail contains only docs commit `5a56b295` |
| Accepted root | `18e`/796 passed/0 failed/66 ignored/schema33 **unchanged, not rerun, no new 796 claim** |

Root authoritative plans read in the root checkout
`/home/philip/.t3/worktrees/latex-rs/t3-6c15f86e`:
`docs/trial/publication-continuity-contract-2026-11-16/ROOT-REFRESH-IMPLEMENTATION-PLAN.md`
and `ROOT-REFRESH-P1-PLAN.md`. The copies in the candidate are byte-identical
to the root checkout (`cmp` clean), so no owner/root-plan edit is present. The
`docs/trial/MANAGER-NOTES.md` changes in `18e..HEAD` are the merged root docs
commits (`ec760d67`, `a28276eb`, `0a406429`, ...), not P1 owner edits; the
candidate's notes simply predate root's later pre-review section.

Candidate docs read: DESIGN `REPORT.md`, `CONTRACT.md`, `SOURCE-MAP.md`,
`PROOF-PLAN.md`; P0 `REPORT.md`/`baseline.json`; P1 `REPORT.md`/`baseline.json`.
Design prose was treated as subordinate to the two root plans.

## 2. Method and scope

Read the complete feature source, not P1 alone:

- `crates/lrs-vm/src/host.rs`
- `crates/lrs-vm/src/session/continuity.rs`
- `crates/lrs-vm/src/session/edit.rs`
- `crates/lrs-vm/src/session/io.rs`
- `crates/lrs-vm/src/session/mod.rs`
- `crates/lrs-vm/src/session/refresh_tests.rs` (all 20 tests)
- `crates/lrs-vm/src/session/retention.rs` (whole staged/promotion path)
- `crates/lrs-vm/src/session/snapshot.rs`

I read the actual source at `1d6` via the candidate worktree and `git diff`;
the prepared checkout `/home/philip/.t3/worktrees/latex-rs/t3-cde4cc39-f6f650e5264f83fe`
was not treated as the feature. No checkout, build, source edit, commit, push,
PR, child/model, Arena, corpus/reference/format/performance campaign, or full
suite was performed.

## 3. Object/packet verification

- Candidate `git status --porcelain=v1` empty before and after tests; remotes
  exact; `1d6..HEAD` contains only the docs commit; crates tree at HEAD equals
  `70430c60`.
- P1 packet `docs/trial/CHECKPOINT-REFRESH-P1-2026-11-17/MANIFEST.sha256`:
  **6/6 OK** in the candidate and **6/6 OK** in the fresh archive
  `/var/tmp/lrs-refresh-p1-archive-_bz3wtwr`.
- P0 packet manifest: **6/6 OK**; P0 helper
  `/var/tmp/lrs-refresh-p0-2026-11-17/helpers/lrs_vm-refresh-p0-f64056a0`
  is 107,342,248 B SHA-256
  `170186b202c23d49db6aaabe70c2036ad1dbd57bb0ada5c0a7c27f6219b7820e`.
- P1 helper independently re-hashed:
  `/var/tmp/lrs-refresh-p1-2026-11-17/helpers/lrs_vm-refresh-p1-1d6e9b55`,
  107,892,040 B SHA-256
  `8a3aac410dd630c8d5ba77ef9bfb7b258d39d853528c5c474468e46e92ab120c`.
- Genuine format independently re-hashed:
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  11,326,570 B SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Helper `--list`: **522 actual `: test` names**, exactly accepted 502 + 20
  refresh. All 39 names in the P1 `test-list.txt` are present in the helper
  list. No filter was applied before inspecting `--list`.
- P1 report source stat, P0 ancestry, docs ancestry and final crates tree all
  match the exact values supplied in the task.

## 4. Findings

### F1 — staged capture omits two existing `snapshot()` safety preconditions
**Severity: Low (defense-in-depth; nonblocking for this pre-review; fix before
activation).** Static finding.

`CompileAttempt::snapshot()` refuses a paused VM when
`loaded_checkpoint_tracking != Disabled` and when
`done || fatal || pdf_aborted`:

- `crates/lrs-vm/src/session/snapshot.rs:412-424`,
  especially `:415` and `:420-423`.

The new staged capture checks only `phase == Paused` and then deep-clones:

- `crates/lrs-vm/src/session/snapshot.rs:506-509`,
  deep clone at `:556`.

It does not repeat either check. Consequently an internal test/private caller
can pass a tracking-enabled branch to `capture_staged` and receive `Ok`, while
`branch.snapshot()` refuses the same VM as unsupported. The pattern for
enabling the private field exists at
`crates/lrs-vm/src/session/page_threshold_tests.rs:340`.

Reachability/impact: `LoadedCheckpointTracking::Enabled` is not reachable
through ordinary `Session::new`/`Session::start` (they pass
`LoadedCheckpointTracking::Disabled` at
`crates/lrs-vm/src/session/mod.rs:689`); only crate-internal tests mutate it.
A `pdf_aborted` staged snapshot is later refused by
`main_prefix_matches` (`crates/lrs-vm/src/session/edit.rs:1528-1532`), so I
found no ordinary-input publication path. The defect is that the new capture
path accepts a VM outside the existing snapshot-supported profile and can mint
a staged artifact that is dead or unsupported later. Root should add the exact
two checks (and the same live-state policy as `snapshot()`) before the deep
clone.

Static repro (not executed by me; no source/test edit): set
`branch.vm_mut().loaded_checkpoint_tracking = crate::LoadedCheckpointTracking::Enabled`
in the existing private test style, then call
`SnapshotRetention::capture_staged`; it reaches
`snapshot_staged_replacement` and returns a snapshot instead of
`SnapshotError::Unsupported`.

### F2 — derived provenance trusts a caller-supplied request epoch
**Severity: Low (audit/data-integrity only; no observed selection/promotion
effect).** Static finding.

`capture_derived_edit_baseline(vm, request_epoch: u64)` takes the epoch as a
free parameter (`crates/lrs-vm/src/session/edit.rs:1695-1698`) and copies it
into `SourceRevisionProvenance::DerivedFromEdit` at `:1893-1900`. It does not
compare it with the branch ticket, live owner, or any request receipt. The
only production caller passes the ticket epoch
(`crates/lrs-vm/src/session/snapshot.rs:557`), and `capture_staged` consumes
`staged.request_epoch` rather than the provenance field, so this is not a
publication bypass. It is still a provenance proof that a future caller can
mislabel. Root should either derive the epoch from the ticket/live owner or
verify the supplied value before recording it.

### F3 — an old selected lease can still be re-instantiated after promotion
**Severity: Low (commit still refuses before first write; no demonstrated
publication bypass).** Static finding.

`SessionSnapshot::instantiate_edited` checks only that the admission's
`snapshot_id` matches the snapshot capture id
(`crates/lrs-vm/src/session/snapshot.rs:717-724`). It does not compare the
admission ticket's captured generation with the live owner. An admission
obtained before promotion can therefore be instantiated into a paused branch
after promotion. The final commit path does refuse: `verify_before_write`
calls `check_publication`
(`crates/lrs-vm/src/session/io.rs:2474-2481`,
`crates/lrs-vm/src/session/continuity.rs:515-520`), which returns
`StaleGeneration` before the first durable write. `admit_main_suffix_edit`
also refuses an old direct snapshot at
`crates/lrs-vm/src/session/edit.rs:2491-2497`.

The P1 green test obtains this exact old lease and checks only
`check_publication` on its ticket
(`crates/lrs-vm/src/session/refresh_tests.rs:1163-1198`); it does not exercise
`instantiate_edited`/`try_continue`/`commit` on the old lease. Root should
decide whether the intended "old leases stale" guarantee requires an early
generation check at `instantiate_edited`; if not, the test/report wording
should say the lease is usable only until its first commit check.

### F4 — malformed rustfmt line in the new staged-snapshot code
**Severity: Info (formatting; no functional effect).**

`crates/lrs-vm/src/session/snapshot.rs:415` currently reads
`}        if self.vm.loaded_checkpoint_tracking ...` after the P1 edit. A
normal `rustfmt` pass over the touched files will fix it; this is not a
correctness finding.

### F5 — stale module comment in the new test module
**Severity: Info (documentation).**

`crates/lrs-vm/src/session/refresh_tests.rs:1-3` still says “P0 focused tests
... Promotion/selection is deliberately absent,” but the file now contains 20
P0+P1 tests including promotion/selection. The P1 REPORT is correct; only the
module comment is stale.

## 5. Assessments where no defect was found

### 5.1 Guard-only late-observation closure

`validate_readset` skips file-0 `SourceOpen` and the main source is bound
separately; `build_readset` copies the ledger
(`crates/lrs-vm/src/session/edit.rs:2587-2620`). I confirmed those candidate
facts. I also read every new closure arm at
`crates/lrs-vm/src/session/edit.rs:2125-2199`.

The closure is existential (`any` over the ledger), uses target id + hash for
late resources, request/format/origin/absence + target id for late lookups,
and target id + `MetaProbeKind::same_kind` for late scalar probes. That is
weaker than exact event/provenance matching in isolation. For the current
producer set I found the exact event is written adjacent to each guard check
(`guard_read`/`observe_read`, `guard_lookup`/`record_lookup`,
`observe_metadata` scalar check/record; e.g.
`crates/lrs-vm/src/session/io.rs:1104/1123`, `1152/1153`, `1286/1315`,
`870-876`, `895-901`, `953-954`). Ledger overflow is sticky and
`edit_admission_available()` is false, so derived capture refuses rather than
matching only a stale event
(`crates/lrs-vm/src/session/observation.rs:754-756,799-829`;
`crates/lrs-vm/src/session/edit.rs:105-107`). I did **not** find a concrete
reachable false acceptance in this closure. I did not assume that id/hash or
`same_kind` proves full provenance: the soundness currently relies on the
producer pair invariants above, and the exact-value/provenance binding should
be strengthened before final.

The real 02010 test passes and therefore exercises at least one actual late
resource closure, but the packet retains no per-resource rows, so I cannot
independently itemize the owner's `.fd`/TFM/VF/PFB/encoding/map list.

### 5.2 Seal and transactional promotion

The seal is minted only after a verified receipt advances the live head
(`crates/lrs-vm/src/session/io.rs:2638-2680`); its constructor is witness-gated
and checks a present source digest plus `head_before+1 == head_after`
(`crates/lrs-vm/src/session/continuity.rs:1325-1420`). `promote_staged`
checks owner id, key, branch token, generation, head before/after,
`committed.continuity_head`, request epoch, seal source sha, main identity,
world digest, current source (`main.verify_current`) and the complete current
world (`world.validate_current`) before building the offside pool
(`crates/lrs-vm/src/session/retention.rs:557-672`). Generation is advanced
once via the checked production transition after the offside build; all
pre-swap failures leave the old pool, staged set, head/request/generation and
immutable captures intact. The wrong-branch, stale head/source/request/world,
double-promotion and old-id/old-direct-admission tests pass. I found no
material seal/promotion defect.

### 5.3 Source proof and ledger

`capture_derived_edit_baseline` re-associates the parent original
`SourceOpen` by seq/canonical/len/sha/xord/origin, re-reads the disk source,
requires the guard's admitted raw hash/len, single-link regular metadata,
canonical identity, full line bank equality, current prefix/cursor and the
existing raw-utility/second-open/alias/root checks
(`crates/lrs-vm/src/session/edit.rs:1695-1910`). It never appends a
`SourceOpen`; the focused test asserts exactly one file-0 receipt with the
original bytes (`refresh_tests.rs:117-187`). Disk-only and generation 0→1 are
enforced (`snapshot.rs:545-549`, `edit.rs:1790-1793`); chained promotion and
memory sources are explicitly unsupported. The promoted source is a distinct
`StagedReplacement` lineage, and ordinary `retain` still rejects edited
descendants.

### 5.4 Ownership, capacity and ordinary path

`SnapshotRetention` has one `staged: Option` set with capacity C and active
entries C; a second `begin_staged` returns `AlreadyActive`; capacity is
checked before insertion; cancel/drop and clear are explicit
(`crates/lrs-vm/src/session/retention.rs:317-325,375-548`). Caller-held Arc
leases are outside the count bound, as stated. The ordinary path receives no
branch token, ticket, lineage or seal; the ordinary smoke test and the 19
affected controls pass. No new ordinary Arc/walk/hash was observed in the
source path.

## 6. Test evidence: supplied vs independent

Environment for every independent execution: `RUST_MIN_STACK` unset;
`LRS_SESSION_FORMAT` **and** `LRS_CHECKPOINT_FORMAT` = the genuine format
above; `LRS_SNAPSHOT_PROOF=1`; `LRS_REQUIRE_REAL_ARTICLE=1`;
`--test-threads=1`; `TMPDIR=/var/tmp/review-refresh-pre-5a56b295/tmp`. No build
was performed; the pinned helper was executed directly. The genuine format and
the real 02010 fixture both exist, so the tests' “missing format/fixture”
early-return branches were not used.

| Evidence | Supplied (owner, this source) | Independently executed here |
|---|---:|---:|
| Refresh tests | 20 passed / 0 failed / 0 ignored / 502 filtered | **20 passed / 0 failed / 0 ignored / 502 filtered** |
| Affected accepted controls | 19 passed / 0 failed / 0 ignored / 503 filtered | **19 passed / 0 failed / 0 ignored** (17 group controls + 2 retention controls, exact names) |
| Unique total | 39 | **39** |
| Full 522-name suite | not run | **not run** (483 names unexecuted) |
| Accepted 796 suite | not rerun | **not rerun; no claim** |

Root's earlier P0 independent run was **11 refresh tests on the prior P0
helper** (`lrs_vm-refresh-p0-f64056a0`), not on this P1 source. It is supplied
historical evidence, not part of my 39.

Raw logs and exact names:

- `/var/tmp/review-refresh-pre-5a56b295/logs/independent-refresh-20.log`
- `/var/tmp/review-refresh-pre-5a56b295/logs/independent-affected19.log`
- `/var/tmp/review-refresh-pre-5a56b295/logs/independent-retention2.log`
- `/var/tmp/review-refresh-pre-5a56b295/logs/helper-list.txt`
- `/var/tmp/review-refresh-pre-5a56b295/logs/retention2.txt`
- `/var/tmp/review-refresh-pre-5a56b295/logs/git-facts.txt`

(The file `logs/affected19.txt` is only the first 19 lines of the supplied P1
list; that prefix contains two refresh names and is not itself the affected
set. The exact affected executions are the 17 group controls in
`independent-affected19.log` plus the two retention names in
`independent-retention2.log`.)

The owner's `refresh-tests.log` and `affected-existing.log` are packet-retained
Cargo/test logs, not raw controlled or real artifact bytes. The packet does
not contain those bytes.

## 7. Evidence/proof gaps for the final gate (not hidden, not source defects)

These are the gaps the root already disclosed, plus exact test-strength
locations. They do not change the PRE-GO source assessment, but the final
native/genuine/Sol HIGH gate should close them or explicitly qualify the
claim:

1. **No retained raw artifacts.** `Fixture::cleanup` deletes scratch roots
   (`refresh_tests.rs:111-114`); the green and real tests delete their roots at
   `:1291` and `:1069`. The packet has logs and the test list only.
2. **Oracle comparison is in-memory artifact/terminal, not durable bytes.**
   `clean_oracle` captures `artifacts`/`terminal` before committing the oracle
   (`refresh_tests.rs:526-535`); `assert_oracle` compares status/pages/terminal
   and the in-memory artifact set (`:554-568`). There is no comparison of the
   production durable PDF/log/aux bytes, inodes or write receipts against the
   oracle.
3. **No explicit startup/everyjob/prefix replay marker/counter.** The tests
   rely on exact terminal/artifact equality and the architecture's absence of a
   replay path; the proof plan's one-occurrence marker/counter assertion is
   not implemented.
4. **Changed-aux negative is broad.** After the late branch commit the test
   appends aux and accepts `NeedsClean | InputMismatch | NeedsNewSession`
   (`refresh_tests.rs:1280-1290`); it does not assert an aux-specific
   `Admission(ReadsetChanged(...))` or prove the refusal is not an earlier
   suffix/prefix refusal. This mirrors the known prior T1 qualification. The
   existing changed-aux/fresh-C2 control independently passes, but it is a
   separate path.
5. **Late selection is not pinned to the latest page25 staged checkpoint.**
   The green test asserts only `selected.snapshot.staged.is_some()` and
   `capture_generation == 1` (`refresh_tests.rs:1219-1237`); the real test
   asserts only `staged.is_some()` (`:1045-1051`). Neither asserts the selected
   id, raw-prefix length, next line or page-25 prefix. Selection sorts by
   prefix length, so page25 is expected, but that is not proven by the test.
6. **No promotion-time root-replacement test.** Existing root-replacement
   controls exercise admission/startup; the new `world.validate_current` on
   promotion is source-inspected only.
7. **Old-lease lifecycle is not exercised to commit.** The old lease's ticket
   is checked stale (`refresh_tests.rs:1163-1198`), but the lease is not
   instantiated, continued and committed to prove the first-write refusal and
   unchanged durables.
8. **Closure negatives are narrow.** The only direct guard-closure negative
   injects a missing/unread late resource (`refresh_tests.rs:614-694`). There
   is no late lookup absence/retarget, late scalar value/kind/overflow,
   late-resource hash-conflict, late source-open origin or ledger-overflow
   closure control. The real test is a positive only.
9. **Staged lifecycle matrix is incomplete.** Capacity, single-active and
   cancel are covered (`refresh_tests.rs:697-749`); duplicate prefix, empty-set
   promotion, clear/drop, full-set replacement count, retry/partial/Unknown
   and mixed-source extra entries are not.
10. **No raw-prefix/page assertions** for the controlled 27-page or real 02010
    tests (the design/proof plan listed exact raw prefixes 4462/46359/75306/
    92553 for 02010 and page/prefix facts for the controlled article). The
    tests assert exact terminal/artifact equality, not those prefix facts.
11. **No full 522-name suite and no accepted 796 rerun.** Accepted
    18e/796/0/66/schema33 is unchanged by non-execution, not by a new run.
    Corpus/reference/format/schema claims remain out of scope.

## 8. Limits

PRE-GO covers only the private, opt-in, unmerged staged-refresh feature at
`1d6e9b55` with disk main sources, generation 0→1, one active staged set per
`SnapshotRetention`, and the existing admission/runtime/commit guards. It does
not authorize: a source GO, merge, activation, chained promotion, memory-source
staging, public API/editor/daemon/cadence, COW/fork/capsule, schema/format
change, schema33 or corpus/reference claims, speed/memory/RSS claims, a global
byte bound including caller leases, crash atomicity, races, hostile callers or
the accepted 796 suite's revalidation. `LoadedCheckpointTracking` and the
pdf-aborted path remain outside the supported staged-capture profile until F1
is repaired.

No candidate or protected source was edited. No build, format rebuild, helper
replacement, cleanup or old-proof deletion was performed. Review artifacts are
under `/var/tmp/review-refresh-pre-5a56b295` (~140 KiB); free storage after the
tests was 4,139,614,208 B (~3.86 GiB), above the 1.5 GiB hard floor. Root owns
the small repairs, final native/genuine helper, Sol HIGH and all GO/merge
decisions.
