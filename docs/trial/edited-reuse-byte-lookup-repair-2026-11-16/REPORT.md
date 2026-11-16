# Byte-aware lookup replay repair

Source/tests: `cf3a3f7220e1be47e7f366e1c921f4e714d978a0`.
Held comparison: `be597fd9939aa7723a9531bc577f5107acac693c`.
Prior affected-invariant review: `/var/tmp/review-tex-file-consistency-be597fd9/REVIEW.md`.

## Finding and repair

The prior review confirmed both original unsafe-publication findings now refuse, but found an unchanged local non-UTF-8 filename selected through suffix fallback falsely refused commit. Actual `FileLayer::find_file_bytes` tries the exact local byte name, then local byte suffix variants; it does not send byte-only names through the lossy Kpse text path. The validator omitted those variants and its late-entry identity block duplicated selection.

`resolve_external_lookup` now replays that policy for both captured observations and continuation receipts. UTF-8 requests retain the fresh complete configured search. Validation returns the selected entry and origin to the late-identity checks, so spelling, origin, canonical target, symlink and inode/link checks use one selection. No ordinary lookup code, receipt budget, content hash, commit poison or publication check was weakened.

The only other source delta is a focused regression and its fixture helper. Cases cover suffix fallback, explicit suffix, exact-name precedence, a byte-named PNG loaded before capture, higher-priority exact-name appearance, and a previously missing byte request gaining a suffix match. The captured-image case exercises the captured readset as well as the continuation path. The helper preserves actual pre-capture source changes when deriving its suffix edit.

## Evidence

- RED: the new test against held production failed with `LookupBecameAbsent` on the stable suffix case (`red.log`).
- GREEN: all **35 focused edit tests passed**, no failures (`focused.log`). All ran with the retained genuine format, not format-missing skips.
- Final native suite: **687 passed / 0 failed / 66 ignored**, 25 result sections, exit 0; exactly the held 686/0/66 plus one new test. Accounting is recorded in `suite-summary.json` and `full-suite.log`. `LRS_SNAPSHOT_PROOF=1` activates all seven genuine snapshot proofs; the separate six-case session campaign requires its own switch and is not claimed by this run.
- The reviewer's two filesystem-only image reproductions, suffixless and explicit-suffix, each passed the existing real clean-oracle/output-publication assertion on the new frozen helper. Original stable font A/B and stable miss also passed. These are five passing semantic executions.
- All four original negative semantic controls still refused: retarget → `LookupPathChanged`; canonical content change → `LateResourceChanged`; outside-root appearance → `AbsenceBecamePresent`; new external package → `UnreceiptedExternalLookup`. Durable file names and SHA-256 inventories before/after each refusal were identical. A negative script intentionally reaches the old test's success assertion and panics; its GDB exit status is not a passing test. Typed refusal plus output preservation is the evidence.

`semantic-summary.json` records all nine controls. Scripts and logs are retained here; full before/after trees remain under `/var/tmp/lrs-byte-lookup-fix-2026-11-16/repro`. A passing positive compares against `clean_run`'s in-memory expected artifact map and terminal. The oracle directory's durable output files are still its old copied baseline because `clean_run` does not commit; do not mistake those files for the expected map.

Frozen helper: `/var/tmp/lrs-byte-lookup-fix-2026-11-16/helpers/lrs_vm-libtest-byte-fix`, **100702512 B**, SHA-256 `c31fa15518ac062370afe4943630725fa32ed473a696a6c67f4d4f20427c6c18`, **393 named tests**. Source is pinned in `helper-pin.json`; the actual test list is retained next to the helper. Retained format SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` is unchanged.

Commands used the one canonical target, `CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp`, TinyTeX on PATH, `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C`. No diagnostic stamps or production instrumentation were added. No ordinary/corpus/reference/format/timing campaign was repeated for this validator-only change.

## Storage and disposition

Before builds, with no active writers, root removed only inactive target-nfss/hpack-fix-target compiler rlib/rmeta intermediates: **633136845 B** reclaimed; **96 retained executable/format hashes unchanged** (`cache-maintenance.json`). No source/history/proof/helper/format was deleted or overwritten. Canonical target was not cleaned. Free space after helper freeze was about 2.3 GiB, above the 1.5 GiB stop line.

No self-GO. This small repair requires one independent focused Sol HIGH recheck before feature acceptance. Reviewed trial stays **635/0/66**, schema 33; the complete edited-reuse feature remains unmerged. Existing private fixed-clock profile limits, no race-free filesystem or crash-atomic claim, corpus 106 verified + accepted 14505/08149 and font-six-only deferral remain unchanged. No public API/editor/performance claim, PR, Arena use or paid engineering delegate.
