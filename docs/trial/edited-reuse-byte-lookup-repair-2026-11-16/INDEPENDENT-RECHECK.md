# Focused local TeX filename selection recheck — GO

Exact candidate: `a3dbf368b58580bfab5eb686b87c40d5e8fd9364`.
Source/tests: `cf3a3f7220e1be47e7f366e1c921f4e714d978a0`.
Held comparison: `be597fd9939aa7723a9531bc577f5107acac693c`.

**Scoped GO. No material correctness finding remains in this focused recheck.** The unchanged byte-only local suffix selection that blocked the held candidate now commits correctly. The shared resolver matches FileLayer's external lookup policy, retains complete fresh UTF-8 search, and preserves continuation entry identity and output refusal checks.

This decision applies only to the existing private fixed-clock edited-reuse profile and this exact candidate. Source remains unmerged. It gives no general editor, public API, performance, corpus, race-free filesystem, or crash-atomic publication approval.

## Pins and source examined

Read the prior independent HOLD review and the candidate repair REPORT before reviewing the actual two-file production/test delta. The candidate and source/test commit have the identical `crates` tree `bd63056cc2dc0829352682e3c4704ca39bcae5ae`. The actual two-file diff against held byte-matches the supplied source-diff.patch, SHA-256 `05cdd8c9d69439e85d1d3946a42aa1d58ec1eb88f367a1fd113f532e72a9b86f`. Manager documentation also changes in history; no additional crate change is hidden there. See [source verification](/var/tmp/review-byte-lookup-a3dbf368/source-verification.json) and [actual delta](/var/tmp/review-byte-lookup-a3dbf368/actual-source-diff.patch).

Before executing tests, independently verified:

- Frozen helper `/var/tmp/lrs-byte-lookup-fix-2026-11-16/helpers/lrs_vm-libtest-byte-fix`: **100702512 bytes**, SHA-256 `c31fa15518ac062370afe4943630725fa32ed473a696a6c67f4d4f20427c6c18`, **393 named tests**.
- Genuine retained `pdflatex.lfmt`: SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

Evidence: [pins.json](/var/tmp/review-byte-lookup-a3dbf368/pins.json), [test list](/var/tmp/review-byte-lookup-a3dbf368/test-list.txt). No compilation was performed; executable provenance beyond the matching supplied pin is supplied build provenance, not an independent rebuild.

## Correctness assessment

`edit.rs:934–975` now implements the external part of `io.rs:680–889`:

1. Test the exact spelling under the captured cwd using the same readable-input predicate.
2. For non-UTF-8 requests, test the same `host::byte_name_variants` in the same order under that cwd, then return absent. These names never reach Kpse's lossy text conversion.
3. For UTF-8 requests, preserve configured search through `find_with_origin`, resolve returned relative paths under captured cwd, and apply the same readability filter. Local suffix probing does not jump ahead of configured UTF-8 search.

Both captured `Observation::Lookup` validation and late receipt validation call this resolver. A fresh memo view retains the captured immutable resolver configuration/database policy and clears volatile directory/negative caches, so a new outside-root UTF-8 search match still invalidates a previous miss. Origin is now checked in the common validator as well as in late validation.

`validate_lookup_observation` returns its selected entry and origin to `validate_late_lookup` (`edit.rs:1016–1055`). The late check compares entry spelling, origin, canonical followed target and raw final symlink against the receipt, then checks device/inode and link count. It no longer performs a second potentially different selection. Equal-content inode replacement and a higher-priority spelling aliasing the same canonical target still refuse. Intermediate symlink retargeting and second aliases remain covered.

The positive target-less branch is not a production observation shape: `record_lookup` produces either `(Some(origin), Some(target), absence=false)` or `(None, None, absence=true)`; guard receipts derive absence from `target.is_none()`. Overlay observations return early and overlay lookups are excluded from late receipts. External replay intentionally excludes attempt-owned overlays, matching the existing design.

Content hashes, captured readset/local baseline, receipt budgets, sticky poison and resource policy are unchanged. FileLayer commit revalidates before preflight and any durable publication. No test was removed or weakened. The fixture helper now derives its edit from the actual prepared source, preserving the pre-capture image prefix needed by the captured-observation regression.

## Independently executed coverage

All execution used TinyTeX on PATH and explicit `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C TMPDIR=/var/tmp`, normal stack, with the pinned genuine format available. Supplied scripts were copied into this review directory before execution; only the copies were adapted. All runs completed.

| Focused execution | Result |
| --- | --- |
| Entire edit-admission module | **35 passed / 0 failed**, 120.58 s |
| Observation producer tests (`session::observation_tests::`) | **13 passed / 0 failed** |
| Ordinary UTF-8/byte lookup precedence control | **1 passed / 0 failed** |
| New six-case byte regression rerun with search/lossy-name decoys inserted before capture | **1 passed / 0 failed** |

Logs: [edit tests](/var/tmp/review-byte-lookup-a3dbf368/edit-tests.log), [observation tests](/var/tmp/review-byte-lookup-a3dbf368/observation-tests.log), [ordinary lookup](/var/tmp/review-byte-lookup-a3dbf368/ordinary-lookup-control.log), [decoy regression](/var/tmp/review-byte-lookup-a3dbf368/byte-policy-decoys.log). The decoy run inserted a raw-byte suffixed file into the configured external search root and a local UTF-8 U+FFFD filename in each case. The missing raw-byte request still remained absent until its actual local byte suffix appeared; stable raw selections were not displaced by decoys.

The six-case regression covers stable suffix fallback, explicit suffix, exact precedence, a pre-capture PNG, higher-priority exact-name appearance and a miss gaining a suffix match. Its direct FileLayer seam has no dirty output publication. The independent semantic probes below additionally exercise genuine parsing, continuation and dirty output commit.

### Primary semantic probes: 21 executions

**Nine positive executions passed the existing clean-run terminal and exact in-memory expected artifact publication assertions:**

- Byte PNG: suffixless request; explicit suffix; image loaded before capture and again in the unread suffix; exact bare PNG winning over an invalid suffixed PNG.
- Original stable font A, stable font B and stable new relative miss.
- Two stable font aliases; a new lower-priority font search result.

The pre-capture image probe preserves the same image prefix in baseline, clean oracle and edited run, so it exercises captured observations as well as continuation receipts. Positive expected outputs come from `clean_run`'s in-memory artifact map. The oracle directory's durable outputs remain its copied old baseline; they are not the expected edited outputs. I separately verified this accounting and that the edited published PDFs differ from the old durable baseline for all four byte-image positives: [positive accounting](/var/tmp/review-byte-lookup-a3dbf368/positive-oracle-accounting.json).

**Twelve negative executions produced the expected typed refusal and retained identical durable run-file names and SHA-256 inventories:**

| Mutation/control | Typed reason |
| --- | --- |
| Original late font retarget | `LookupPathChanged` |
| Original canonical font byte change | `LateResourceChanged` |
| Original relative miss gains an outside-root search result | `AbsenceBecamePresent` |
| Original preexisting unreceipted external TeX positive | `UnreceiptedExternalLookup` |
| Retarget only the second font alias | `LookupPathChanged` |
| Retarget font to equal bytes at another canonical file | `LookupPathChanged` |
| Replace font with equal bytes at a new inode | `TargetIdentityChanged` |
| Higher-priority UTF-8 font entry aliases the same canonical file | `LateLookupIdentityChanged` |
| Retarget intermediate font directory symlink | `LookupPathChanged` |
| Add exact bare byte-name symlink to the same selected suffixed PNG | `LateLookupIdentityChanged` |
| Replace selected byte PNG with equal bytes at a new inode | `TargetIdentityChanged` |
| Add hard link to selected byte PNG | `TargetIdentityChanged` |

These negative scripts intentionally panic at the original test's old success assertion. Their libtest result is **0 passed / 1 failed**, not a passing test, and GDB's shell exit status is not a verdict. The evidence is the typed `EditEpochChanged` reason plus independent before/after inventories of the retained fixtures. See [all 21 primary cases](/var/tmp/review-byte-lookup-a3dbf368/primary-semantic-summary.json), [original and font neighbors](/var/tmp/review-byte-lookup-a3dbf368/independent-summary.json), [byte neighbors](/var/tmp/review-byte-lookup-a3dbf368/byte-neighbor-summary.json), individual named logs and `*-precommit` / `*-verified-after` directories here.

### Exploratory evidence kept separate

An extra `\IfFileExists{byte-^^ff}` probe passed unchanged and refused local suffix appearance with `AbsenceBecamePresent` and unchanged files. An exploratory expectation that a raw-byte file in an external search root would remain absent was unsuitable: this primitive also traverses text lookup (`scan_file_name` decodes lossily and `open_or_close_in` uses `find_file_io`), rather than isolating the raw-byte image/FileLayer seam. It refused `UnreceiptedExternalLookup` before the commit-validation breakpoint. Its old durable PDF/log/aux files remain identical to baseline. The runner deliberately stopped on that incorrect success expectation; its subsequent standalone lossy case was not executed. These are excluded from the 21 primary probes and do not demonstrate a candidate regression. Evidence remains in `byte-miss-*.log`, [exploratory accounting](/var/tmp/review-byte-lookup-a3dbf368/exploratory-outside-accounting.json), and `byte-miss-summary.json`. The separate six-case direct FileLayer decoy run above tests the intended byte-only policy without this primitive ambiguity.

## Supplied coverage, not independently rerun

The supplied final suite reports **687 passed / 0 failed / 66 ignored** across **25 result sections**, with `LRS_SNAPSHOT_PROOF=1`, and focused **35/0**. I independently parsed the 25 full-log result sections and verified the retained full-log SHA-256 `ba515cd36e7299fddf5e6e7161c8edf3cce30e0cb6339ba186bb5f3639c7b979`. The proof-switch setting is supplied command/provenance evidence; it is not printed in the full log and I did not rerun that campaign. See [supplied log accounting](/var/tmp/review-byte-lookup-a3dbf368/supplied-suite-verification.json). The supplied RED build and archive/build provenance were not independently repeated. No broad suite, corpus, benchmark or format campaign was executed.

## Preservation and disposition

Checkout was clean before and after review: [status](/var/tmp/review-byte-lookup-a3dbf368/checkout-status.txt). No source/test edits, compilation, cleanup, children, commits, pushes, PRs or merge actions. Original supplied helpers, scripts and evidence were preserved. Review artifacts and retained disposable semantic fixtures are under `/var/tmp`; tests performed only their normal fixture lifecycle. No review-started test or GDB run remains active.

The prior P2 stable byte-suffix regression is repaired, and the two original unsafe-publication cases remain refused. Accept this focused repair for the existing private profile; keep broader feature acceptance and publication claims outside this review.
