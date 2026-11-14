# V7 fresh-resume format preparation: implementation evidence

Private V7 resume-only format identity/handler preparation.  One optimization,
no profile expansion, no public flag/API/CLI, no token hook, no ordinary
`Vm::load_format` behavior change.  The reviewed full-load route remains the
control and fallback.

- First actual UTC: **2026-11-14T14:20:16Z** (Saturday; paid window allowed).
- Read `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` first.  Manager
  notes recorded the one-time pause `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`
  enabled/bound to manager `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next
  `2026-11-16T00:55:00Z`; work finished well before the hard stop.
- Base prepared tree: `7576a7a`.  Code/test commit: `6f0af6f` on
  `t3/v7-fresh-resume-format`.
- Tested source: `6f0af6fc502d8bb089df7e7b644a6d66c869e1fd`.
- Final release libtest:
  `/var/tmp/v7-resume-format-release/release/deps/lrs_vm-2e9ad020dd81c7a8`,
  6,693,760 B, sha256
  `d92e8fa5621489928f97c78c9643d715d96f0137804b763918eaf00331c1e813`.
- Baseline release libtest:
  `/var/tmp/v7-suffix-measure-target/release/deps/lrs_vm-2e9ad020dd81c7a8`,
  sha256 `99f41e3e1c678056a1c945e50538952e5a2922fe62ed07bc303ff54254f4d395`.
- Retained genuine format, unchanged:
  `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
  11,326,570 B, sha256
  `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.

## Proof (written before implementation)

[PROOF.md](PROOF.md) records the gate.  A tracking-enabled capture only binds a
`LoadedFormatIdentity` after a successful ordinary full decode/restore/scrub/
validation of the exact file.  Fresh resume reads the exact canonical path,
requires the same complete length and full-file SHA-256, and validates magic,
schema 33 and the canonical trailing printable footer before binding the
identity and handlers.  The same exact bytes are therefore bytes that a
successful full load already accepted under the same engine/schema/profile.
The unkeyed capsule is explicitly **not** authenticated against a hostile
forger; the accepted model is stale/accidentally corrupted files, and no
trusted-state contract is expanded.

The private path does **not** materialise the format `State`.  The restored
capsule `State` is associated with the bound `format_ident`/interaction by the
existing `check_loaded_state` before handles, log publication, state
assignment or the lookup guard.  Persistent font-parameter tables are
validated on that restored state.  Handler fn pointers still come from the
current engine's `Vm::new(..).handlers` registry path.  V7 capture requires an
empty format image table, so no format-image warning can be omitted for a
successful V7 capsule; the ordinary footer/header checks remain.  A format
whose printable footer is not at the canonical trailing position is refused by
this private entry (never byte-searched); the ordinary full-load route remains
the fallback.

## Implementation

- `crates/lrs-vm/src/dump.rs`: crate-private
  `Vm::load_format_resume_identity`; canonical path/length/full SHA-256, magic,
  schema 33, trailing printable footer, scratch handler construction, then
  identity/handler publication.  No `FormatState` deserialize/restore/scrub.
  `validate_font_param_tables` is reusable by the loaded resume path.
- `crates/lrs-vm/src/checkpoint/loaded_edit.rs`: new
  `resume_loaded_edit_from_fresh_format` entry; tracking/header/two-preparation
  refusals before format work; shared resume body with the existing
  full-load control.  The fresh-prepared check never uses the placeholder
  `State` as format evidence.
- `crates/lrs-vm/src/checkpoint/loaded.rs`: fresh-state/host/runtime checks
  factored without weakening the full-load check; private prepared-entry
  check; persistent font tables validated on the capsule state actually used.
- `crates/lrs-vm/src/checkpoint/tests.rs`: independent-process fresh role and
  focused positive/negative tests.
- V2/V3/V6 layouts and contracts, schema 33, ordinary `load_format`,
  non-UTF ordinary behavior and the CLI are unchanged.

## Tests (actual)

| Check | Result |
|---|---|
| Red: private preparation disabled, positive fresh route | exit 101, `FormatMismatch { detail: "RED: fresh-resume format preparation intentionally disabled" }`; full-load control still OK ([log](tests/red-disabled-path.log)) |
| Green after restoring committed source | 1 passed, 0 failed ([log](tests/green-restored-path.log)) |
| Fresh route vs old full-load route vs clean edited build | log/PDF/all aux byte-equal; all three hashes below; no prefix/everyjob replay; saved macro/register/page; warning lines 13--16 ([log](tests/fresh-positive.log)) |
| Fresh negative controls | 21 intended refusals: prefix, dependency, raw receipt, aux/log/env/source path, changed/missing/retargeted format, SHA, magic/version/footer, state identity/interaction, font tables, disabled tracking, same-VM reuse, append failure, late lookup rollback ([log](tests/fresh-negative.log)) |
| Existing loaded controls + new mode tests | 27 passed, 0 failed (25 pre-existing loaded tests + 2 new) ([log](tests/loaded-controls.log)) |
| Existing checkpoint controls | 17 passed, 0 failed ([log](tests/checkpoint-controls.log)) |
| Final native `cargo test -j1 -p lrs-vm -p lrs-kpse` | 24 sections, **573 passed / 0 failed / 53 ignored** ([log](tests/full-native-suite.log)) |

The extra 2 ignored tests versus the previous 51 are the two new fresh-path
tests.  No full 108/corpus, reference, or format rebuild was run.

Positive exact outputs (from the fresh test):

- resumed log `f68bd84691aff30619a30dc39dbb6d6a7adb052df38bd100d83d1739b49c3b1e`
- resumed PDF `b7c556799dd77a0e5aaae49a4c36d5d87492d78f4e385b5984f8fb671bc9d26b`
- resumed aux `b66b9c17df800cbdf423e51c418f7711ef926a29a3933f9aac3d7277e40c01f9`
- all equal for the old full-load route, the fresh route and the clean edited
  build; captured log/aux prefixes after capture are
  `c7448e1cf997b026a6780d937b38e587942cd3b576027bdd78e08dbeb6d9753c` /
  `3345a075a22fb3bbc04567a1e5660ed0240d53f5881f458a2234dcd42a78d335`.

## Performance (release, after serial build)

Method: same Python/Popen/`wait4` wrapper and `taskset -c 3` for both
executables; frozen environment `SOURCE_DATE_EPOCH=1763000000`,
`FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `LANG=C`, `TMPDIR=/var/tmp`;
warm cache; 2 warmups and 7 alternating paired fresh-process resumes per
fixture.  Captured log/aux prefixes restored and PDF removed **outside**
timing.  No sample discarded, no calibration.  Every timed resume's log, PDF
and aux were compared byte-for-byte with the clean edited rebuild from the
same final build.

| Fixture | Baseline old route median | New fresh route median | Paired median ratio | Paired median diff | Clean edited full (same final build) | New/full |
|---|---:|---:|---:|---:|---:|---:|
| tiny | 91.513 ms | 67.618 ms | 0.7383 | -24.064 ms | 76.914 ms | 0.8791 |
| prefix-1m | 91.191 ms | 68.279 ms | 0.7482 | -23.155 ms | 487.651 ms | 0.1400 |

All 28 timed resumes exited 0, had empty `other_engines`, max load1 0.80,
and exact outputs.  Warmups and 7 raw pairs per fixture are in
[raw-performance.json](raw-performance.json); stdout in
[bench.stdout.log](performance/bench.stdout.log).  Capture was also measured
(context only; unchanged code): tiny median 101.329 ms / capsule 8,108,489 B,
prefix-1m median 510.662 ms / capsule 8,108,523 B.  The observed ~20.7--24.4 ms
paired reduction is consistent with the diagnostic hypothesis of <=22.7 ms
format State work, but this release test does not carry diagnostic stamps and
does not claim a phase-exact ceiling.  The tiny fixture's new route is now
faster than a clean full build (0.8791x) and prefix-1m is 0.1400x under this
synthetic macro-prefix workload; these are measured fixture facts, not a
general package/editor/incremental-rendering claim.  Capture cost was not
optimised and repeated-edit amortisation is not inferred beyond the raw data.

## Limits and unresolved risk

- One machine (i5-1135G7), CPU 3, warm cache, powersave; no cold-cache,
  thermal, multi-document, package or after-shipout claim.
- Two synthetic TeX loop-prefix fixtures in a genuine article; the private
  V7 boundary remains one article/one aux/pre-first-shipout/closed-resources.
- The unkeyed capsule model is unchanged; no authentication claim and no
  hostile-forger resistance.
- Formats whose accepted file has trailing bytes after the printable footer
  are refused by the new private entry; the ordinary full route still accepts
  them.  No such retained format is used here.
- No cleanup, no retained artifact changes, no full108/reference/format
  rebuild, no merge.  Independent review is required before merge; this
  report is not a self-GO.

## Evidence

- [PROOF.md](PROOF.md), [bench_fresh_resume.py](bench_fresh_resume.py),
  [raw-performance.json](raw-performance.json), [commands.sh](commands.sh)
- `tests/` logs listed above and `performance/` benchmark logs
- `source.diff` (implementation delta from `7576a7a` to `6f0af6f`)
- `archive-verification.txt` (fresh `git archive` + `sha256sum -c`)
- `MANIFEST.sha256` (self-excluding), verified from a fresh `git archive`.
