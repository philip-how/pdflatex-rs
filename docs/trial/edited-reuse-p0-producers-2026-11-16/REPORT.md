# P0 observation producers handoff

Date: 2026-11-16, paid window 04:04Z–05:45Z.  Base `53f3c746` (includes
root-owned paused-status metadata fix `9e4723b5`).  This is **P0 only** of a
future coherent edited-reuse feature.  Source/tests head
`a140424927afacb339a56c0caf1a2f3522cabe84`, tree
`6456a5c0d19fceb13f80cee6a524f8b89d32dc70`, on
`t3/edited-reuse-p0-producers`.  Source/test commits `8ee4e570` (producers),
`8cbaa7f1` (preserve resolver search order), `48b21cea` (local-root identity
plus stat inode/nlink), `4cab901e` (strict tracked-database provenance), `ff5ff127` (refuse
provenance without loaded database bytes) and `a1404249` (unsupported local
entry kinds make edit reuse unavailable).  Not merged,
not independently reviewed, no GO, no positive edit admission.

## Scope actually implemented

- Opt-in `ObservationPolicy` in the private `SessionProfile`, chosen before
  resolver construction and any job/resource/source read.  Default is
  `Disabled`; ordinary CLI and untracked sessions run the existing code path.
- Typed `ObservationLedger` owned by `FileLayer` and cloned with the host /
  VM snapshot.  Entries are bounded (65,536) and hashed bytes are reserved
  before hashing (256 MiB); overflow sets a sticky edit-unavailable marker and
  never fails an ordinary compile.
- Producers at the central `FileLayer` seams:
  - lookups: request bytes, format, overlay/local/direct/database/disk origin,
    typed `TargetIdentity`, or first-class absence;
  - source open: file index, origin (disk vs source overlay), actual returned
    raw length/SHA-256, xord digest, translated-line-bank digest, line count;
  - reads: whole/source/range/digest modes, result SHA-256 and whole-file
    SHA-256 from the actual returned bytes;
  - stats: length, mtime, inode/nlink where durable, event-time phase;
  - `\openin` views: stream, target, whole-bytes SHA-256 and line count;
  - owned outputs: open/close versions with generation and content digest, PDF
    publish digest, and event-time `OwnedOutput{generation}` read/stat phases.
- Equal bytes at a different phase/sequence are separate observations; there is
  no path exemption or deduplication.
- Resolver: `Kpse::with_env_at_tracked` retains the exact `texmf.cnf`, `ls-R`
  and `aliases` bytes from the same read that is parsed.  A private
  `ResolverBaselineIdentity` binds those digests plus captured environment,
  cwd, program name, extension/casefold policy and database roots, including
  roots with no loaded `ls-R`.  `Kpse::fresh_memo_view()` creates an empty
  memo/listing/scan view sharing only the immutable `Arc` config/DB baseline.
  The existing `Arc<Kpse>` snapshot path is deliberately unchanged.
- Bounded `LocalBaselineFingerprint` over the session cwd/output root: sorted
  relative paths, kind, symlink value (directory symlinks recorded, never
  followed), length, mtime, inode/nlink and regular-file SHA-256.  Entry/byte
  caps make edit availability unavailable, not compilation.  Hardlinked names
  are recorded per entry; equal content at different targets is not merged.
- Snapshot capture clones the ledger and captures the local baseline on the
  snapshot clone only.  Ordinary continuation remains unchanged.
- Explicit `OBSERVATION_COVERAGE_HOLES` in
  `crates/lrs-vm/src/session/observation.rs`; no complete-coverage claim.

## Not implemented (by design for P0)

No `admit_main_suffix_edit`, `SessionEditAdmission`, `instantiate_edited`,
runtime external-view guard, commit poison, positive edit API, public/editor
API, capsule/V12 import, automatic clean fallback, or main-prefix baseline
rewrite.  A snapshot of an untracked attempt still continues unchanged, but a
future edited-reuse operation is unavailable from it.  No global checkpoint
policy, no reuse of the old capsule ledger, no schema 33 or corpus/gate change.

## Tests actually run

Environment: `SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC
LC_ALL=C`, TinyTeX on `PATH`, serial `CARGO_INCREMENTAL=0 -j1
TMPDIR=/var/tmp`, canonical target.  Full raw output:
`evidence/test-runs.txt`; names: `evidence/p0-test-names.txt`.

- Focused new producers: **17 passed / 0 failed** (0 ignored; 341 filtered
  out) in `session::observation` (4 ledger/local-baseline unit tests + 13
  focused producer tests).
- Affected session controls: **64 passed / 0 failed** (0 ignored) in
  `session::`, including the new 17 and the non-gated existing session/snapshot
  controls.  Heavy `LRS_SNAPSHOT_PROOF` rows were not enabled.
- `lrs-kpse`: **12 lib + 1 relative-cwd + 1 oracle = 14 passed / 0 failed**.
- No full native suite, corpus, reference, format build, timing campaign,
  benchmark, PR or review.  No performance claim.

Focused coverage maps to the requested rows: default-off no-op; source overlay
vs disk receipt from actual returned bytes; same length+mtime rewrite changes
the content digest while metadata stays equal; external read before `\openout`
vs owned-output read after with equal bytes and distinct phases/sequences;
digest and range result/whole hashes; missing lookup records true absence and
no read receipt; nested `\openin` target association; positive/negative/
casefold/origin lookups; actual config/DB byte provenance and fresh memo view;
local-baseline caps, symlinks, hardlinks and same-bytes/different-target; and
one real paused snapshot proving the ledger/source receipt/local baseline
survive instantiation.

## Verified retained artifacts

- Format: `/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
  SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`.
- Reviewed snapshot helper: `/var/tmp/lrs-snapshot-core-2026-11-16/helpers/lrs_vm-libtest-snapshot-core`
  SHA-256 `61dad554c1c75894200fc9f4cec75e98775e624c7965ebe74253a1333fecb53c`.
- Old ordinary CLI helper: `/var/tmp/lrs-session-r1-r5-2026-11-15/helpers/lrs-vm-release`
  SHA-256 `ba99a5d5c7581066ca336389a387e3edd6430087b647f8abcaa4af4f42866d8a`.

No artifact was overwritten; no cleanup of old targets/duplicates; storage
remained at 2.2 GiB free and the canonical target was used serially.

## Honest limits / holes

- No readset revalidation, admission, guard or commit check exists yet; the
  ledger only records events.  A future admission profile must consume it.
- Source receipt origin is determined at `note_source_open` time by the current
  overlay state, not embedded in the read return; admission must revalidate.
- Per-write output bytes are not hashed; open/close versions and the diagnostic
  journal cover versions.  This is listed as a coverage hole.
- Native `Host::read_file`, format image-table restore, format read-back,
  shell escape, capsule import, unobserved distribution files and
  native-only hyphenation routes are explicitly uncovered.
- Local baseline follows regular directories only; symlinks are recorded but
  not traversed, and a future local read through one needs explicit handling.
- The local baseline can be expensive on a large document root; caps make edit
  reuse unavailable rather than bounding the ordinary compile.
- Resolver env binding uses the captured UTF-8 environment map; non-UTF-8
  environments remain a typed session refusal from the existing profile.

## Continue at 10:00 UTC on the SAME branch

Continue `t3/edited-reuse-p0-producers` from source head `a1404249` (do not
start a new worktree or redo P0).  Next: P1 main prefix/source baseline +
admission checks + `instantiate_edited` rewrite using these producers; then P2
fresh resolver view wiring, runtime external-view guard and typed commit
poison; then the focused positive/negative matrix, one final independent
DeepSeek pre-review and one final Sol HIGH.  No intermediate promotion claim.
