# Final independent correctness/evidence review: GO

Candidate: `4ce1b6d042972c5bb1485c33315018ee5f14a100`.
Source: `37581f6275e60231fcc604b4dde385f79a11d990`.
Base: `03e60face2a4ceafb6f4de38ef881b2469d7a988`.
Reviewer: Sol HIGH, one independent review; no children or other model calls.
Started actual UTC: 2026-11-16 20:48:16. Completed: 2026-11-16 20:53:45 UTC.

**GO, scoped strictly to this source-line digest optimization.** No blocking source-correctness or final-campaign evidence defect found. Two nonblocking evidence corrections are described below. This verdict neither extends the private edit contract nor approves an editor, ordinary compilation speed claim, pool, schema, or unrelated foundation work.

## Findings and requested owner actions

### LOW — duplicate detection runs after duplicates have been overwritten

Location: [analyze.py:51](/home/philip/.t3/worktrees/latex-rs/t3-96b6aa5d-278b6e468d282859/docs/trial/line-digest-streaming-2026-11-16/scripts/analyze.py:51), especially lines 51–60; the report's pre-review repair list incorrectly says duplicate keys are rejected.

`rows[(row, sample)][variant] = values` overwrites an earlier identical key. Iterating the resulting dictionary keys cannot then find duplicates. A bad earlier equality flag can disappear behind a later passing row.

Independent reproduction: [duplicate-input.tsv](/var/tmp/review-line-digest-4ce1b6d0/duplicate-input.tsv) contains two otherwise valid rows with the same variant/row/sample, first `artifacts_equal=false`, then `true`. Calling the supplied `read()` accepts both and returns only the latter. Result recorded in [duplicate-repro.txt](/var/tmp/review-line-digest-4ce1b6d0/duplicate-repro.txt). For a reproduction without import side effects, evaluate the script with `runpy.run_path(path)` and call the returned `read` on this fixture.

Owner action: detect the canonical key before assignment (including row aliases), reject repeats, and correct the report's assertion. No timing rerun is needed for the present packet: I independently checked the raw records before dictionary insertion. Each final primary and replica contains exactly 54 distinct keys and exactly the required three rows × nine samples × two variants. All raw flags and digests pass. This defect is therefore nonblocking for this candidate, but should be repaired before this script is reused as an evidence gate.

### LOW — bundled top-level metadata stdout is stale

Location: [evidence/meta-candidate.log:5](/home/philip/.t3/worktrees/latex-rs/t3-96b6aa5d-278b6e468d282859/docs/trial/line-digest-streaming-2026-11-16/evidence/meta-candidate.log:5).

This bundled log says `411 filtered out`, i.e. a 412-test executable, while the final release candidate has 413 tests (411 feature tests plus two temporary measurement tests). The retained final-primary metadata stdout at `/var/tmp/lrs-line-digest-2026-11-16/final-primary/meta-candidate.log:5` correctly says `412 filtered out`. The bundled top-level log appears to be the pre-final version left outside the historical directory.

Owner action: label the stale stdout historical or package the correct final stdout, updating the manifest if packaging changes. Do not rewrite old raw evidence. This is nonblocking: both bundled final campaign `meta.tsv` files explicitly name the correct final executable SHA; I independently hashed and listed that retained executable and confirmed 413 names, including the final normalized-raw refusal test. The final campaign sample counts, warmups and arithmetic are valid independently of this stale stdout.

## Source correctness and applicability

Read the compact manager notes first, followed by REPORT, CONTRACT, PLAN and REPRO from the exact candidate. My own checkout remained at `84d9c0def952f8ec2a8a0c60b06a1696e69d007b`; I inspected the clean candidate directly at `/home/philip/.t3/worktrees/latex-rs/t3-96b6aa5d-278b6e468d282859` and via Git objects. Candidate and source have identical crates trees. Only four crates files differ from the base: two production files and two test files. The production patch is byte-identical to the actual base-to-source crates diff, SHA `e2db83d28df75407dfce3cdb1f103a798e723b03c4c2d40f762a085f84405bea`.

At [observation.rs:790](/home/philip/.t3/worktrees/latex-rs/t3-96b6aa5d-278b6e468d282859/crates/lrs-vm/src/session/observation.rs:790), the borrowed scanner is an exact identity specialization of the unchanged `host::split_lines(raw, true, identity)` followed by `translated_lines_sha256`:

- Only raw LF terminates a line. One immediately preceding CR is removed before ASCII `0x20` trimming; CR followed by a space survives CR removal. Unterminated CR survives.
- Partial EOF is counted based on raw nonemptiness before trimming, so all-space partial input still contributes a blank line. Empty input contributes one blank line. A final LF contributes no additional trailing line.
- Tabs, NUL, BOM and high bytes remain content. No decoding, translation, or end-line-character insertion occurs.
- Every resulting slice contributes `(length as u64).to_le_bytes()` followed by its bytes. The separate count matches the old bank length. The same sha2 SHA-256 primitive underlies the old aggregate hash and new incremental hash. Chunking changes no framed bytes.
- Slice endpoints remain within raw bounds, and count is bounded by raw length (except the explicit empty-file singleton). No per-line or aggregate framing allocation is present.

At [edit.rs:758](/home/philip/.t3/worktrees/latex-rs/t3-96b6aa5d-278b6e468d282859/crates/lrs-vm/src/session/edit.rs:758), only the non-main disk `SourceOpen` branch of `validate_readset` consumes the helper. The removed local translation table was explicitly identity. Main-source skipping, source/output overlay handling, external identity validation and disk read remain unchanged. Actual raw SHA comparison still precedes count/digest comparison; categories remain `ExternalSourceChanged` then `ExternalSourceLinesChanged`. Computing the digest even when count is wrong changes no returned result or mismatch precedence.

The remainder of `validate_readset`, resolver/fresh memo view, local-baseline checks, admission, receipt capture, guard installation, late lookup/resource validation and commit validation are unchanged by the diff. `EditGuard::revalidate` still finishes with full `validate_readset` replay; the existing identity-xord restriction at capture remains. No input-reader, ordinary execution path, public API, capsule, schema, receipt layout or limit change was found. The helper has no cross-phase cache or raw-equality shortcut.

## Independent executions

Before execution I independently checked the frozen debug helper: 101,598,392 bytes, SHA `f64d15b3fb184e5ad01f6044902c456d711df5342bcd57560f4dcc528f9e2fd4`, 411 listed tests. Retained format SHA also matches `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

**15 independently executed tests passed, none failed/ignored or reported skipping.** Each invocation selected one exact test. No builds, benchmark runs or full-suite reruns. Environment: unique `TMPDIR=/var/tmp/review-line-digest-4ce1b6d0/fixtures`, TinyTeX on PATH, `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LRS_SNAPSHOT_PROOF=1`. Fixture names additionally include PID/counter. Tests use the retained genuine format.

The six new tests exercise structured byte edges, exhaustive short combinations, seeded buffers, normalization distinctions, both forged expected facts against the real readset validator, and a metadata-preserving raw rewrite whose normalized facts remain equal. Existing neighbours cover independent edits from one immutable snapshot, prefix refusal, external byte changes at admission and commit, negative lookup changes, actual-byte local-read guards, byte filename/suffix precedence, and cached-image mutation at commit. One genuine hyperref pass-2 image/import edited continuation and commit supplies a representative broader source-file workload, without repeating the broad campaign.

Exact executed names (prefixes retained):

- `session::edit_admission_tests::edit_negative_forged_expected_line_facts_refused_with_identical_raw` — PASS ([log 01](/var/tmp/review-line-digest-4ce1b6d0/test-01.log)).
- `session::edit_admission_tests::edit_negative_raw_change_that_normalises_to_same_lines_refused` — PASS ([log 02](/var/tmp/review-line-digest-4ce1b6d0/test-02.log)).
- `session::observation_tests::identity_line_facts_distinguish_behaviour_that_trimming_normalises` — PASS ([log 03](/var/tmp/review-line-digest-4ce1b6d0/test-03.log)).
- `session::observation_tests::identity_line_facts_match_all_short_byte_combinations` — PASS ([log 04](/var/tmp/review-line-digest-4ce1b6d0/test-04.log)).
- `session::observation_tests::identity_line_facts_match_deterministic_arbitrary_buffers` — PASS ([log 05](/var/tmp/review-line-digest-4ce1b6d0/test-05.log)).
- `session::observation_tests::identity_line_facts_match_split_lines_and_framed_digest_edges` — PASS ([log 06](/var/tmp/review-line-digest-4ce1b6d0/test-06.log)).
- `session::edit_admission_tests::edit_plain_disk_after_first_shipout_matches_clean` — PASS ([log 07](/var/tmp/review-line-digest-4ce1b6d0/test-07.log)).
- `session::edit_admission_tests::edit_negative_consumed_prefix_or_buffered_line_changed` — PASS ([log 08](/var/tmp/review-line-digest-4ce1b6d0/test-08.log)).
- `session::edit_admission_tests::edit_negative_same_len_mtime_external_rewrite_refused` — PASS ([log 09](/var/tmp/review-line-digest-4ce1b6d0/test-09.log)).
- `session::edit_admission_tests::edit_negative_post_admission_external_change_poisons_commit` — PASS ([log 10](/var/tmp/review-line-digest-4ce1b6d0/test-10.log)).
- `session::edit_admission_tests::edit_negative_lookup_absence_became_present` — PASS ([log 11](/var/tmp/review-line-digest-4ce1b6d0/test-11.log)).
- `session::edit_admission_tests::edit_guard_local_read_binds_actual_returned_bytes` — PASS ([log 12](/var/tmp/review-line-digest-4ce1b6d0/test-12.log)).
- `session::edit_admission_tests::edit_review_byte_suffix_selection_matches_runtime_and_preserves_precedence` — PASS ([log 13](/var/tmp/review-line-digest-4ce1b6d0/test-13.log)).
- `session::edit_admission_tests::edit_negative_post_admission_cached_image_change_poisons_commit` — PASS ([log 14](/var/tmp/review-line-digest-4ce1b6d0/test-14.log)).
- `session::edit_admission_tests::edit_hyperref_case_a_after_first_shipout_matches_clean_pass2` — PASS ([log 15](/var/tmp/review-line-digest-4ce1b6d0/test-15.log)).

## Independent evidence checks versus supplied results

[Independent checks](/var/tmp/review-line-digest-4ce1b6d0/independent-evidence-checks.txt) and [additional checks](/var/tmp/review-line-digest-4ce1b6d0/additional-checks.txt) record the arithmetic, identities and raw checks. Fresh in-memory `git archive` of the exact candidate verifies all 30/30 manifest entries. Exact helper and call-site source-tail spans match the packet hashes. Final release helpers independently match their supplied sizes and SHAs: baseline 9,223,096 bytes / `5ad055edcda9aed1751cf6901ecab6b86eb37be957aa81a3793a3d39c299f639`; candidate 9,247,680 bytes / `90cffe63525fd9b4dcdaa4ba173588a371c67156f325d15884ca9e5fe57aa8aa`. Listing yields 407 and 413 tests respectively. I did not execute either timing helper.

Both final campaigns contain all 54 unique raw records, including two warmup pairs and seven measured pairs per workload. All four equality flags on every row are true, both artifact/terminal digests match their clean oracle, and e2e equals the sum of the four measured phases. Each workload has identical artifact and terminal digests across all 18 variant/sample rows; captured page counts are 1/25/1. I recomputed medians directly from samples 2–8:

| Gate | Primary | Replica | Required |
|---|---:|---:|---:|
| Hyperref difference-of-medians gain | 16.593409612% | 18.431333839% | ≥5% |
| Page-25 difference-of-medians delta | 6.140704 ms | 5.974140 ms | ≥2 ms |
| Plain median regression | −3.677997141% | −2.165099129% | ≤1.5% |

All legs pass. The paired primary page-25 median delta is **5.218596 ms**, not the 6.140704 ms gate value; the report labels these separately. The replica paired page-25 delta is 5.720196 ms. No threshold rescue is required under either summary's direction.

I inspected the retained measurement patch: same harness, real post-capture disk edit, tracked session/snapshot, clean edited in-memory artifact and terminal oracle, preserved non-main byte/metadata inventory, admission + instantiate + continuation + commit phase timers, checks outside the intervals, and final durable publication assertions. The declared e2e statistic is a **sum of measured phase intervals**, with artifact/inventory checks between continuation and commit excluded; these checks warm caches. This supports the stated private warm-cache guarded-edit claim only. Temporary instrumentation is absent from the candidate crates tree. Allocation evidence matches the retained final probe record and checks equal old/new facts before reporting 0 candidate allocations; it is an allocation-site result, not a timing attribution measurement.

I independently summed the **supplied** full-suite log: 25 result sections, **705 passed / 0 failed / 66 ignored**; lrs-vm unit accounting is 370 passed + 41 ignored = 411 names. The full genuine snapshot proofs and their `LRS_SNAPSHOT_PROOF=1` execution are supplied owner/root evidence, not a new full-suite execution by this reviewer. I inspected the named heavy proof results and their gating source; plain/hyperref/02010 entries are present, including the long-running 02010 result. I have not independently reconstructed every full-suite environment or artifact from a new run. No extra suite is requested.

Prebuild records are explicitly superseded/historical in the report and packet layout; they were not used for this GO. The rebuilt helper identities, final primary/replica raw rows, production patch and current source are mutually consistent, apart from the stale standalone metadata stdout noted above. This review is the independent final check after the DS pre-review repairs; it does not treat that pre-review as approval of the rebuilt evidence.

## Limits and handoff

No new speed/editor claim, general corpus conclusion, ordinary-path acceleration, race-free filesystem or crash-atomic publication assurance follows from this review. Build-source provenance ultimately rests on the retained source/patch/build records and binary pins; I verified their consistency, not a reproducible rebuild. No compiler, format generator, full-suite campaign, timing campaign, PR, push, checkout creation/switch or other agent was run. No source correction was made. A Python import briefly emitted a reviewer-created bytecode cache in the candidate scripts directory; I removed only that new cache immediately after identifying its creation time. Source and supplied evidence were untouched. Final status checks show both checkouts clean at their original heads; the debug helper SHA was rechecked unchanged after execution.

Manager handoff: **GO for exact `4ce1b6d042972c5bb1485c33315018ee5f14a100`, scoped to the optimization.** Fifteen independent focused tests pass; final raw gates and supplied full-suite accounting reconcile. Repair the two low-priority evidence issues before reusing the evidence tooling; neither requires rebenchmarking or holds this source change. No self-fix performed.
