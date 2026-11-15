# Persistent session, transactional Host I/O and ownership design

Status: **read-only design/source-mapping handoff**. No engine, test, script,
benchmark, Cargo, vendor or checkpoint code change. No daemon, whole-VM
snapshot, editor API, page preview or speed result exists. This design is
deliberately usable whether the parallel preamble/snapshot measurement chooses
copy, snapshot, fork, or no reuse at all.

Base/prepared checkout: `dd18284e`. Current reviewed engine:
`fac9153f` / source `8efa96c0`; manager-supplied trial accounting 587/0/66,
schema 33 (not rerun).
V12 remains parked at source `bf1831eb` / docs `d4b3313d`, unmerged and
unreviewed. Corpus scope is unchanged: 106 verified + accepted 14505/08149
limitations + font-six-only deferral. No full-suite, corpus, format-build or
timing run was performed for this handoff.

## 1. Decision

Separate three things cleanly:

1. **`Session`** — process-local, immutable launch identity: bound cwd/output
   root, captured environment, resolver baseline, validated format bytes,
   shell/interaction policy and clock policy.
2. **`CompileAttempt`** — the only mutable owner of an individual compile:
   fresh `Vm`/`State`, fresh `Host` attempt view, attempt-local file overlay,
   journal, clock and output transaction.
3. **Durable publication** — outputs become files only at `commit`; a
   `discard` leaves prior artifacts untouched. Publication is per-attempt,
   not a versioned capsule and not a crash-atomic multi-file transaction.

The first useful slice is **repeated clean compilation in one process plus
virtualized Host I/O**, not edit reuse. Each attempt gets an independent state
restored from the same validated format baseline. There is no whole-VM `Clone`
in the first slice and no fork/COW decision.

This ordering matters: a persistent VM that reuses the format but has no
attempt-local file view would either keep writing durable `.aux`/`.out`/PDF
files during a cancelled attempt or read stale copies of its own outputs. The
transactional Host layer is the precondition for any later snapshot/reuse
work; it is not an optimization that can be bolted on afterward.

## 2. Why this is independent of the snapshot measurement

The design does not assume that a preamble snapshot is cheap, that `Clone` is
available, or that chunked COW is the right granularity. It assumes only:

- a format can be read/validated once and used to produce independent `State`s;
- a `Vm` needs fresh runtime PDF/font/import/input/output owners;
- external observations must be journaled;
- output effects must be transactionally owned.

If the other task concludes that copying/restoring the format is too expensive,
the session still provides the correct I/O and ownership foundation and the
baseline can later be changed to a snapshot/COW mechanism. If it concludes that
preamble snapshots are sufficient, the session's attempt boundary is where a
snapshot-derived baseline is injected. If it concludes that no reuse is viable,
the session still gives repeated clean compiles and safe cancellation.

## 3. Producer → owner → journal/transaction/reset map (summary)

The full operation-by-operation map, with source citations, is
[`SOURCE-MAP.md`](SOURCE-MAP.md). The essential ownership is:

| Producer/observation | Current location | Session owner after slice |
|---|---|---|
| Local-first + kpathsea lookup, negative result, suffix rules | `Host::find_file`/`find_file_bytes` (`host.rs:394-474`), `Kpse::find` (`lrs-kpse/src/lib.rs:107-141`) | Attempt resolver view + `Lookup` journal event |
| Whole source read, buffered lines, cursor | `start_input` (`input.rs:168-246`), `FileData` (`lib.rs:139-145`) | Attempt `FileData`; sample at open; no cross-attempt cursor |
| `\openin`/`\read`/EOF | `Host::open_in_file` (`host.rs:304-327`), `read_toks` (`input.rs:927-997`) | Attempt input snapshot + `OpenInput` event |
| TFM/map/Type1/encoding/VF reads | `fonts.rs:981-990`; `pdf/font.rs:335-359`, `:1502-1570`; `pdf/shipout.rs:803-856` | Same attempt file layer; attempt-local font/map cache |
| Image/PDF import reads | `pdfext.rs:884-976`; `pdf/image.rs:156-181`; `pdf/import.rs:556-700` | Attempt reads/stat; attempt-local image/import caches |
| Raw size/date/hash/range | `pdfutil.rs:230-294`; primitives `pdfext.rs:394-536` | Overlay stat/read/range; journal exact result |
| Log/terminal | `Host::open_log`/`write_log`/`write_term` (`host.rs:260-275`) | Attempt log entry; terminal policy separate |
| `\openout`/`\write`/`\closeout` | `io.rs:159-274`, `out_what` (`io.rs:372-391`) | Attempt output handles + journal; truncation/read-after-write |
| PDF finalization | `PdfDocument::finish` (`pdf/mod.rs:801-878`); zero-page (`lib.rs:1951-1957`) | Finished bytes returned; Host publication on commit |
| Clock/date/random/shell | `Host::new` (`host.rs:126-179`), `PdfState::new` (`pdfstate.rs:241-255`) | `SessionEnv`/attempt clock; attempt-local random/timer |
| Format load | `dump.rs:229-395`, `:593-680` | Immutable `FormatBaseline`; fresh `State` per attempt |
| Private checkpoint allowlist/receipts/rollback | `checkpoint.rs:284-425`, `:1536-1773`; `checkpoint/loaded*.rs` | **Unchanged**, separate from session journal |

The critical distinction is between the **closed checkpoint dependency
allowlist** and the **future dynamic session journal**:

- The checkpoint allowlist is a small, closed contract for resuming one
  supported pre-first-shipout boundary: Source, TFM, font map, Type1,
  encoding and positive/absent VF. It rejects unrecorded lookups and requires
  full source equality. It is not a general journal, and it deliberately does
  not cover dynamic inputs after capture.
- The session journal is per-attempt, runtime-only, non-serialized and
  non-versioned. It records every routed lookup/read/stat/output/clock event
  for tests and future reuse planning. It does not reject an unrecorded
  lookup; it observes it. No new capsule/profile is designed here.

Reusing the checkpoint types as the session journal would be wrong: the
allowlist is intentionally narrow, the receipt ledger is bounded and
utility-specific, and the checkpoint profiles own durable append/rollback
semantics that a clean-compile session does not need.

## 4. The attempt-local file overlay

### 4.1 Why an overlay, not path exemptions

A session cannot simply say "ignore reads of `job.aux`/`job.pdf` because this
attempt wrote them." Ordinary TeX legitimately reads its own preexisting
auxiliary files, and a document may `\openin`, `\pdffilesize`,
`\pdfmdfivesum file`, `\pdffiledump` or `\pdffilemoddate` any path, including a
path that the same attempt just opened for output. The overlay must therefore
model a file view, not add exceptions.

### 4.2 Semantics required

- **Openout truncates the logical file immediately.** After `\openout`, a
  later `\openin`/`\input`/raw utility sees an empty or subsequently written
  file, even though durable publication is delayed.
- **Positions are explicit.** Each output handle has a position; `\openout`
  starts at zero; writes advance it; close removes the handle but leaves the
  entry readable. There is no output-seek primitive in the current engine, but
  the interface keeps the position so alias/multi-handle behaviour is clear.
- **Read-after-write forwards.** Reads resolve overlay first, then the disk
  view. A read opened before a later output open keeps its already-buffered
  bytes; a new read after the output open sees the new contents.
- **Per-pass input baselines.** A committed pass becomes the base for the next
  attempt. An uncommitted pass does not. Buffered source/package lines are
  attempt-local; a changed suffix or file is not smuggled into the next attempt
  via `FileData`. Note that `start_input` reads the whole file into
  `FileData.lines` (`input.rs:204-225`) even though the scanner has consumed
  only a prefix; the unread buffer is already an observation of those bytes.
  A later raw whole-file utility (`size`, `md5`, `dump`) is a stronger
  observation and can invalidate a suffix-reuse plan even when the scanner
  cursor has not reached those bytes.
- **Raw utilities are observations, not exemptions.** Size/date/hash/dump on
  the main source, an output or a missing path use the same current view.
  `\pdffiledump` with `length=0` still returns empty without a lookup, matching
  the current primitive (`pdfext.rs:477-536`).
- **Aliases use canonical targets.** Preexisting files are canonicalized
  (following symlinks); new files canonicalize the parent. Writes through a
  symlink and reads through another spelling share one `TargetId`. Retargeting
  a symlink changes the next observation; it is not silently reused.
- **Search shadowing is preserved.** A local overlay entry shadows a TeX-tree
  file only where the native local-first lookup would have selected the local
  path. The resolver's database/disk precedence is not flattened into a map.
- **Missing → present is an observation change.** A file absent in attempt 1
  and present in attempt 2 is observed by attempt 2. The session does not
  inherit the checkpoint's "recorded absence must stay absent" refusal.

### 4.3 Commit and discard

`discard` drops everything; prior durable log/aux/out/PDF remain unchanged.
Terminal bytes already forwarded are not rollbackable; the exactness profile
uses a capture/closed terminal policy.

`commit` publishes dirty entries. Per-file replacement can use a same-directory
temp + rename for regular targets, with a direct-through-target path for
symlink targets; this preserves the link but does not promise hardlink/inode
identity. Publication order is deterministic, with PDF last. A mid-commit
failure reports a typed `Partial` result naming published and failed targets.
**This design does not promise crash-atomic multi-file publication.** A
recovery manifest/fsync protocol would be a separate mechanism and is not
designed here.

The session does not run BibTeX/Biber/makeindex. A caller needing an external
tool commits the pass, runs the tool, then starts the next attempt from the new
durable base. Multi-pass transactions spanning external tools are out of scope.

### 4.4 Log and terminal

The attempt log is a file entry; a failed attempt can discard it without the
native early truncation. Log-open failure must be detected at attempt start
(preflight), not deferred to commit. The terminal is a separate policy:
`Forward` for interactive use, `Capture`/`Closed` for exact tests. A discarded
attempt may already have emitted terminal bytes; that is explicitly not
transactional.

## 5. Session versus attempt lifecycle

### 5.1 Can be shared after the format/resolver baseline

- Invocation identity, `progname`, `selfdir`, bound cwd/output root.
- Captured environment values that affect resolution, date, printing, TCX and
  logging.
- `Kpse` configuration and `ls-R` database snapshot (after a defined refresh
  check). Volatile directory listings are not semantic session state.
- Format encoded bytes, canonical path, length, SHA-256, `format_ident` and
  interaction.
- Frozen launch policies: shell escape, interaction, output policy.
- Pure handler function tables may be shared only as an implementation detail;
  the mutable registry/eqtb is not shared.

### 5.2 Must be fresh per attempt

`State` (eqtb/meanings/save stack, node arena, macros/token lists, input
stacks/buffer/files/read streams, condition/align stacks, page builder,
inserts/marks, scanner, error/history, job/log names, PDF object/image/import
tables, glyph-to-Unicode, hyphenation, fonts created during the attempt), and
the `Vm` runtime (handlers, transient scanner/dispatch state, `pdf_doc`,
`pdf_font_cache`, `pdf_font_attrs`, `font_codes`, `font_expand`, `pdf_vf`,
`pdf_color`, `pdf_graphics`, `pdf_regex`, `pdf_marks`, `pdf_meta`, PDF counters,
image config/form state, private ledgers).

`Host` attempt view: log/terminal handles, output handles, input streams,
attempt clock, overlay/journal, created-output identities and job/output
binding. Resolver view: directory/listing caches and any lookup memo that could
hide a file appearing between attempts.

### 5.3 Cannot just `Clone`

- `Host` owns `BufWriter<Stdout>`/`BufWriter<File>` handles and OS offsets;
  they are not semantically cloneable.
- `FontCache` holds `Rc<FontFace>`, descriptor state and `PdfObjId`s, a global
  subset-tag set and map-mutation state. A cloned map would share faces but not
  necessarily the correct per-attempt object/name allocation.
- `SourceCache` owns parsed `lopdf` documents, `InObj` maps, occurrence counts
  and released-document stat identity. Cloning it would duplicate a runtime
  that is intentionally opened/closed across the attempt.
- `PdfDocument` owns pages, objects and the final write state; it is runtime
  output, not format state.
- `Handlers` is rebuilt from the format; a clone is not a semantic reset.
- Thread-local checkpoint lookup guards are process-global. The session must
  not install them; two attempts in one process must not share a guard.
- `PROGRAM_NAME`, `KPSE`, `TZ` and libc localtime are process-global. A
  session captures/binds them; it does not pretend they are per-VM fields.
- `ClockProfile`/`PdfState.timer`/`random_seed` are not just data: a reused
  attempt must start at a defined attempt clock to match a fresh process.
- Active input/output is not captured by mechanically copying fields: open
  handles, buffered lines, source positions, whatsit-deferred output and
  per-pass baselines all need the reset/transaction rules above.

A field-by-field `Clone` audit can be useful later, but it is not a proof. The
session design therefore separates semantic owners and reset rules first.

## 6. First slice and exact files

The detailed interface/acceptance plan is [`FIRST-SLICE.md`](FIRST-SLICE.md).
The concrete first slice is:

1. Add a crate-private `session` module with `Session`, `SessionEnv`,
   `FormatBaseline`, `Attempt`, `FileLayer`, `Resolver` and `Journal`.
2. Add one `attempt: Option<Box<AttemptHost>>` field to `Host`, preserving all
   existing public native/checkpoint fields. Route ordinary-engine reads and
   outputs through `_in` methods that branch to the attempt view.
3. Extract `PdfDocument::finish` into "return finished bytes" plus
   `Host::publish_pdf`, so CLI writes directly as today and a session writes to
   its overlay.
4. Add `Host::new_with_profile` (or equivalent) and
   `load_format_bytes`/`FormatBaseline::instantiate` so repeated attempts use
   the same validated format bytes but fresh `State`/handlers.
5. Route the call sites listed in `FIRST-SLICE.md` §6: source/input, openin,
   openout/write/closeout, raw utilities, TFM/map/Type1/encoding/VF, image/PDF
   imports, PDF finalization. Existing checkpoint paths stay on their current
   static methods and direct durable I/O.
6. Add tests only after the design is approved: repeated clean compiles,
   cancellation, source overlay, openout/read-after-write, aliases, raw
   utilities, state leaks, resolver isolation, and unchanged checkpoint/CLI.

No new dependency, no serialized session profile, no `.lfmt` schema change, no
CLI flag, no public editor API in the first slice. `session` can remain
crate-private until the API and measurement results are reviewed.

## 7. Validation plan (summary)

The full plan is in `FIRST-SLICE.md` §7-8. The execution-based core:

1. **Repeated clean compile.** Same source twice in one session vs two clean
   current-engine processes: exact log, exact aux/out, PDF gate (and byte-exact
   where deterministic).
2. **Changed source.** V11 hyperref original/edited pair in one session vs a
   clean edited pass 2 from the same pass-1 aux/out baseline. Reuse the V11
   fixture and V12 negative rows as adversarial examples; do not import V12
   implementation.
3. **Observation order.** `\openin` before/after `\openout`, truncation,
   missing→present, symlink alias/retarget, raw utilities on main/package/aux,
   `\pdfobj file`, image re-read at shipout.
4. **Transaction/cancel.** Discard after log/aux/out/PDF work; prior artifacts
   exact; no temp/partial; commit failure typed; recovered TeX error still
   publishes native-like outputs.
5. **State leaks.** `\year`/`\time`/`\pdfcreationdate`/`\pdfelapsedtime`,
   fixed random seed, `\jobname`, registers, map/font/PDF/image/counter state,
   two interleaved sessions with different resolver roots.
6. **Regression.** Ordinary CLI and all existing private checkpoint profiles
   unchanged; source/scripts/bench/Cargo/vendor untouched.

Targeted observation tests plus differential tests; no blanket randomized
completeness claim. Attempt-created file dates and terminal output are
explicitly clock/non-transactional; exactness is claimed only under the
defined capture policy.

## 8. Scope, tradeoffs and non-claims

- **No speed claim.** The overlay adds copies, lookups and buffered log/PDF
  memory. Whether the session is faster than separate processes depends on
  format/resolver reuse and snapshot measurements; it may be slower for one
  small compile. Ordinary CLI keeps its direct path initially.
- **No daemon, editor API, page preview, incremental edit or whole-VM
  snapshot.** This is the Host/ownership foundation only.
- **Not transparent to arbitrary external observers.** Durable files are not
  updated until commit. A process outside the session sees the old file during
  an attempt. This is intended for an editor/daemon but differs from a clean
  process that truncates at `\openout`.
- **No crash atomicity.** Commit is per-file; a crash or mid-commit I/O error
  can leave a subset of files. `Partial` is reported; no recovery manifest is
  promised.
- **Symlink/hardlink tradeoff.** Canonical target sharing preserves symlink
  semantics for read-after-write; temp+rename publication may not preserve
  hardlink/inode identity. Direct truncate+write has the opposite tradeoff.
  This is an open decision.
- **Clock/file-date edge.** Native file mtime is wall-clock even under
  `SOURCE_DATE_EPOCH`. An attempt-created file's `\pdffilemoddate` is
  clock-dependent; exact tests must fix the clock/mtime or exclude that
  comparison. The session must not pretend PDF dates and file mtimes have the
  same policy.
- **Resolver persistence tradeoff.** Reusing `Kpse` avoids repeated setup but
  can answer from stale directory/DB caches. Volatile caches are attempt-scoped
  or refreshed; a system-tree `ls-R` change requires an explicit refresh or
  rejection. The exact cost/benefit is for the measurement task.
- **Output policy.** Current engine does not implement `openout_any`;
  `\openout` can name arbitrary paths. The session needs a policy
  (`MatchCurrentEngine` vs `WithinRoot`) but must not silently change ordinary
  TeX semantics in the first slice. Differential fixtures run in isolated
  directories where the distinction does not affect observed outputs.
- **Source overlay scope.** First slice overlays the main source (and any
  explicit memory input); arbitrary unsaved package overlays are a later
  extension. A source overlay makes all observations of that logical path see
  the overlaid bytes, matching a staged clean process, not disk bytes.
- **No corpus revalidation or new acceptance claim.** Existing 106 + accepted
  limitations/font-six scope is unchanged.

## 9. Unresolved decisions (explicit)

1. **Baseline instantiation granularity:** re-decode format bytes per attempt,
   cache a decoded `FormatState` template and restore, or later structural
   sharing/COW. Do not choose before the parallel measurement.
2. **Resolver reuse:** one `Kpse` per session with cache reset, per-attempt
   `Kpse`, or a config/DB view with attempt-local caches. Needs setup/cache
   cost measurements and a refresh policy for `ls-R` changes.
3. **Host seam shape:** parallel native/attempt fields with branches (favored
   for checkpoint compatibility) versus a trait/enum `FileIo` threaded through
   all call sites. Branch overhead and borrow ergonomics need measurement.
4. **Commit mechanism:** temp+rename per file, direct truncate+write, or a
   mixed policy for symlinks. Determines hardlink/inode semantics and partial
   failure behaviour.
5. **Concurrent writers:** shared bytes with independent positions vs typed
   refusal when two `\openout` streams name one canonical target.
6. **Attempt clock/mtime policy:** fixed attempt clock for tests vs live clock
   for interactive; how `\pdffilemoddate` on attempt-created files is compared.
7. **Terminal policy:** capture-only exactness vs live forwarding with
   non-rollbackable output. Interactive latency may require streaming.
8. **Output root policy:** match current unrestricted `\openout` vs enforce a
   daemon root. The latter is a semantic difference and needs an explicit
   opt-in.
9. **Public surface:** crate-private session only, hidden test API, or public
   experimental API. No CLI flag is proposed.
10. **External tools:** commit points and pass scheduling for BibTeX/Biber/
    makeindex; first slice excludes them.
11. **PDF comparator:** exact bytes where deterministic vs the existing strict
    semantic gate for general fixtures.
12. **V12:** remains unmerged/unreviewed; its fixtures/negative matrix are test
    inputs only. Any use of its implementation needs its own review decision.

## 10. Open blockers for integration with the measurement task

- The measurement task must say whether format decode/restore, Kpse setup or
  state capture dominates. That decides whether `FormatBaseline` should cache
  bytes only or a decoded template; the session interface accepts either.
- It must report whether a whole-VM `Clone`/snapshot is semantically plausible
  and what the actual owners/costs are. The session's reset table is the
  checklist, not a claim that `Clone` is sufficient.
- It must report the cost of a fresh `Vm`/`Host` construction and of an
  attempt-local overlay/journal. If overlay overhead is material, the ordinary
  CLI path must stay direct and the session path opt-in.
- It must identify any additional process-global state not listed here
  (thread-locals, libc/TZ, resolver `OnceLock`, test hooks) that would make two
  sessions in one process non-independent.
- It must supply the measurement of per-pass source/aux baselines and raw
  utility invalidation needed before suffix reuse; this design only records
  the observations.
- A reviewed V11/V12 decision is needed before using V12's implementation. This
  design uses only its published fixture/negative evidence.

## 11. Handoff

**Design decision:** persistent `Session` + independent `CompileAttempt` +
attempt-local transactional Host I/O; repeated clean compile first; no
snapshot/reuse commitment.

**First slice:** new crate-private `session` module; `Host` attempt view;
finished-PDF-bytes publication; format baseline; route source/input/openin/
openout/raw utilities/fonts/maps/VF/images/imports/PDF through the attempt view;
keep CLI and V6-V12 checkpoint paths unchanged.

**Files:** this report, [`SOURCE-MAP.md`](SOURCE-MAP.md),
[`FIRST-SLICE.md`](FIRST-SLICE.md), `MANIFEST.sha256`.

**Risks:** delayed durable visibility, non-atomic multi-file commit,
clock-dependent file dates, symlink/hardlink publication choices, resolver
cache staleness, overlay overhead, and the temptation to treat a `Clone` or a
read journal as a completeness proof.

**No claim:** no daemon, whole-VM snapshot, editor, preview, speed result,
corpus revalidation, or V12 approval. The current reviewed engine, schema and
accepted corpus limitations are unchanged.
