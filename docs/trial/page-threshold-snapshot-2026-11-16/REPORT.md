# Private positive shipped-page snapshot boundary — report

Actual UTC 2026-11-16, feature branch `t3/add-page-threshold-snapshots`. Base
`a8e40130663714056fd80afdb883d52731c90b78`; source commits `8bb805fa` and
`cfcd31a0`; contract `de49a3c8`. Reviewed private source before this slice
remained `cf3a3f72` / crates `bd63056cc2dc0829352682e3c4704ca39bcae5ae`,
687/0/66/schema 33. This is a compiled crate-private feature, **not** an
automatic checkpoint policy, public editor, timing result or corpus claim.

## Accepted contract

`ShippedPageTarget` is a checked positive `NonZeroI32` wrapper with a private
field. `SnapshotBoundary::after_shipped_pages(i32)` returns a typed
`SnapshotTargetError::NonPositive` for zero/negative before an attempt is
touched; the new arm is `AfterShippedPages(ShippedPageTarget)`. The existing
`try_run_until` loop pauses at the earliest existing safe top-of-`main_control`
boundary where `vm.total_pages >= requested`. Actual pages may overshoot the
request if one output action ships several pages, so no exact count or
inside-shipout pause is promised; `AttemptStatus.pages` remains the actual
count and the snapshot records the requested target only as its boundary.
Beyond job end the existing non-paused path returns `Finished`, performs normal
finish/file-close/publication, and cannot produce a paused snapshot.

`EndPreamble` and `AfterFirstShipout` are unchanged; target 1 is predicate- and
state-equivalent to `AfterFirstShipout`. Pending token/reswitch dispatch once,
complete typed ownership, admission/prefix/source binding, readset and late
resource receipts, commit poison, immutable snapshot branches and paused-owner
lifecycle are untouched. No ordinary dispatch work, public route, cap, format,
schema, wire or capsule file changed.

Production delta is +54 lines in `crates/lrs-vm/src/session/snapshot.rs` plus a
test-module declaration; all other changes are crate-private tests/helpers and
this packet. See `source-tail.txt`.

## Later-page proof

Retained 27-page 02010 warm-aux template, existing actual end-suffix insertion
after capture, tracked observation session, canonical target debug libtest.
The measured rows exactly match the retained research cursor/prefix values:

| target | actual pages | raw prefix B | file cursor next | edit offset B | unread before edit B | ledger |
|---:|---:|---:|---:|---:|---:|---:|
| 10 | 10 | 46,359 | 708 | 101,552 | 55,193 | 4,166 |
| 20 | 20 | 75,306 | 1,227 | 101,552 | 26,246 | 7,028 |
| 25 | 25 | 92,553 | 1,510 | 101,552 | 8,999 | 8,693 |

All three prefixes are byte/line-bound to the final source and remain before
the edit point; the original source hash and raw length are asserted. The
fixture's exact actual counts are a fixture observation, not an exact-count
promise (comment in the test).

For each target, two distinct edits from the same immutable snapshot match
their clean edited **in-memory** maps (all named outputs and terminal) from the
same frozen pass inputs. The original paused owner then continues to the clean
original output. Union digests from `evidence/exactness.tsv`:

| row | edit 1 expected = branch | edit 2 expected = branch | original owner = expected |
|---|---|---|---|
| 02010 page 10/20/25 | 417,323 B / `12de9b56…299d392d` | 417,466 B / `18b6adf7…43ba89ccb` | 417,256 B / `c59721b6…068ab72` |
| hyperref page 1 | 45,155 B / `42934fae…75b2bb4b` | — | 45,155 B / `27d849db…ab2c3274` |

`evidence/artifacts.tsv` has all 70 per-file name/length/SHA-256 rows; the
verifier checks expected/branch and owner/expected-original equality per file.
The 02010 PDFs have 27 pages. The hyperref pass-2 page-1 control has 2 pages,
at least two image objects, an annotation/link, an open imported PDF at the
checkpoint, `PTEX.FileName (./imported.pdf)`, and a Form XObject.

Uncommitted branch/owner samples leave every non-main durable baseline
byte/mtime/inode/link-count identical (`FileRecord` now includes Unix
`ino`/`nlink`); edit 2 is admitted while durable aux/out still equal the frozen
template. Refusal controls restore the entire baseline metadata-exactly after
the deliberate mutation, so a refused path cannot be read as a changed
baseline.

## Edge and refusal proofs

- Zero and negative: `after_shipped_pages(0)`, `(-7)` and
  `ShippedPageTarget::new(i32::MIN)` return typed `NonPositive`; a live
  `Prepared` attempt stays `Prepared` with no paused state and then runs and
  continues normally.
- Target 1: `AfterFirstShipout` and `AfterShippedPages(1)` produce equal status,
  packed fingerprint, pending token/cursor and full outputs; a refused capture
  at target 1 (active checkpoint guard) leaves the same paused owner usable for
  a later capture and exact continuation.
- Beyond end: target 3 on the 2-page plain fixture returns `Finished` with
  actual pages 2, no `paused_at`, `snapshot()` `NotPaused`, `try_continue()`
  `NotPaused`; durable files are unchanged before commit and normal commit
  publishes the exact clean outputs.
- Page 20 changed consumed prefix: admission refuses
  `PrefixOrBufferedLineChanged`; non-main durables are unchanged and the
  original baseline is restored byte/mtime/inode-exactly.
- Page 20 cached `main.aux` changed after admission: continuation completes to
  27 pages, `commit()` refuses `EditEpochChanged` before publication, the
  deliberately mutated aux is not rewritten, and the owner continues exactly.
- Page 27 read-ahead: actual 27 with prefix 101,567 B past the 101,552 B edit
  point and file line 1,736/1,737; admission refuses
  `PrefixOrBufferedLineChanged` read-only, and the paused owner still finishes
  exactly.
- Multiple-shipout overshoot is **untested**. Two legal synthetic sources
  (nested explicit `\shipout`; custom `\output` shipping two boxes per
  invocation) still paused page-by-page at the existing per-token boundary.
  The code keeps `actual >= requested`, but no overshoot row is claimed.

Focused log: `logs/focused.log` (6 passed; six new test functions). Evidence is
`evidence/{exactness,artifacts,terminal,refusals}.tsv`: three refusal
categories, 22 exactness variants, 70 artifact rows, all pair checks green.

## Full native suite and helper freeze

One final full native run on final source:

```
cargo test -j1 -p lrs-vm -p lrs-kpse \
  --target-dir /var/tmp/hyperref-canonical-role-2026-11-15/target
```

with `LRS_SNAPSHOT_PROOF=1`, serial cargo, canonical target, TinyTeX PATH,
fixed clock/SDE and UTC/C locale. Result **693 passed / 0 failed / 66 ignored**,
25 result sections (baseline 687 + exactly six new test functions). Three of
the six new functions use heavy fixtures and return early unless
`LRS_SNAPSHOT_PROOF=1`; the other three run without it. Both the final full
suite and the explicit focused run set the switch, so all six executed as real
proofs in the counted runs (no gated replacement of baseline tests). The old
snapshot proofs ran, including `snapshot_arxiv_02010_warm_aux`,
`snapshot_hyperref_image_import_pass2`, branch mutation/isolation and plain
boundaries. Full log: `logs/full-suite.log`, SHA-256
`54e3d0ee55d77df22a1ebfd3a3980128fa38f74fe20c5e008ee1f0c0cd194a44`.

Final actual debug libtest helper (new path; earlier helpers untouched):

- `/var/tmp/lrs-page-threshold-snapshot-2026-11-16/helpers/lrs_vm-libtest-page-threshold-final`
- 100,931,880 B, SHA-256
  `9bb666f6ca124e00440e113b1c94b41608b2cc6a4ee4e81ee43a35a54c9bc5fe`
- `--list` 401 lines, including all six `page_target_` names; list pinned in
  `helpers/test-list-final.txt`. Pre-review helper pin/list is separate in
  `helpers/pins.json` and was not overwritten.

No ordinary CLI run was added because the normal one-shot path and dispatch did
not change; the full native suite includes the existing CLI/ordinary tests. No
timing campaign, 108 corpus, reference, format build or new speed claim was
made. The research page-25 latency is not a feature-performance claim.

## Pre-review

One independent DeepSeek read-only child reviewed source/docs HEAD `de49a3c8`
in its own worktree, same provider/model/variant max, with no edits/build/
campaign/grandchildren. Findings/dispositions are in `PRE-REVIEW.md`: P1
overshoot label and two P2 proof-strength items were repaired in final test-only
delta `cfcd31a0`; the final delta was owner re-run but not independently
re-reviewed (only one child was authorized). Root final Sol HIGH remains the
merge gate; this report is not a GO.

## Limits

One machine, one 27-page document and one end-edit location plus the hyperref
control; no multi-checkpoint retention, automatic selection, page-indexed
collection, COW/fork, daemon, preview or public/editor route. Overshoot is
untested. Source read-ahead can still refuse an edit; the proof exercises that
at page 27 and preserves the paused owner. The `FileRecord` inode/link fields
are test-only Unix metadata. Corpus position is unchanged: 106 verified full
passes + accepted 14505 reference bug (strict FAIL) / 08149 comparer-budget
NOVERDICT out of 108; font-six-only ignored RED deferral still the only one;
schema 33. No 100% parity or general waiver.

Canonical target only; no format rebuild or cleanup. Free space before the
final build was above 5.5 GiB and remains above the 1.5 GiB stop line. Raw
artifact bytes remain under `/var/tmp/lrs-page-threshold-2026-11-16/` (~15 MB);
this packet retains concise TSV/log/pin evidence.

## Artifacts

- `CONTRACT.md` — pre-implementation contract.
- `PRE-REVIEW.md` — independent findings and owner dispositions.
- `source-tail.txt` — commits, source scope, per-file hashes.
- `logs/focused.log`, `logs/full-suite.log`.
- `evidence/{exactness,artifacts,terminal,refusals}.tsv`.
- `helpers/pins.json`, `helpers/test-list-{pre,final}.txt`.
- `verify_evidence.py` — self-excluding manifest/evidence/helper/pin checker.
