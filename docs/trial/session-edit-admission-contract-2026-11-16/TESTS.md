# Recommended tests: red first, then green

Status: test design only; nothing in this slice was built or run.  Keep this to
**one new focused test module** plus a few small fixture helpers, not a giant
manifest.  Suggested file:
`crates/lrs-vm/src/session/edit_admission_tests.rs`, registered from
`session/mod.rs` like the existing `snapshot_tests`.

Reuse the existing snapshot harness (`open_session`, `start`, fresh
byte/metadata-preserving baseline copies, `record_files`, artifact/terminal
comparison) and the retained plain/hyperref fixtures.  Heavy rows remain gated
by `LRS_SNAPSHOT_PROOF=1`; ordinary rows run with the focused suite.

## Fixture shapes (small)

1. **PLAIN** — existing two-page deterministic article, disk source, no
   images/packages beyond the format, edit after a late marker.
2. **A** — existing hyperref + PNG/JPEG + imported PDF pass-2 fixture
   (`docs/trial/unread-suffix-snapshot-2026-11-16/fixture/case-a`) for image,
   import, package and two-owned-output coverage.  Reuse; do not add a corpus.
3. **AUXOUT** — tiny plain pass-2 fixture that opens aux/out and then computes
   `\pdffilesize`/`\pdfmdfivesum` on them, to test input baseline vs
   owned-output phase without a large document.
4. **LOOKUP** — tiny fixture with one successful tree lookup, one recorded
   absence, and one casefold-sensitive local name; synthetic scratch files only.

## Red tests (name → expected diagnostic)

### Positive exactness

1. `edit_plain_disk_endpreamble_matches_clean_from_identical_baseline`
   - Capture at `EndPreamble`; copy the exact baseline twice; edit only the
     unread suffix in one copy; run a clean edited compile from the second
     copy; admit/continue the snapshot branch.
   - Assert: full log, PDF, every named output and terminal bytes equal the
     clean edited run; prefix artifacts are byte prefixes; original snapshot
     fingerprint unchanged.
2. `edit_plain_disk_after_first_shipout_matches_clean_from_identical_baseline`
   - Same at `AfterFirstShipout`; the current input may be a macro.  Assert the
     pending token is dispatched once and no startup/prefix is replayed.
3. `edit_memory_source_rewrites_overlay_and_reread_is_consistent`
   - Memory `SourceInput`; edit its unread suffix; branch later opens/reads the
     main file by name; the read must see the admitted edited raw bytes (via
     the updated read-only overlay), not the old bytes or disk.  Compare with a
     clean memory-source edited run.
4. `edit_double_admission_from_one_snapshot_is_independent`
   - Admit two different suffix edits from the same snapshot; both match their
     clean oracles; snapshot digest and a third branch remain exact; run the
     second admission after the first branch finishes/discards.

### Prefix / cursor / raw utilities

5. `edit_negative_consumed_prefix_edit_refused`
   - Mutate any byte in `[..raw_prefix_len]`, including LF/CRLF and trailing
     spaces; expect `PrefixOrBufferedLineChanged`; snapshot and output overlay
     unchanged.
6. `edit_negative_buffered_line_and_endlinechar_refused`
   - Change the current buffered line or `\endlinechar`; expect
     `BufferedLineChanged` / `EndLineCharChanged`; no branch effect.
7. `edit_negative_main_raw_utility_refused`
   - Separate rows for `\pdffilesize`, `\pdffilemoddate`,
     `\pdfmdfivesum file` and `\pdffiledump` on the main source before capture;
     expect `MainSourceObservedByRawUtility` (distinct per utility in the
     detail), not a path exemption.
8. `edit_negative_second_main_read_refused`
   - A second `\input`/`\openin` of the main source before capture; expect
     `SecondMainSourceOccurrence`; no admission.

### External inputs and search

9. `edit_negative_external_content_change_refused`
   - Rewrite a package, image, imported PDF, TFM/map/Type1/Enc/VF and a
     `\pdfobj file` input with the **same length and mtime** as the captured
     file; expect `ExternalInputChanged` with the target and old/new SHA.  This
     proves content hashing, not a len/mtime shortcut.
10. `edit_negative_missing_to_present_and_shadowing_refused`
    - (a) a captured absent lookup becomes present; (b) a new local file
      shadows a previously resolved DB/disk path; (c) a casefold variant
      appears with a different canonical identity.  Expect distinct
      `AbsenceBecamePresent`, `LookupPathChanged`, `CasefoldShadowChanged`.
11. `edit_negative_source_overlay_vs_disk_confusion_refused`
    - Memory main source with a same-spelled disk file that differs; ensure
      admission uses the overlay bytes, never disk, and refuses an ambiguous
      output/source alias.  Also a disk main source with an attempt output
      overlay at the same canonical id: expect `MainSourceShadowedByOutput`.
12. `edit_local_baseline_future_read_and_new_file`
    - A local image/package not yet read at capture: unchanged entry may be
      read later under the local baseline and must match the clean edited run;
      add/modify/remove the local file (same len/mtime rewrite included) and
      expect `LocalBaselineChanged`.  An unobserved outside-root file read
      expects `UnreceiptedExternalInput`.
13. `edit_resolver_memo_does_not_leak_between_branches`
    - Pre-warm a negative/memo lookup in attempt 1; create the file; admit a
      branch from snapshot A and another from snapshot B.  With the private
      fresh memo view, the new file is seen/revalidated (or both refuse
      consistently); the session resolver's memo state is not mutated by a
      branch.  Expect no cross-branch answer.

### Owned outputs, aux/out and publication

14. `edit_auxout_input_baseline_vs_owned_output_receipt`
    - Genuine pass-2 run: size/hash aux and out **before** `\openout`
      (`AuxInputBaseline`), then again after writes (`OwnedOutput{generation}`).
      Admission and continuation must keep both versions distinct; clean edited
      compile must match the branch exactly, including the new output prefix.
15. `edit_negative_aux_alias_or_retarget_refused`
    - Aux/out/main sharing a symlink or hardlink alias, and an external
      symlink retarget between capture and admission: expect
      `OutputAliasRefused` / `TargetIdentityChanged`.  Post-capture commit
      preflight must still refuse a retarget after admission.
16. `edit_external_change_after_admission_poisons_commit`
    - Admit successfully, mutate an observed external file, continue; expect
      the branch may run diagnostically but `commit()` returns
      `CommitError::EditEpochChanged` before any durable write; the pass
      baseline and snapshot are byte-identical afterwards.

### Published baseline / immutability

17. `edit_published_baseline_change_refused_and_outputs_untouched`
    - After capture, change committed pass-1 aux/out/log bytes; expect
      admission refusal with the affected role/path.  A refused admission must
      not publish or truncate anything; a `discard()` leaves the durable
      inventory exact.
18. `edit_stale_allowed_cache_is_not_a_proof`
    - Warm font/image/import/input-stream caches before capture; change the
      backing external file with same length/mtime; expect refusal from the
      readset before the cache can answer.  Repeated with a changed
      `\openin` stream target alias.
19. `edit_clean_vs_branch_from_identical_baselines_terminal_and_prefix`
    - One combined assertion for each positive boundary: log/PDF/aux/out full
      bytes; terminal exact; captured log/aux/out prefixes are literal byte
      prefixes; no startup banner, `\everyjob`, page-1 text or local-package
      marker replayed.

## Green criteria / settling

- Red first: each negative test must fail against a deliberately permissive
  admission with the expected **typed diagnostic**, not a panic, a silent
  success, or a generic clean-compile mismatch.
- Green: positives are byte-exact against a clean edited session compile from
  the same fresh copy; negatives leave the snapshot fingerprint, paused
  original and durable inventory unchanged.
- Keep the heavy A/02010 rows gated exactly like the snapshot proof suite; the
  focused PLAIN/AUXOUT/LOOKUP rows must run in the ordinary focused suite.
- Do not turn these into a manifest bureaucracy: one test module, a small
  `assert_edit_refused` helper, and the existing artifact/terminal helpers are
  sufficient.
- No corpus, timing, format-build or gate run is proposed.  A later
  implementation may add one retained-fixture proof row per boundary, but that
  is evidence, not this contract.
