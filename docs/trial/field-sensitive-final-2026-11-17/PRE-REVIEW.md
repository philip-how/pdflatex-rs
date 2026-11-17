# Independent pre-review — opt-in field-sensitive scalar metadata

Actual UTC 2026-11-17T10:15–10:55Z. Read-only review; no source, worktree, build,
full-suite, corpus, reference, format-campaign, PR or merge action. This is a
pre-review, not final approval.

**Verdict: PRE-GO.** No blocking source-correctness, ordinary-regression or
false-refusal finding was reproduced. The final native/genuine suite and root
Sol HIGH remain required. Seven nonblocking evidence/test/doc corrections are
listed separately below.

## Exact candidate reviewed

- Candidate checkout: `/home/philip/.t3/worktrees/latex-rs/t3-280bfabf-c090f48dd579d931`
- Branch: `t3/field-sensitive-metadata`, clean (`git status --porcelain` empty)
- Candidate HEAD / docs: `9499eb6e2e997e4e74bc9edd0e7945967db691ef`
  (tree `262fbd9f89b6e23842a57d8d4d494079606850fd`)
- Production source tail: `beed3fc512131116792d74ff501734a211501c6b`
  (tree `a4bf19a36662df5281527bc006bea25516bbe527`)
- Accepted base: `a5450f4276abb621b7fbbd1580b9aada48d1e812`
- Source diff `a5450f42..beed3fc5`: 8 `lrs-vm` files, +2456/−51:
  `host.rs`, `pdfutil.rs`, `session/{continuity_tests,edit,edit_admission_tests,io,observation,observation_tests}.rs`.
- `git diff --name-only beed3fc5..9499eb6e -- crates` is empty; the only tail
  changes are docs. `a5450f42` is an ancestor of HEAD.
- The source diff is limited to the eight `lrs-vm` files above and docs; no
  corpus, font, reference or accepted-baseline artifact was changed.

## Method and evidence actually executed

Read the exact candidate through `git show`/`git diff` and files in the
candidate checkout; did not review an inherited root as candidate. Read the
root contracts (`ROOT-FIELD-P2-BRIEF.md`, `ROOT-FIELD-P1B-ASSESSMENT.md`,
`ROOT-AUX-IMPLEMENTATION-PLAN.md`, `ROOT-FIELD-P1B-PLAN.md`) and the P2 packet
(`P2-STATUS.md`, `COMMANDS.sh`, `MANIFEST.sha256`, `helper-pin.json`, test logs,
evidence tree). Read the full production diff and the affected tests/callers.

Pins verified before use:

- Frozen helper `/var/tmp/lrs-field-sensitive-p2-2026-11-17/helpers/lrs_vm-field-sensitive-p2`
  - size `105880952` B, SHA-256
    `5accaa49dab92c96bde6a4635772752c70b9675e470a7888d09d0d9ad075e3dc`
  - `--list` actual: **475 tests, 0 benchmarks** (see correction 1)
- Genuine format `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
  - size `11326570` B, SHA-256
    `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`
- Packet `MANIFEST.sha256`: **43/43 entries OK** from the candidate repo root.
- Packet evidence tree: **32 evidence files**, **8 `summary.txt`** (see
  correction 3); normal-aux P0/E1/E2 + 3 oracles present; real-02010 P0/E1
  present (real oracles absent; see correction 2).

Independent execution, frozen helper, genuine format, reviewer evidence root
`/var/tmp/review-field-sensitive-pre-9499eb6e/evidence` (no packet/root
evidence overwritten), `TMPDIR=/var/tmp/review-field-sensitive-pre-9499eb6e/tmp`:

| Run | Result |
|---|---|
| `session::observation_tests` | 27 passed, 0 failed |
| `session::edit_admission_tests` | 43 passed, 0 failed |
| `session::continuity_tests` | 48 passed, 0 failed |
| `session::tests::raw_utilities_cover_missing_zero_length_source_and_ranges` | 1 passed, 0 failed |
| `session::tests::imported_pdf_stat_and_reread_between_attempts` | 1 passed, 0 failed |
| **Total focused** | **120 passed, 0 failed** |
| 4 FieldSensitive ModDate tests with `SOURCE_DATE_EPOCH=1600000000 FORCE_SOURCE_DATE=1` | 4 passed, 0 failed |

The independently generated real-02010 E1 and normal-aux E2 summaries match
the packet exactly:

- real-02010 E1: pages 27, `terminal_sha256=dbbe2156a6960869e75538caf9ddff93827495e96ab26326aef02ada55a1e2d8`,
  `artifacts_sha256=01ab96bcea3f904d709125b4d8d4269573aa9a23a0cd1a3b44a46ac441d8c226`
- normal-aux E2: pages 2, `terminal_sha256=7f905076a1270dcf5f2b5cb9ffe42d626d7734f322901fe68dd0787fee176829`,
  `artifacts_sha256=6eb61ab94aba07acd4c0ae173cddbada81d1b00861652ec418ec806f6b46948e`

The real-02010 test printed `field-sensitive 02010: edited admission succeeded`
and the test passed; E1 evidence exists under the reviewer root. This is one
edited old-C pass, not a repeated-paper claim.

Supplied but not re-executed: the 738-test accepted suite, corpus/reference/
performance/format campaigns, and prior P1b root proof. Nothing in this review
changes the accepted `a5450f42 / 738/0/66/schema33` baseline.

## Production-path assessment

The typed seam is narrow and the unchanged paths remain unchanged:

- `FileLayer::file_size`/`file_mod_date` choose `MetadataProbe::Size`/
  `ModDate` only when the ledger policy is `FieldSensitive`; `Enabled` and
  `Disabled` still route through `MetadataProbe::Generic` and the old full
  `Observation::Stat` path (`io.rs:1178–1310`).
- `Disabled` still records no observation/hash and returns the old value;
  `Enabled` still records length/mtime/inode/nlink and keeps `check_metadata`.
  The focused `enabled_size_and_date_seams_keep_full_stat_unchanged` and
  `disabled_size_and_date_seams_record_no_probe_maintenance` tests passed.
- `MetaProbeKind::Size` binds the actual returned length; `ModDate` binds
  `Option<i64>` (including `None` fallback); `Unavailable` is a separate
  explicit failure shape (`observation.rs:173–197`).
- `validate_scalar_probe` rechecks entry spelling, symlink text, fresh
  canonical equality of `entry_path` to the recorded id even for a final
  symlink, then only the selected field (`edit.rs:1071–1192`). The ancestor-
  retarget and unchanged-leaf-text/retarget tests passed.
- Admission/profile: `EditReadset.policy` is captured; probes under any other
  profile refuse (`ObservationPolicyMismatch`); a captured `Unavailable` makes
  edited reuse unavailable, and a late `Unavailable` poisons.
- Real reads/source/openin/digest/range/import stay strict. The PDF-import
  identity still uses generic full `Stat` (`io.rs` `stat_identity`) and the
  separate FieldSensitive import unit passed. The real-read inode-identity
  test refuses a same-bytes replacement even though a same-result size probe
  is allowed.
- Local world, root replacement, lookup absence/retarget, main raw metadata
  utilities, changed aux → old-C refusal + fresh C2, and V1 output alias/
  hardlink/coverage neighbours all passed.

### The `beed3fc5` late-resource scalar branch

The nine-line addition is at `crates/lrs-vm/src/session/edit.rs:521–529`
(early return when the probe target's canonical id is already in
`late_resources`). Assessment:

1. **Phase is still bound.** `check_scalar_probe` returns before this branch
   unless the phase is `ExternalInputBaseline` (`edit.rs:495–497`).
2. **No unknown-target shortcut.** Late registration only happens through
   `check_lookup` for a positive resource-format/`.fd` lookup after
   `readset.knows_target` and local-world checks (`edit.rs:381–398`). A target
   already in the captured readset is never registered late, so the branch
   cannot mask an expected scalar receipt. Duplicate registration is by
   canonical id; overflow poisons.
3. **No unavailable/main-source bypass.** `Unavailable` poisons and main-source
   disk observations are refused before the late check.
4. **Commit still binds provenance and bytes.** `revalidate` re-runs every
   late lookup (`validate_late_lookup`: request/format/origin/absence, entry
   path, canonical id, symlink, inode/nlink), requires every late resource to
   have been read, and re-hashes its bytes (`LateResourceUnread`/
   `LateResourceChanged`). Every scalar probe is still recorded as a
   `MetaProbe` because the ledger is enabled.
5. **The actual real-02010 E1 path was observed independently.** With the
   frozen helper under gdb, the E1 pass registered the legal late font files
   and probed them:
   - `/home/philip/.TinyTeX/texmf-dist/tex/latex/psnfss/ts1ptm.fd`
     (registered late, then `Size` probe at `late_resources.len=7`)
   - `/home/philip/.TinyTeX/texmf-dist/tex/latex/psnfss/ot1pcr.fd`
     (registered late, then `Size` probe at `late_resources.len=15`)
   The post-branch `expected_scalar_probe` line was never reached for these
   probes; the test admitted, committed and matched the clean oracle. The gdb
   logs are retained at
   `/var/tmp/review-field-sensitive-pre-9499eb6e/gdb-late.log`,
   `gdb-late-return.log`, `gdb-size.log`, `gdb-late-console.log`.
6. **Limit, not a finding:** for a late target the scalar *value* is not
   separately re-checked at commit; the file's read bytes and lookup
   provenance are. A mtime-only change between the late probe and commit is
   therefore not detected by this branch, while a size/content change is
   caught by the read hash. This matches the existing generic
   `check_metadata` late policy and the stated no-racefree scope.

No unrecorded probe or known-resource shortcut was found.

## Material findings

None.

## Nonblocking corrections (evidence/test/doc only)

1. **Full-list count is off by two.**
   `docs/trial/field-sensitive-observation-p2-2026-11-17/helper-pin.json:8`
   (`"full_list_names": 477`) and `P2-STATUS.md:64` say 477. Actual helper
   `--list` is **475 tests, 0 benchmarks** (`full-test-list.txt:477` itself
   says `475 tests, 0 benchmarks`; the 477 lines include a blank and the
   summary). The frozen logs' `474 filtered + 1 run` are consistent with 475.
   Minimal repair: change both to 475 (or “475 test names; 477 list lines”)
   and regenerate the packet manifest.

2. **Real-02010 oracle evidence is not retained.**
   `P2-STATUS.md:68–70` says `evidence/real-02010/*` retains summary/terminal/
   durable/prepass “for P0, E1 and both oracles”. The packet has only
   `field-sensitive-02010-p0` and `field-sensitive-02010-e1` (8 evidence
   files); the two real `oracle*` directories are empty/untracked and absent
   from the full artifacts. The test does assert oracle equality in memory and
   this reviewer's rerun passed, but the retained claim is unsupported.
   Minimal repair: call `save_pass_evidence` for the two real oracles and
   re-manifest, or correct the sentence to P0/E1 only.

3. **“32 summaries” is not what the packet contains.** The packet has **32
   evidence files** and **8 `summary.txt`** files (normal-aux 6×4; real-02010
   2×4). Report the file/summary counts separately.

4. **The named “mixed scalar readset” test does not demonstrate a live
   Stat+MetaProbe coexistence.**
   `crates/lrs-vm/src/session/edit_admission_tests.rs:1698–1717` asserts only
   that some `MetaProbe` exists. The plain fixture has no PDF import or other
   generic full-`Stat` producer; the `article.cls` probe observed under gdb is
   a `MetaProbe`. Full `Stat` under FieldSensitive is proven separately by
   `observation_tests.rs:1061` (`field_sensitive_pdf_import_identity_keeps_full_stat`),
   but no single live readset is shown with both. Minimal repair: add a
   FieldSensitive `\pdfximage` + `\pdffilesize`/`\pdffilemoddate` admission
   test, or narrow the test/doc claim.

5. **Real-02010 test is fixture-skip-tolerant.**
   `continuity_tests.rs:3261,3265` return successfully when the real article
   is unavailable, and the test also accepts an admission-level refusal at
   `3334`. The frozen log and this rerun show the success path, and a reverted
   late-runtime fix would still fail the `Ok` branch at commit, so this is not
   a product blocker. Minimal repair: hard-fail (or loudly mark skipped) when
   the fixture is expected, and add a small synthetic late-resource scalar unit
   so the nine-line branch is guarded without the real paper.

6. **Stale P1a/P1 comments.** `observation.rs:63–64` says edited reuse is
   “deliberately unavailable until ... (P1)”; `edit.rs:487` says activation
   “remains unavailable in P1a”; `io.rs:1270` says “P1a typed runtime helper”.
   P2 activates this path. Docs only; update before final handoff.

7. **Date-policy proof was not in the packet.** The four ModDate tests use the
   default date policy. I independently ran them with
   `SOURCE_DATE_EPOCH=1600000000 FORCE_SOURCE_DATE=1`; all four passed. The
   implementation's date policy is session-bound (same-session admission plus
   captured env), so I found no source bug, but retain this control or add a
   test to cover “actual epoch/date-policy” explicitly.

## Residual limits (unchanged from packet/root scope)

- Private fixed-clock/captured-terminal/closed-stdin serial Session, one job,
  single-link covered outputs; no race-free, crash-atomic or auth guarantee.
- No public API/editor/performance/corpus/schema claim; schema33 unchanged.
- Normal-aux fixture has no explicit everyjob/prefix marker; equality and
  existing continuation tests cover it, not a marker-count proof.
- Real-02010: one edited pass from old C; repeated real-paper editing and
  arbitrary-paper aux stability are not claimed.
- A new scalar probe on a captured own/aux value is validated strictly against
  the captured observation; this mirrors the existing generic `Stat` behavior
  and was not a P2 new-scope requirement.

## Cleanliness and storage

- Candidate checkout remained clean; no source/worktree modification, commit,
  push or PR. Only reviewer artifacts under
  `/var/tmp/review-field-sensitive-pre-9499eb6e` (≈4.7 MB).
- Root filesystem free after review: `3362787328` B (≈3.13 GiB), above the
  1.5 GiB floor. No cleanup, duplicate target, helper deletion or old-proof
  deletion performed.

## Recommendation

PRE-GO for root-owned repairs of the nonblocking evidence/test/doc items,
then the final native/genuine suite and root Sol HIGH. No source fix is
required by this review.
