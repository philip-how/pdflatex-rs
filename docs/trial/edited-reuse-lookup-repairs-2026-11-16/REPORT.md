# Edited-reuse late lookup repairs

The final HIGH review held `c3fd5968` on two P1 commit defects. Root repaired them directly on `t3/edit-admission-preparation`, source/tests `1c1e584514871b78d2a812f498f53b25599f9bfb`. This is not a self-GO; a new independent affected-invariant recheck remains required. Trial still contains the reviewed635/0/66 snapshot core.

Original review and semantic probes remain untouched at `/var/tmp/review-edited-reuse-c3fd5968/REVIEW.md`. All original feature/P0 evidence remains unchanged.

## Code change

Every continuation external lookup now receives a separate bounded `LateLookup` receipt carrying raw request bytes, format, origin, full target/entry identity and absence. Overlay-only lookups stay internal. Receipts are not deduplicated by canonical resource id: two requests selecting the same font retain independent lookup identities. Limit4096 requests/1MiB request bytes; exceeding either poisons the branch, so commit refuses.

Before publication, a fresh private resolver view re-resolves **all** recorded continuation requests across the captured search policy, including new misses. A relative name joined to cwd is no longer treated as sufficient commit evidence of a local-only absence. Positive receipts also require the selected entry spelling/origin, followed canonical path, raw final symlink, inode and link count to match. The existing actual-content hash validation remains in force. Thus same-content retargets, intermediate resolution changes, second aliases and higher-priority search shadows cannot hide behind the old canonical file's unchanged bytes.

Only session/edit.rs and session/edit_admission_tests.rs change; no normal CLI/untracked code path, format/schema, dependency, unsafe or API extension. Existing finite late-resource and captured-readset checks remain; this does not claim concurrent-filesystem atomicity.

## Red and green tests

Two new regression functions were first run against the held production code with the same enabled-observation policy as real edited branches. Both failed because changed lookup state still committed. `regressions-red.log` retains this valid red pair. An earlier exploratory fixture used a disabled ledger and refused its stable symlink read; that invalid setup remains `/var/tmp/lrs-edit-review-red.log` and contributes no red proof.

Final focused edit module: **34 passed / 0 failed** (all32 existing+2 new), including stable resource, retarget, equal-byte retarget, two aliases selecting one canonical font, higher-priority search shadow, stable new relative miss and outside-root appearance. Tests assert durable run inventory unchanged on refusal; stable paths still commit. `focused-edit.log` is the actual output.

Frozen actual final libtest: `/var/tmp/lrs-edit-lookup-repairs-2026-11-16/helpers/lrs_vm-libtest-lookup-repair`,100691696B, SHA-256 `a196ac9557061f86f2ef662ba812e75073b856f2ce8328cdb21e858b2207f21e`,392 named tests. `helper-pin.json` binds the source head. It was frozen after the focused build and before later target reuse; no prior helper was overwritten.

## Original semantic reproductions

Copied original filesystem-only GDB scripts to a separate directory, changing only helper/output paths; the original scripts/artifacts were not overwritten. The scripts do not modify Rust state/instructions/source: they inject scratch fixture text and change symlinks/search files before commit. Root reran all seven original controls with explicit epoch/UTC environment and normal stack.

Three stable controls pass their existing exact-oracle/publish test (font A, font B, absent search result). Four cases refuse before publication: retarget→`LookupPathChanged`; canonical byte change→`LateResourceChanged`; outside-root late appearance→`AbsenceBecamePresent`; preexisting unreceipted outside package→`UnreceiptedExternalLookup`. These negatives intentionally panic at the old test's success expectation; their inferior101 exits are not suite failures or passing test claims. GDB's own exit status is not used as proof. Root independently compared each negative's durable run bytes with the precommit copy and confirmed equality. `verified-summary.json` records all cases; raw before/after trees remain under `/var/tmp/lrs-edit-lookup-repairs-2026-11-16/repro/`.

## Final suite and scope

Full required suite on exact source1c1e5845, with `LRS_SNAPSHOT_PROOF=1` explicitly enabling the genuine snapshot proofs: **686 passed / 0 failed / 66 ignored**,25 result sections. This is held684/0/66 plus the2 new regressions. `full-suite.log` preserves all output. The opt-in six-case campaign remains a no-op; no corpus campaign is claimed. The final canonical libtest SHA matches the frozen helper. No repeated ordinary/corpus/reference/format/timing campaign: only the edited guard path changed. Previously reviewed feature scope and unsupported I/O states remain; no performance or corpus claim. The root-owned metadata fix remains in ancestry.

Storage maintenance eighth record `/var/tmp/latex-rs-cache-maintenance-2026-11-16-eighth.json` removed only inactive compiler rlib/rmeta files after no-writer check;795508475B reclaimed and136 executable/format hashes unchanged. Canonical target reused serially; old source/history/helpers/formats/raw proof preserved.
