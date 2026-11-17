# Pre-review: private bounded checkpoint retention/selection

Review date: 2026-11-17T14:57Z (started 14:29Z, Tuesday)
Review type: independent READ-ONLY DS pre-review. **Not final approval, not a
source GO, not a merge/PR review.**
Verdict: **PRE-GO** (no material source/correctness finding requiring repair
before the root final gate). Final native/genuine full suite and Sol HIGH remain
root-owned.

## 1. Exact objects reviewed

| Item | Exact value |
|---|---|
| Candidate worktree | `/home/philip/.t3/worktrees/latex-rs/t3-000b4c9e-387786b4eb5ea748` |
| Branch | `t3/bounded-checkpoint-selection-docs` |
| Source/test commit | `63a2a4b5419c3dffdc22c3b4c07d3b1518a21f4c` |
| Production commit inside it | `b10c2f2d6d04f1f921d9be9663cbaf3d682e80e1` |
| Docs HEAD | `84d06dbe2ecc18a17dda5d4f57b45ddd643d7b78` |
| Base | `d530aa082b0365e8bf6017efe8a7f11921bad8c4` |
| Accepted executable | `c8a03d1695760c2ed06b732cded00d88c80b543f` + comment `381fbb53` |
| Accepted crates tree | `4dd5a417528d96c410dfa7ac3f30318686feaace` (same at `d530aa08`) |
| Production crates tree | `9542ff62b77bc5fde04af27f80bd25f65ce38f46` (at `b10c2f2d`) |
| Final test crates tree | `3fcbac63c71ff58955dde3bf8a8e0e465c852578` (at `63a2a4b5`) |
| Design docs | `docs/trial/bounded-checkpoint-selection-2026-11-17/` (REPORT/SEAM-MAP/REPRO; MANIFEST 3/3 verified) |
| Implementation packet | `docs/trial/bounded-checkpoint-selection-implementation-2026-11-17/` (REPORT/EVIDENCE/helper-pin/TEST-NAMES/FOCUSED-NAMES/MANIFEST/verify.sh/logs/evidence/evidence-resource) |
| Frozen helper | `/var/tmp/lrs-bounded-selection-2026-11-17/helpers/lrs_vm-bounded-selection-final-63a2a4b5`, 107,067,864 B, SHA-256 `bd5e45b8b5873aaa133e07342bcf6d1d3bdcc9e01e98e62100e277e0a8b83909` |
| Genuine format | `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`, 11,326,570 B, SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |

Method: read-only `git show`/`git diff` from the candidate worktree, direct
reads of candidate files, independent execution of the pinned helper. No
checkout setup, no source/test edit, no compile, no full-suite/corpus/reference/
format/performance campaign, no commit/push/PR/merge, no helper/format/source/
old-proof deletion. The root accepted source was not reviewed as if it were the
feature; the feature was read at `63a2a4b5`/HEAD.

## 2. Tree and packet verification

- Candidate `git status --porcelain=v1` empty; HEAD =
  `84d06dbe2ecc18a17dda5d4f57b45ddd643d7b78`; `origin/...` and
  `local-origin/...` both exactly `84d06dbe`.
- `63a2a4b5..84d06dbe` changes only the implementation packet; no protected
  source tail. `git diff --quiet 63a2a4b5 84d06dbe -- crates` succeeds:
  the crates tree at HEAD is byte-identical to the source/test commit.
- `d530aa08..63a2a4b5`: 5 files, +2480/−1, all
  `crates/lrs-vm/src/session/{continuity_tests,mod,retention,retention_tests,snapshot}.rs`.
  No `edit.rs`, `continuity.rs`, `io.rs`, format, schema or corpus change.
- `381fbb53..d530aa08` non-doc diff empty; `381fbb53` is an ancestor of the base.
- Packet `MANIFEST.sha256`: 136 entries, self-excluding, all 136 `OK`;
  fresh `git archive HEAD` extraction: 0 non-OK entries. Design packet
  MANIFEST: 3/3 `OK`.
- Packet counts are real: `evidence/` 89 files, `evidence-resource/` 14,
  `logs/` 27 (6 top-level manifest files + 89 + 14 + 27 = 136).
- Frozen helper SHA/size exact; `--list` has 499 test names and the pinned
  23 names match `TEST-NAMES.txt` exactly after normalizing the `: test`
  suffix (23 names, not 23 prose lines). Format SHA/size exact.
- Primary evidence selection rows are actual: ids `3,2,1,0,0`; raw prefixes
  `791,641,341,62,62`; next lines `52,42,22,3,3`; heads `Some(2)..Some(6)`;
  all summaries `pages=27, exit_failure=false`.
- Aux bytes/inode are stable across P0/E1..E5 (`11582600` and
  `7d80d2fdd941...` in the packet TSVs); PDF/log/aux inodes stay the same
  (`11582600/1/2`); PDF hashes differ on every edit; candidate/oracle
  artifact and terminal files, and every selection record that exists, are
  byte-identical to the independent run.
  `durable.tsv` and `prepass.tsv` have the same file-name set for every pass:
  no output reset/deletion.

## 3. Independent executions (same pinned helper, no compile)

Environment for every run: `LRS_SESSION_FORMAT` = genuine format above,
`RUST_MIN_STACK` unset, `--test-threads=1`, `TMPDIR` under the review dir.
For the primary/resource run, `LRS_CONTINUITY_P2_EVIDENCE` was set to
`/var/tmp/review-bounded-selection-pre-84d06dbe/evidence-review` (never the
frozen packet). No test printed `skipping`; every test executed.

| Run | Filter | Result |
|---|---|---:|
| New unit tests | `session::retention_tests` | 17 passed / 0 failed / 0 skipped |
| New integration tests | `session::continuity_tests::retention` | 6 passed / 0 failed / 0 skipped |
| Existing snapshot controls | `session::snapshot_tests` | 7 passed / 0 failed |
| Existing progressive controls | `session::progressive_pause_tests` | 6 passed / 0 failed |
| Existing field-sensitive controls | `field_sensitive` | 30 passed / 0 failed |
| Existing continuity controls (4 exact names) | exact `continuity_one_checkpoint_p0_p1_p2_smoke`, `continuity_field_sensitive_normal_aux_c_p0_e1_e2`, `continuity_disabled_default_constructs_nothing_and_commits_ordinarily`, `continuity_real_article_02010_control` | 4 passed / 0 failed |

Total: **70 executions / 68 unique names / 0 failed / 0 skipped**, matching the
packet. The independent primary/resource run wrote 110 evidence files (89
primary + 14 resource + 7 from the fallback-refusal integration test); its
selection records and artifact/terminal files are byte-identical to the packet
evidence. The packet's primary run is therefore not merely a copied prepass
directory: the selected branch's in-memory artifacts and committed durable
bytes match a fresh ordinary clean oracle for every edit.

## 4. Source review (what was checked)

- **Identity/lineage:** `Session::start` mints one opaque `RunToken` only after
  all fallible steps and only when continuity is enabled
  (`session/mod.rs:707-722`); ordinary/disabled starts carry `None` and allocate
  no run token. `CompileAttempt`/`SessionSnapshot` carry optional lineage
  (`mod.rs:773-790`, `snapshot.rs:131-184`, `snapshot.rs:235-240`); capture
  copies it (`snapshot.rs:445`), unedited `instantiate` copies it
  (`snapshot.rs:525`), and `instantiate_edited` marks descendants
  (`snapshot.rs:586-590`). Retention rejects non-original lineage
  (`retention.rs:323-328`). Unedited continuity instantiation is still refused
  (`snapshot.rs:494-502`).
- **Affinity/retention:** first retain binds session, run, `DocumentJobKey`,
  actual `vm.job_name`, canonical/entry/symlink, origin and captured source
  version (`retention.rs:315-381`). Duplicate `capture_id` returns the existing
  id without eviction (`retention.rs:383-389`); FIFO uses the smallest id
  (`retention.rs:400-411`); ids use an opaque pool token plus checked monotonic
  `u64` (`retention.rs:26-50`, `391-398`); `remove` is pool-scoped
  (`retention.rs:438-453`); `clear` empties/unbinds but preserves pool id and
  counter (`retention.rs:455-460`).
- **Selection:** read-only `&self` (`retention.rs:462-704`) checks empty pool,
  expected run, same session, continuity owner/key/state, input kind, then one
  source read for the cheap screen. Screen rejects only length, prefix hash and
  strict request-epoch advancement; sort is raw prefix length, next line, newer
  id, all descending (`retention.rs:566-581`). Each remaining candidate calls
  the unchanged `SessionSnapshot::admit_main_suffix_edit` exactly once
  (`retention.rs:622-644`; unchanged `edit.rs:2040-2107`), bounded by pool
  length. The first success returns `SelectedCheckpoint { id, Arc snapshot,
  admission }`; `instantiate` consumes the lease through unchanged
  `instantiate_edited` and its `capture_id` check (`retention.rs:197-215`,
  `snapshot.rs:540-596`). No VM clone, registration, start, compile, write,
  publish, output reset, request register or resolver-cache clear is performed
  by selection; `fresh_memo_view` is the existing admission helper.
- **Diagnostics/recovery:** typed outcomes and exact candidate
  `EditAdmissionError`/`EditMismatch` retention (`retention.rs:104-195`,
  `706-755`); request-not-advanced is distinct from request-digest/input-kind/
  world/unsupported classifications. Missing owner/continuity-disabled and
  `NotSelectable` branches are defensive (see nonblocking items).
- **Sticky world/fallback:** the code deliberately does not call
  `Session::start`, reseed or clean; the changed-aux test asserts the actual
  same-Session `StaleWorld` and the actual fresh ordinary pass + fresh
  continuity C2 (`continuity_tests.rs:3895-3995`). Both fallbacks are present
  and honest: newer full-validation failure falls back to an older admitted
  capture (`continuity_tests.rs:3782-3893`); an older capture can still meet the
  unchanged runtime `UnreceiptedExternalLookup` refusal, and the changed late
  map resource publishes exactly against a clean oracle
  (`continuity_tests.rs:4128-4207`). No guard/read/aux/metadata/inode waiver
  appears in the diff.
- **Ownership/lifetime:** the selected `Arc` + non-`Clone` admission survive
  eviction, remove and clear; tests cover all three
  (`retention_tests.rs:401-457, 517-588, 636-687`). Stale leases after a later
  request/head are refused before durable writes
  (`continuity_tests.rs:4061-4126`). Ids are diagnostic, not publication
  permission.

## 5. Material findings

**None.** I found no material correctness, false-refusal, ordinary-regression,
ownership, lifetime or boundedness defect in the feature source, and no
material mismatch with the accepted contract that requires source repair. The
unchanged admission/readset/local-world/resolver/commit guards remain the
authority; the selector only orders/screens and then calls the unchanged full
validator. No source HOLD is raised by this pre-review.

## 6. Nonblocking doc/evidence/test corrections

These do not change the PRE-GO source verdict; root should fold the small ones
into the docs/final gate as it sees fit.

| ID | Severity | Location | Issue | Repro | Minimal repair |
|---|---|---|---|---|---|
| N1 | nonblocking doc/dead-code | `crates/lrs-vm/src/session/retention.rs:72` (`RetainError::Unsupported`), `:147-149` (`SelectionFailureKind::Unsupported`), `:335-337` (`NotSelectable`); `snapshot.rs:386-391`; `REPORT.md:52-55,92-98` | REPORT lists `NotSelectable`/`Unsupported` as possible outcomes, but `RetainError::Unsupported` is never constructed, and a continuity snapshot cannot have an `Unavailable` baseline/`None` continuity because `snapshot()` refuses those before retention. The selection `Unsupported` branches are likewise defensive/unreachable for a real retained pool. | `git grep -n 'RetainError::Unsupported' 63a2a4b5`; inspect `snapshot.rs:383-391`; `grep -n Unsupported retention.rs` | Either remove the dead variant/claim or label it explicitly "defensive/unreachable for continuity snapshots"; if retained, add a synthetic test and a one-line comment. |
| N2 | nonblocking doc | `docs/trial/bounded-checkpoint-selection-implementation-2026-11-17/REPORT.md:18`, `helper-pin.json:7` | "New crates tree `9542ff62...`" is the crates tree at production commit `b10c2f2d`, not at the final source/test commit `63a2a4b5` (whose crates tree is `3fcbac63...`). The value is correct for the production code tree but ambiguous beside the test commit row. | `git rev-parse b10c2f2d:crates 63a2a4b5:crates` | Label it "production crates tree (`b10c2f2d`)" and, if useful, add "final test crates tree (`63a2a4b5`) `3fcbac63...`". |
| N3 | nonblocking doc/contract clarity | `REPORT.md:44-48,82-85,168-170`; design `docs/trial/bounded-checkpoint-selection-2026-11-17/REPORT.md:214-226` | The positive count is correctly described as a pool-entry bound, and leases are correctly independent, but the packet never states explicitly that caller-held `SelectedCheckpoint` leases/`RetentionId` clones are outside the count and are not an RSS/byte bound. This is the one scope the task asked to see documented. | Read REPORT §Private retention set and §Limits; inspect `retention.rs:197-215,462-470` | Add one sentence: "The count bounds retained entries; outstanding selection leases and caller-held ids are extra strong references outside the count and no RSS/byte bound is claimed." |
| N4 | nonblocking test-vs-design | design `docs/trial/bounded-checkpoint-selection-2026-11-17/REPORT.md:210-212`; `crates/lrs-vm/src/session/retention_tests.rs` | Design says double captures at the same prefix/page are two ids and "the test asserts actual agreement"; the new tests retain distinct captures only (early vs later boundaries). No same-boundary double-capture/tie test exists. | Review `retention_tests.rs` test list; search for a repeated `snapshot()` at one paused boundary | Add a small unit test capturing the same paused attempt twice, retaining both (distinct `capture_id`s, same prefix/next-line), selecting and asserting the newer id wins and both admissions agree; or soften the design sentence. |
| N5 | nonblocking test coverage | `retention.rs:438-460` (remove/clear), design `.../REPORT.md:118-122` | Design says `clear` is the only explicit way to reuse a pool for a new run, and `remove` all entries does not unbind affinity. No test starts a new run after `clear` and retains/selects it, and none checks new-run retain refusal after removing all entries without clear. | Inspect `retention_tests.rs`; no such test | Add a focused unit test: bind run A, clear, retain run B and select with B; separately remove all entries and assert a run-B retain is `DifferentRun` until clear. |
| N6 | nonblocking evidence/doc mapping | root plan `ROOT-RETENTION-IMPLEMENTATION-PLAN.md:65-72`; packet `REPORT.md:141-164` | Root-plan negatives include raw-main utility/alias, lookup, root, ownerUnknown/partial; the new retention tests cover source/aux/request/digest/prefix/no-suffix/stale lease, but do not map the raw-main/alias/lookup/root/ownerUnknown/partial negatives to either a retention-specific test or an existing accepted control. | Compare root plan list to `TEST-NAMES.txt`/`REPORT.md` negatives | Add a short mapping table in REPORT: each root-plan negative -> new test or accepted existing control (field-sensitive edit-admission/continuity controls); add a retention-specific lookup/root test if the final reviewer wants direct coverage. |
| N7 | nonblocking evidence clarity | `EVIDENCE.md:63-74`; `REPORT.md:199-203`; `logs/frozen-helper-integration.txt`; `logs/retention-all-final2.txt` | Evidence commands use the `<frozen-helper>` placeholder; REPORT says the fresh archive check is "recorded" while EVIDENCE gives the command/expected output, not the actual execution line. `frozen-helper-integration.txt` is a 5-test pre-test-commit log (final log is 6), and `retention-all-final2.txt` runs 24 tests including the unrelated `scan::tests::owned_scan_spare_retention_is_bounded`; the authoritative 23-name pin is `TEST-NAMES.txt` + `frozen-final-unit` 17 + `frozen-final-integration` 6. | Compare logs and `TEST-NAMES.txt` | Use the exact helper path (or a `HELPER=` variable) in EVIDENCE, record the actual archive output/exit, and label historical/exploratory logs as such; keep the 17+6 = 23 pin authoritative. |
| N8 | nonblocking cleanup/style | `retention.rs:255-270` (unused `PrefixIndex.line_count`, `RetainedSnapshot.boundary/pages`), `retention.rs:271` (comment immediately after `}`), `continuity_tests.rs:137` (long `select` signature) | Stored diagnostics have no accessor and are dead under the module allow; two spots are not rustfmt-shaped (rustfmt is not installed on this host, so this was not run). | Read the lines; no accessor for `boundary`/`pages` | Expose the diagnostics for tests/report or drop them; run the project formatter at the final gate. Not a behavior issue. |

No N1–N8 is a material production-code repair; they are documentation,
evidence, optional test-coverage or cleanup items.

## 7. Actual test coverage / counts

- New tests: **23 names** = 17 `session::retention_tests` + 6
  `session::continuity_tests::retention`; pinned names match the helper
  `--list` exactly.
- Primary proof: one original FieldSensitive continuity owner, EndPreamble +
  pages 10/20/25, capacity 4, P0 then five persistent same-directory
  later-to-earlier edits; selections `3,2,1,0,0`; exact raw-prefix
  diagnostics `791,641,341,62,62`; heads `2..6`; every pass has an independent
  ordinary clean oracle and exact artifact/terminal/status/pages/durable
  comparison, stable aux bytes/inodes, unchanged output-name set, immutable
  captures.
- Fallback: newer full-validation failure -> older admission-valid capture;
  external-input case honestly reaches the unchanged
  `UnreceiptedExternalLookup` commit refusal; late-map-resource case publishes
  and matches its clean oracle. No guard weakening.
- Negatives: capacity 1 FIFO, duplicate capture, remove, clear, ids/overflow/
  cross-pool, lease after eviction/clear/remove, wrong Session, new run,
  ordinary/continuity-required, edited descendant, synthetic wrong job/origin/
  version/source, empty pool, wrong run, request-not-advanced, digest mismatch,
  input-kind mismatch, no-prefix, no-unread-suffix, changed aux + same-Session
  `StaleWorld` + fresh ordinary/C2, selected source tamper, stale outstanding
  lease. Remaining root-plan negatives are covered by accepted existing
  controls or listed in N6.
- Accepted 770/0/66/schema-33 was **not** rerun; no full suite, corpus,
  reference, format or performance campaign was run. The frozen helper is a
  debug test binary; final native/genuine build remains root-owned.
- Actual independent total: **70 executions / 68 unique / 0 failed / 0 skipped**,
  matching the packet's focused table.

## 8. Clean hygiene / storage

- Candidate remains clean: `git status --porcelain` empty; HEAD/branch/remotes
  exact; no commits/pushes/edits by this review; no checkout setup.
- Packet and design manifests re-verified after review; all `OK`; fresh archive
  check 0 non-OK; helper and format untouched.
- No build, no compile, no full-suite duplicate, no source/test edit, no
  helper/format/source/old-proof cleanup or deletion. Review artifacts live in
  `/var/tmp/review-bounded-selection-pre-84d06dbe/` (logs, independent evidence,
  a 240M `git archive` extraction); no old artifacts were removed. Free space
  at end ~3.7 GiB (no build; above the 1.5 GiB hard floor). Root may reclaim
  this review temp before the final native build if storage needs it.

## 9. Residual risks / root final gate

1. Final native/genuine build and the accepted full 770/0/66/schema-33 suite
   (and any root-required corpus/reference gate) are still pending; the frozen
   helper result is focused proof, not a substitute.
2. Final Sol HIGH review remains required.
3. No selector performance/memory/editor/public-API/cadence/COW/fork/daemon
   claim is made; count 4 is a proof setting, not a product default.
4. Primary proof is FieldSensitive. The packet discloses that strict `Enabled`
   full-stat aux was observed to refuse after P0 under the unchanged admission
   rule and was not waived; this pre-review did not independently rerun an
   `Enabled` variant.
5. Same-Session fresh start after an input/aux change can still refuse
   `StaleWorld`; the tested recovery is a fresh Session/C2, not an automatic
   clean or reseed. Selected means admitted, not guaranteed runnable (the
   unreceipted external input case is intentionally refused at runtime).
6. Root owns any small repairs and the final source GO; this document is a
   pre-review handback only.
