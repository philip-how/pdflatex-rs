# Private edited-reuse feature: P1 admission/derivation + P2 guard/commit

Date: 2026-11-16 UTC. This continues the P0 producer work at
`f66f5dd3`/source `a1404249` on the same branch, without redoing P0.

- Branch: `t3/edited-reuse-p0-producers`
- Source/test head: `cf3b96f061f39cdf73936b2d8d0c243832b4a98f`
- Source tree: `b9cf50d7b4f7222c5be5b2fa32346b2a4b970bb6`
- P0 history preserved at `docs/trial/edited-reuse-p0-producers-2026-11-16/`.
- Root metadata fix `9e4723b5` remains in ancestry and is not modified.
- Status: private/crate-only, unreviewed until the independent pre-review and
  later root Sol HIGH; no merge or self-GO. No public API, editor, CLI,
  capsule, V12, COW/fork, daemon or automatic clean fallback.

## Implemented

### P1: main raw prefix, pure admission, derivation

`SessionSnapshot` now carries `capture_id`, a typed `EditSnapshotBaseline`
and the cloned observation ledger. Capture records, without blocking ordinary
continuation:

- exactly one main source-open receipt (`file_index = 0`) and its actual
  returned raw bytes; source identity, open sequence, disk vs source overlay;
- the claimed main `FileData`, translated line bank/count and cursor;
- the active main file input level, including `SkipBlanks`/`MidLine` state,
  buffered bytes through `\endlinechar`, `line`, `start/loc/limit/first`,
  pending token/`reswitch`/`cur_cmd/cur_chr/cur_tok`, `in_open` and stack
  depth;
- consumed/buffered raw prefix length/SHA-256 through the end of physical line
  `next`, translated-prefix and whole-line digests, identity xord digest;
- one main occurrence, no second `\openin`/source read, no raw whole/utility
  read or stat of main, no output overlay alias;
- identity TCX only; non-identity xord, no unread suffix, malformed cursor,
  disabled ledger, resolver/local-baseline overflow are recorded as typed
  `Unavailable` reasons and leave ordinary snapshot continuation usable.

`SessionSnapshot::admit_main_suffix_edit(session, EditedInput)` is pure and
read-only. It binds the exact session and snapshot token, rechecks the captured
prefix/cursor/pending state, reads disk origin from the captured entry path (or
accepts explicit bytes for a memory origin), requires the edited raw prefix to
be byte-identical, requires a genuinely different nonempty unread suffix in
both raw bytes and translated lines, and revalidates the complete captured
readset, local baseline, resolver bytes and environment digest before
returning a `SessionEditAdmission`. Failure does not mutate the snapshot,
paused owner, overlay or durable outputs.

`instantiate_edited` checks the per-snapshot token, deep-clones the exact VM,
rewrites only `files[0].lines[next..]` (and a memory source's read-only overlay
bytes), installs a private fresh resolver memo view and the edit guard, and
leaves every other VM/state/runtime owner untouched. Two distinct admissions
from the same snapshot are supported. Disk sources are never written by
admission/derivation; memory sources never publish over disk.

### P2: resolver isolation, runtime guard, commit poison

- The resolver baseline binds the actual loaded `texmf.cnf`, `ls-R` and
  `aliases` bytes (same read that was parsed), captured environment digest,
  cwd, progname, extension/casefold policy and database search order. A loaded
  database without retained bytes is refused as unsupported provenance.
- Admission and branch derivation use fresh private `Kpse` memo views sharing
  only immutable config/DB. No shared `Arc<Kpse>` negative listing or directory
  scan is treated as proof.
- The branch `FileLayer` guard:
  - re-hashes/re-stats known external reads/stats and compares the actual
    returned bytes;
  - re-resolves known positive and negative lookups via a fresh view and
    refuses absence→presence/path changes;
  - allows a new local path only while its captured local-baseline entry still
    matches;
  - refuses new outside-root packages/arbitrary TeX inputs;
  - allows a bounded (4096 entries/256 MiB) late receipt only for actual
    font/map/encoding/TFM/VF/Type1/OpenType/TrueType/`.fd` resources; each
    receipt hashes the bytes on first read and is revalidated at commit;
  - treats main memory overlay reads/stats as internal, while a new disk main
    raw stat is refused; post-admission disk main re-reads must match the
    admitted raw SHA/length.
- Commit revalidates the whole captured readset (including cached resources the
  continuation never re-read), local baseline excluding only the admitted main
  source path, resolver config/DB bytes, late resource receipts and main source
  before any durable publication. A changed/unreceipted input returns typed
  `CommitError::EditEpochChanged { first }`; previously durable artifacts stay
  untouched. A poisoned branch may still finish diagnostically.

P0 source origin is now stamped by the actual read and consumed by
`note_source_open` (not re-inferred later). Owned-output writes additionally
record chunk-level `OutputWrite` receipts with generation/position/content
hash; aux/out open/close and PDF publish versions remain recorded. Log payload
is not per-write hashed; this is stated as a coverage hole. The diagnostic
journal remains diagnostic.

## Positive proofs actually run

All rows use the immutable retained `pdflatex.lfmt` format
`a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`, explicit
`SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C`, actual
post-capture edits, no source backup, and full artifact equality against a
clean edited compile:

- plain disk at `EndPreamble` and `AfterFirstShipout`;
- plain memory source at `EndPreamble`, plus memory future `\openin`/raw read
  and `\pdffilesize`/`\pdfmdfivesum` reread consistency at
  `AfterFirstShipout`;
- hyperref Case A (PNG, JPEG, imported PDF, genuine pass 2 from the same
  immutable aux/out) at both boundaries;
- 02010 warm-aux Case B at both boundaries (27-page parsed PDF);
- two distinct edits from one snapshot;
- committed plain disk and memory branches publish exact edited
  PDF/log/aux/out; memory disk source remains untouched.

Compared artifacts include the complete PDF, log, every named output and
terminal bytes. The branch prefix is an actual byte prefix of the completed
output. The pending token is dispatched once; no startup, `\everyjob` or source
prefix is replayed.

## Negative matrix actually run

Prefix/buffered-line edit; identical source/no unread suffix; endlinechar and
malformed cursor; admission token from another snapshot; disabled/untracked
profile; all four main raw utilities (`pdffilesize`, `pdffilemoddate`,
`pdfmdfivesum file`, `pdffiledump`); second main `\openin`/alias; same
length+mtime external image rewrite; new local baseline file; lookup
absence→present; changed published aux baseline; post-admission cached aux
change; post-admission cached image change; late new local `\input`; commit
refusal leaves durable outputs unchanged. The point is a typed diagnostic, not
a masked LogMismatch or silent success.

## Validation

Full final command (after repairs):

```text
cargo test -j1 -p lrs-vm -p lrs-kpse -- --test-threads=1
```

Actual result: **684 passed / 0 failed / 66 ignored**. Baseline reviewed trial
was 635/0/66; the delta is +17 P0 producer tests and +32 P1/P2 edit tests. No
existing test was weakened or removed.

- Focused edit module: **32 passed / 0 failed**.
- P0 observation module: **17 passed / 0 failed**.
- Genuine snapshot proofs with `LRS_SNAPSHOT_PROOF=1`: **7 passed / 0 failed**
  (all seven actual proof rows, not gated no-ops).
- Legacy ignored checkpoint controls with `LRS_CHECKPOINT_FORMAT`: the five
  controls affected by the previous host-temp `StorageFull` incident were
  rerun after repairs on the final head and passed 5/0. The earlier batch had
  36/0 before that host-temp incident; no source/test assertion failed.
- Representative ordinary CLI on a two-page article: current source and frozen
  reviewed release produced byte-identical PDF/log/aux (SHA-256 values and
  CreationDate in `evidence/cli-comparison.txt`); no `.out` in either.
- No corpus, reference, format build, timing campaign, performance claim or
  font-six/gate change.

Raw logs and test names are in `evidence/`; source-file hashes are in
`evidence/source-files.sha256`.

## Independent pre-review

Exactly one independent DeepSeek read-only pre-review reviewed source/test
commit `0a29873f` (tree `3fcfe403`) in an isolated worktree, same
provider/model/max, no source edits, no children, within the 20–30 minute/00:45Z
bound. It did not rerun the suite; the final suite/proofs were re-executed by
the owner after repairs. Findings and owner disposition:

1. **Blocker, fixed:** a branch could `\openout`/log/PDF the admitted disk main
   source and publish over it. `preflight_output` now rejects a guard-owned
   main canonical id or old/current main inode for every output/log/PDF open;
   a direct FileLayer test and a branch-level `\openout=main.tex` test assert
   the source bytes and durable inventory stay unchanged. Hardlinked main
   sources are refused at capture/commit.
2. **Major, fixed:** local new-file guard checks re-read the file instead of
   binding the bytes actually returned. `check_read` and `check_metadata` now
   compare the actual `data`/len/mtime/inode/nlink to the captured local entry
   without an independent reread; a focused guard test feeds wrong and correct
   actual bytes.
3. **Major, fixed:** a captured-positive lookup that became absent/unreadable
   could pass via the local-baseline absence shortcut. Absence now consults the
   captured lookup answer first; commit re-resolution uses local-first
   `readable_input` semantics plus resolver fallback. Present→absent and the
   existing absence→present rows are tested; commit refuses before writes.
4. **Minor diagnostics, fixed:** raw-utility unavailability now carries a
   distinct detail (size/moddate metadata, `pdfmdfivesum file`, `pdffiledump`,
   whole-file read); second main `\openin` reports
   `SecondMainSourceOccurrence`; unused error variants were removed. The report
   wording now says log payload is not hashed (PDF publish digest and aux/out
   chunk receipts are recorded). The P0 report remains a historical P0
   checkpoint; this feature report is authoritative for P1/P2.
5. **Minor, documented:** captured owned-output versions are internal captured
   state, not external-readset proof. The immutable VM clone carries the exact
   overlay/handles; commit preflight and the guard protect durable publication.
   Admission does not claim to validate output versions as external inputs.

Owner revalidation after repairs: 684/0/66 full, 32/0 focused edit, 17/0 P0,
7/0 genuine snapshot proofs, five affected checkpoint controls 5/0. No
self-GO; root final Sol HIGH remains.

## Remaining limits / honest holes

- No global filesystem immutability, race-free observation or crash-atomic
  multi-file publication claim. Admission/commit are conservative checks, not
  a filesystem snapshot.
- New outside-root packages, BibTeX-style inputs and arbitrary TeX files still
  refuse. New distribution font/map/encoding/TFM/VF/Type1/`.fd` resources are
  permitted only as bounded late receipts hashed at first actual read and
  revalidated at commit; they are not a whole-distribution fingerprint, and a
  never-read resource still makes commit refuse.
- New higher-priority `texmf.cnf` files that were not loaded at capture are not
  enumerated; loaded config/DB bytes and policy are bound.
- Atomic-save rename is accepted only for a single-link source with unchanged
  canonical identity; multi-link/inode aliasing refuses.
- Captured owned-output versions are internal captured state, not external
  readset proof; the immutable clone carries the exact overlay/handles.
- A main raw utility or second `\openin` before capture refuses edit reuse.
  Main disk raw stat after admission is refused; memory overlay stat/read is
  internal.
- Per-write log payload bytes are not hashed; aux/out writes get chunk
  receipts while open/close generations are recorded. PDF publish records its
  content digest; log open records a version without a final payload digest.
- Local-baseline reads through symlinks need explicit handling; the walk
  records symlinks and does not follow directory symlink trees. Entry/byte caps
  make edit reuse unavailable, never the ordinary compile.
- The local baseline, resolver revalidation and branch guard add work only when
  the opt-in observation policy is enabled; disabled/untracked sessions retain
  the ordinary path. No performance measurement is claimed.

## Storage and pinned artifacts

Free space was 2.2–2.5 GiB during work; the canonical target was used serially
with `CARGO_INCREMENTAL=0 -j1 TMPDIR=/var/tmp`, stopping well before the 1.5 GiB
line. Only this job's new test scratch was removed after evidence was frozen;
no old target, helper, proof, format or history was deleted.

- Format `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`
  unchanged.
- Snapshot helper `61dad554c1c75894200fc9f4cec75e98775e624c7965ebe74253a1333fecb53c`
  unchanged.
- Old ordinary CLI helper `ba99a5d5c7581066ca336389a387e3edd6430087b647f8abcaa4af4f42866d8a`
  unchanged.
