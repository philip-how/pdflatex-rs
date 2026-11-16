# Independent pre-review — private publication continuity

Reviewer: DeepSeek V4.1 Flash (paid, independent, read-only sub-agent).
Actual UTC: 2026-11-16T22:35Z start / 2026-11-16T23:02Z end.
Verdict: **HOLD (narrow, PRE-review only)** — supported covered-output slice is
otherwise GO and its evidence is independently reproduced; **F1** below directly
violates the contract's pre-write "uncovered path refuses before publication"
guarantee. F2–F4 are non-blocking. This is **not** a manager/Sol GO and not a
merge/support claim.

Exact source: **`5c230b59bc0757d6bffb1e77436485efb1171a1a`**
Docs/evidence commit: **`084dcce9f1f94dd427014064cb1fde1862cfdb9d`**
Base reviewed trial: **`37581f62`** (705/0/66, schema 33). Feature is
unmerged/default-off; final native full suite + genuine proofs + Sol HIGH are
still required.

Reviewed: FULL crates diff `37581f62..084dcce9` — 7 files, +5271/−42
(`continuity.rs` new 1952, `continuity_tests.rs` new 2056, `edit.rs` +263,
`io.rs` +577, `mod.rs` +375, `snapshot.rs` +89, `tests.rs` +1), the contract
(packet `../publication-continuity-contract-2026-11-16/CONTRACT.md`,
`ROOT-IMPLEMENTATION-PLAN.md`, `ROOT-P0-ASSESSMENT.md`, `SEAM-MAP.md`), P0/P1/P2
STATUS, and actual source. I also read `docs/trial/MANAGER-NOTES.md` (current
handoff at 21:19Z; P2 STATUS is newer) and the candidate packet.

## Constraints honored

No edits, builds, benchmarks, full suite, corpus, format rebuild, children,
models, Arena calls, PR/push, or checkout switching/creation. The candidate
worktree `/home/philip/.t3/worktrees/latex-rs/t3-92c04e72-6a2a08aafb7cf7cb`
was read only and remains clean at `084dcce9`; no `target`/`.rlib`/`.rmeta`
artifacts exist in it. Tests used only the owner-frozen helper, in a unique
scratch `TMPDIR=/var/tmp/review-continuity-pre-084dcce9/scratch`; all writes are
under my own `/var/tmp/review-continuity-pre-084dcce9`. Supplied source/helper/
evidence untouched. Free space before/after: ~2.5 GiB free, above the 1.5 GiB
stop; my artifacts are 1.4 MB.

## Independently verified packets/pins

- `bash verify.sh` in `docs/trial/publication-continuity-p2-2026-11-16`: **PASS**
  ("P2 continuity proof packet verified"); `sha256sum -c MANIFEST.sha256`:
  **40/40 OK**.
- Frozen helper `/var/tmp/lrs-publication-continuity-p2-2026-11-16/helpers/lrs_vm-libtest-continuity-p2`:
  **104989232 B**, SHA-256
  `28871b14386339bcdd11e93a4cc1a30d04de727d5e5c1497857bc24231ac4477`,
  `--list` **442 tests**, **31** `session::continuity_tests::` names. Not a
  0-test binary; this does not re-prove build provenance (no rebuild allowed).
- Retained format `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`:
  **11326570 B**, SHA-256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Candidate source identity: `continuity.rs` at `5c230b59` and in the clean
  candidate worktree hash the same
  (`259d2d15f6c9ec9629f8723f183765a2e746ca7e2ed732c01dc4eeb44f2e4a2f`);
  `git diff 5c230b59..084dcce9 -- crates` is empty. No source changes after
  the P2 source commit.

## Tests actually executed (frozen helper, no build)

Environment for both: `TZ=UTC`, `SOURCE_DATE_EPOCH=946684800`,
`FORCE_SOURCE_DATE=1`, `LRS_SNAPSHOT_PROOF=1`, TinyTeX `PATH`,
unique `TMPDIR`; `--test-threads=1`.

- `session::continuity_tests::` — **31 passed / 0 failed**, 39.56 s. Includes
  the P2 C→P0→E1→E2 proof. I separately reran
  `continuity_real_article_02010_control --exact --nocapture`: the retained
  `arxiv-2401.02010` candidate path exists (`main.tex`, 101568 B), the test
  emitted no skip, and it passed in 10.53 s, so the real-article control
  genuinely executed. I also ran the 31-test suite with
  `LRS_CONTINUITY_P2_EVIDENCE` pointed at my own directory; candidate/oracle
  summary fields are identical for P0/E1/E2, and `main.side` inode is
  **11321609 in all three** durable inventories, independently confirming the
  write-through/P0-created side output claim.
- Neighbours: `session::tests::`, `edit_admission_tests::`, `snapshot_tests::`,
  `progressive_pause_tests::`, `page_threshold_tests::`,
  `observation_tests::` — **113 passed / 0 failed**, 285.52 s. This includes
  the ordinary/disabled path and the existing edit/snapshot guards.
- **144/144 passed** total. The owner's 39.38 s vs my 39.56 s is consistent.

Supplied but **not independently rerun**: full native **705/0/66**, owner raw
logs (I reproduced the suites, not byte-compared the logs), external
`pdftotext` (read the packaged output; did not rerun), helper build provenance,
bench/corpus (none claimed). The packaged absolute summary hashes differ from
my rerun because terminal bytes are run/scratch-path dependent; the meaningful
relation (candidate == its own clean oracle: status, pages, terminal, exact
in-memory artifacts, durable published bytes) reproduced, and `verify.sh`
checks it. No old-oracle-disk or artifact normalization was used by the test.

## Findings

### F1 — MEDIUM, blocking for the stated contract (static; not reproduced due to no-build rule)

**Uncovered outputs are written before continuity refuses; the refusal comes
back as post-write `ContinuityUnknown`, not pre-write `ContinuityRefused`.**

- Where: `crates/lrs-vm/src/session/io.rs:2003` `plan_own_writes` captures
  pre-write file/parent facts and validates symlink/hardlink/regular state, but
  never asks the verified expected world whether each output's canonical id,
  entry path and parent are covered (`ExpectedLocalWorld::covers_path` /
  `locate`). The check happens only in
  `crates/lrs-vm/src/session/continuity.rs:1382` `apply_receipt`, whose
  `locate(&write.id)` failure at `continuity.rs:1460` ("publication path …
  outside the captured roots") is converted by `apply_verified_receipt`
  (`continuity.rs:518`, `:549`) to sticky `Unknown`.
- Contract: `CONTRACT.md:173` — "Symlink, `nlink != 1`, **uncovered path** or
  ambiguous receipt **refuses before publication** in continuity mode"; also
  `CONTRACT.md:124` (§2 step 7, reject uncovered states before the first
  durable write) and §5 step 3.
- Actionable counterexample (static, reachable through the existing layer):
  continuity-enabled session with cwd `run/`, a document containing
  `\newwrite\f\immediate\openout\f=/var/tmp/outside.txt\immediate\write\f{x}`.
  `open_output`/`absolute` accept absolute paths; `preflight_commit` and
  `plan_own_writes` accept the regular absent target; the commit writes the
  outside file (and `main.log`/PDF), `finish_own_writes` succeeds, then
  `apply_receipt` refuses the path as outside the captured roots. Result:
  outside file durable, all writes durable, owner sticky `Unknown`; expected
  per contract: `ContinuityRefused` before the first write, outside file
  absent, durables untouched. The same applies to an output whose parent is a
  symlinked directory outside/inside the roots and to an edited branch's
  absent-at-capture uncovered output (`continuity.rs:1294` `covers_path` exists
  but is unused by the commit path; `io.rs:536-540` only skips absent outputs).
- Actionable fix: in `plan_own_writes`, before any capture/write, require both
  `locate(entry.target.id)` and `locate(entry_path)` to be the same captured
  root/rel and the parent to be a non-symlink covered directory; return
  `ContinuityRefused`. Add a focused **real-commit** negative with an absolute
  `\openout` (and, if desired, a symlinked output parent) asserting
  `ContinuityRefused`, the outside file absent, and head/request unchanged.
- Why not a broader threat-model complaint: this is the contract's own
  uncovered-path rule, and the current failure is safe (`Unknown`, no world
  adoption) but it does write before refusing. If root explicitly narrows the
  support claim to exclude such documents *and* accepts post-write `Unknown`,
  F1 can be downgraded; otherwise it should be repaired before final.

### F2 — LOW, contract/documentation mismatch (static)

**A second document/job on a continuity-enabled Session aborts the whole
`Session::start`, not just continuity.**

- Where: `crates/lrs-vm/src/session/mod.rs:587` `start` maps a
  `register_request` scope error to `SessionError::Continuity` at `:606-611`
  and returns before constructing an attempt; `PublicationOwner::register_request`
  returns typed `ScopeChanged` (`continuity.rs:450`, `:460`) and leaves the old
  key/state current.
- Contract: `CONTRACT.md:91` — "a second key retires continuity for the old
  snapshot but not ordinary compilation."
- Actionable counterexample: enabled session; `start(main.tex, job=main)`
  succeeds; `start(other.tex, job=other)` returns `Continuity(ScopeChanged)`
  and no ordinary attempt is created. The existing test
  (`continuity_tests.rs:525`) exercises `PublicationOwner` directly and
  asserts a typed refusal is not sticky `Unknown`; it does not test the
  Session-level "ordinary compilation still works" promise.
- Fix: either document "use a fresh Session for a second document; enabled
  Sessions refuse it" and update the contract/STATUS, or retire/disarm
  continuity for the old snapshot and run the attempt ordinarily. No durable
  writes are at risk; fail-closed.

### F3 — LOW, fail-closed usability inconsistency (static)

**An atomic-save edit (`temp+rename`) of a main source in a captured
subdirectory is refused even though `read_disk_edited` explicitly allows a
single-link inode change.**

- Where: `crates/lrs-vm/src/session/edit.rs:1931` allows an atomic-save rename
  when the source remains canonical and single-link; but
  `ExpectedLocalWorld::validate_current` (`continuity.rs:1340`; directory
  entry `mtime` comparison at `:1367`) compares the main's parent directory
  entry. A rename in `sub/` changes `sub`'s directory mtime/len, so admission
  refuses `LocalBaselineChanged` (once the seconds-resolution clock crosses),
  even though the edit is a legitimate in-place source revision. Atomic saves
  in cwd (a root with no world entry) work; in a captured subdirectory they
  are refused.
- Actionable counterexample: cwd root, `sub/main.tex`; seed/snapshot; save
  `sub/main.tex` via a same-directory temp file + `rename`; register the
  revision; `admit_main_suffix_edit(..., Disk)` refuses; expected either
  success (if atomic-save is intended) or a documented subdirectory
  limitation. Do not solve with a blanket metadata waiver; optionally
  attribute only the main source's parent-directory metadata delta, or narrow
  the `read_disk_edited` comment/behavior. No unsafe publication; a usability
  gap for common editor saves.

### F4 — LOW, evidence-strength (not a production defect)

**The main-source alias/hardlink negatives accept `ContinuityNotReady`, so a
pass does not prove the specific alias-protection branch fired.**

- Where: `crates/lrs-vm/src/session/continuity_tests.rs:1541` (hardlink alias)
  and `:2045` (output named `main.tex`) both include
  `CommitError::ContinuityNotReady` in their `matches!`. The real commit path
  is used, and static inspection shows `plan_own_writes` calls
  `guard.main.protects` on id/entry path/inode (`io.rs:2017-2022`), so the
  protection exists; but the test would also pass if guard readiness regressed
  and the alias check never ran. `continuity_output_hardlink...` and the
  P2-negative matrix are otherwise specific.
- Actionable: tighten the match to `ContinuityRefused` (or assert and report
  the actual variant) while keeping the main-bytes/head assertions. This is a
  proof-strength request, not a reproduced bug.

### Minor notes (non-findings, no counterexample)

- `io.rs:536-540` rebinds `publication_parent` from live metadata rather than
  the ticket/world. Non-root parents are still bound by the expected world's
  directory entry, and roots have no captured identity entry; I found no
  supported counterexample, but binding the captured parent identity would be
  defense in depth. The contract only permits the three named rebind fields,
  which the code respects.
- `ExpectedLocalWorld::apply_receipt` refuses a zero-write receipt
  (`continuity.rs:1388`), which would mark a successful zero-dirty-role
  commit `Unknown` after no writes. Supported compiles always publish
  log/PDF; theoretical and untested.
- I did not verify any speed/editor/corpus/public-API claim; none are made in
  the P2 STATUS.

## Proof-strength assessment

The decisive P2 test is honest for the supported profile: one immutable `C`,
original deferred P0, explicit disk requests at epochs 2/3 **without**
`Session::start`, same production directory with no reset/delete/timestamp
rewrite/hidden prefix replay; `main.side` absent at capture, prefix-opened,
then write-through with unchanged inode across P0/E1/E2; stable external
`continuity-seed.tex`; PDF bytes differentiated; exact candidate-vs-own-clean-
oracle in-memory artifacts, durable published bytes, terminal, status and
pages; `CONTINUITY-PREFIX-ONCE` exactly once and `CONTINUITY-EVERYJOB-REPLAY`
zero; C fingerprint/capture_id unchanged. The normal-aux old-C refusal plus
fresh ordinary pass/fresh C2, pre/post-admission same-size/inode PDF tamper,
stale head/request, absence, Stat-mtime, source-scope/digest, hardlink/parent,
caps/head-overflow and real-02010-control negatives are present and the suite
passes. The real-02010 control is explicitly only unchanged-P0 exact + edited
old-C refusal/fresh recovery, not a repeated real-paper positive; that matches
the claim. No aux/Stat/absence/path/receipt waiver was found in the guarded
paths. The only material weakness is F1's uncovered-output ordering; F4 is a
test-specificity weakness.

## Handoff

- **Owner/root:** fix or explicitly scope **F1** before the final support/merge
  statement; it is small (pre-write coverage/parent check in
  `plan_own_writes` plus a real-commit negative). Update or repair **F2** and
  **F3** documentation/behavior; tighten **F4**'s expected error. No self-fix
  by this reviewer.
- **Root final gate:** keep source `5c230b59` / docs `084dcce9` frozen for the
  repair baseline; after repair, run the final full native 705 with genuine
  proofs and Sol HIGH. This review is independent of the owner and is not a
  manager/Sol GO. Two Arena reserves remain untouched; no model/Arena fallback
  was used.

Evidence of this review: `focused.log`, `neighbours.log`,
`evidence/{p0,e1,e2,oracle0,oracle1,oracle2}/` and this file, all under
`/var/tmp/review-continuity-pre-084dcce9/`.
