# Live checkpoint foundation (PLAN milestone 5, first slice)

Status: **crate-private experimental prototype; no CLI flag, no TeX primitive,
no magic package/CS name, no public API, no `.lfmt` schema change, no general
incremental-edit support, no speed claim.**

Base `f1470c4`, current engine `85b210d`, schema 33. The research spike
(`c02b111`) is referenced for its measurements only; its guard is not used
verbatim and its same-Vm roundtrip is not the acceptance proof.

## Supported profile: `inittex-stable-vmode-prefirstshipout` v1

Capture is allowed only when **all** of these hold. They are recomputed from
live state. The test-only trigger only selects the call site; it is not a
validity condition.

### Accepted boundary

- INITEX (`vm.ini`, `format_ident == " (INITEX)"`), e-TeX enabled, batch
  interaction. No loaded format.
- Positive outer vertical mode (`mode == VMODE`), empty `nest`, current
  contribution list empty (`cur_list.head/tail == None`). The page builder
  may hold an unshipped page (`page_contents` empty or `BOX_THERE`, with
  `page_head` consistent).
- No live groups: `eqtb.save_stack` empty, `cur_level == ONE`,
  `cur_group == BOTTOM_LEVEL`, `cur_boundary == 0`. This explicitly checks the
  gap the spike left open. LaTeX article flow opens document groups and an aux
  stream before the first shipout, so ordinary LaTeX is **rejected**, not
  claimed.
- No conditionals: `cond.depth() == 0`, `NORMAL_LIMIT`, and the per-file
  group/if bookkeeping at its zero boundary.
- Exact input profile: terminal + exactly one `File` level; one `FileData`
  record; top level is not a token list, has no backed-up token, no pseudo
  file, no `\read` stream, no forced EOF; buffer cursor is in range. The
  buffered lines are compared with the current source bytes through the same
  split/TCX path used by `start_input`, so a mid-run edit cannot produce a
  hybrid capsule.
- No live alignment/box-spec context, scanner, `\afterassignment`, primitive
  payload, reswitch, cancel-boundary, discretionary, eqno, scan-toks, leader,
  or name/csname scan.
- No output routine active, inserts/held insertions, marks, live `delim_ptr`.
  `cur_list.clang` is explicitly captured (see below).
- No PDF document, no shipped page (`total_pages == 0`), empty PDF object,
  image and import runtime, no PDF form traversal.
- Every uncaptured Vm/PDF runtime store is asserted at its post-`Vm::new`
  default: font code bindings, expansion, attributes, VF packets, font/map
  cache, color, graphics, regex, marks, metadata, annotation/link counters,
  savepos counters, image config, transparent groups, shipping flags.
- Host `open_out`/`open_in` empty, and no `\openout` file has been created at
  all (closed streams leave a durable effect, so they are recorded and
  rejected).
- The process cwd is the output directory, bound into the capsule. Job names
  are simple stems; paths must be UTF-8. `SOURCE_DATE_EPOCH`,
  `FORCE_SOURCE_DATE`, effective `LRS_LOG_OPENOUT`, and shell-escape policy status are recorded and
  must match on resume.

### Explicitly rejected

Open save group (including ordinary LaTeX document groups), conditionals,
macro/token-list input levels, alignment, marks/inserts, output routine,
open or previously-created output files, open input streams, any shipped page,
PDF object/document/image/import runtime, non-default font/PDF runtime
(attributes, expansion, codes, VF, map/face cache), changed source, changed
TFM/map/Type1/encoding/VF dependency, a recorded absent VF becoming present,
a future font/map/input or unknown/missing continuation lookup, changed lookup
roots/ordering, an attempt to truncate a pre-existing `\openout` path, wrong
engine/profile/envelope version, corrupt capsule, mismatched log prefix, and
pre-existing PDF/aux output. Rejections are typed (`BoundaryViolation`
categories or `CheckpointError` variants). Capture and known-identity validation
refusals occur before output writes. Unknown continuation lookups are detected
during execution: on refusal the uncommitted log append is restored to the
captured prefix and only attempt-created openout/PDF/aux files are removed.
This is not rejection before effects or isolation from file observers. The
experimental contract assumes ordinary local files and successful cleanup I/O;
it does not promise panic recovery or rollback on failed cleanup I/O. Ordinary
TeX execution errors retain their normal outputs and are not validation refusals.
The openout rule permits reopening attempt-created paths but protects paths
already present before resume, including dangling symlinks. Format dump writes
and arbitrary engine binary writes are outside this rollback guarantee; this
profile does not claim preservation of every file an INITEX program can write.

## Capsule

A distinct V2 frame (`LRSCKFR2`, payload length, SHA-256 of payload) validates
accidental corruption before bincode decoding. The payload carries `LRSCKPT1`,
envelope version 2, explicit engine identity and profile id/version around the
existing schema-33 `FormatState`. This is an integrity digest, not authentication.
It contains:

- structural state, token/node/font identity, buffered source and cursors,
  eqtb/save stack (empty), page builder and pre-first-shipout material;
- source canonical path, full SHA-256 and length; full source equality is
  required (editing after capture is unsupported);
- committed log path, exact byte length and prefix bytes;
- host clock/printing/TCX configuration needed for deterministic
  continuation (`year/month/day/time`, max print line, TCX display and maps,
  `SOURCE_DATE_EPOCH` value/presence, `FORCE_SOURCE_DATE`, shell status);
- a closed continuation lookup contract: `pdftex.map`, each loaded font's
  TFM, the map-selected Type1/encoding files, and each loaded font's
  `<name>.vf` probe as a positive path/SHA-256 dependency or a recorded
  absence. A missing/changed/appearing entry rejects. The same key set is
  enforced in the resolver during resume, so a future font/map/input lookup
  (or an unknown/missing file) cannot slip past the full-source equality.

Loaded font metrics stay in `State`; deferred map/PFB dependencies are the
explicit allowlist above. No OS handle or function pointer is serialized.

### Runtime fields the spike omitted

`SemanticNest::clang` and `delim_ptr` are `#[serde(skip)]` to keep `.lfmt`
bytes stable. Independent restore exposed this: `recover_clang` infers
`prev_graf % 65536`, which is wrong at a vertical boundary after a paragraph
(`prev_graf` holds the previous line count). V1 captures the exact live
`clang` in the boundary report and reapplies it after restore; `delim_ptr` is
required to be absent. `ObjectStore` uses an explicit empty-runtime predicate;
font/PDF C-global stores are asserted default. The post-shipout spike failure
is retained as a rejected checkpoint, not a repaired PDF transaction.

## Resume and I/O contract

`checkpoint::resume_and_finish` validates, in order: envelope magic/version/
engine/profile, fresh-Vm shape, output-directory binding, job/log identity,
full source identity, the complete lookup contract (including recorded
absences), host environment, exact log prefix, and absence of PDF/aux. Only
after all of that does it restore `State` (no `load_format` scrub), revalidate
the restored boundary, apply the recorded Host configuration, open the log
with append (no truncate), and run a dedicated `main_control_resume` loop
that skips `\everyjob`, followed by the normal `final_cleanup` and
`close_files_and_terminate`. During the resumed loop every resolver event is
checked against the recorded key set. An unrecorded future font/map/input or
unknown/missing lookup aborts the continuation; the append is then restored
to the exact captured prefix and only newly created output paths are removed.
`\openout` may not truncate a pre-existing file during this transaction.

- The startup banner, first input line, executed tokens and `\everyjob` are
  not replayed. The log prefix is written back only as file bytes; the
  terminal does not receive the prefix again.
- A rejected resume leaves the log, PDF, aux and source untouched. A rejected
  capture leaves the Vm usable (tested by continuing the run and comparing
  log/PDF/aux with an uninterrupted run).
- A successful capture consumes the session at the boundary; the private test
  hook exits the OS process immediately so no finalisation can append to the
  committed log prefix or create output.

## Evidence

`scripts/checkpoint/run-checkpoint-evidence.sh` runs seven focused controls
with separate OS processes (uninterrupted, capture, fresh-Vm resume) and
archives the artifacts under `docs/trial/live-checkpoint-foundation-2026-11-14/
evidence/`. The source typesets before capture, defines a macro/register used
later, writes aux only after capture, and emits a PDF. Final log/PDF/aux bytes
match the uninterrupted run. Negative controls cover changed source, wrong
engine/profile/version, corrupt capsule, changed dependency, changed log
prefix, existing PDF, live group, conditional, macro input level, open input
stream, prior output effect, non-default font runtime, and a shipped page.
No speed or incremental-edit claim is made.

## Review status (manager follow-up)

HOLD superseded by the R1 repair report (`REPORT-R1-2026-11-14.md`): the
closed continuation lookup contract, recorded VF absence, future
font/input/lookup-root refusals and separate `evidence-r1-2026-11-14/` are in
place. Manager R2 effective log policy validation and R3 framed integrity are
retained. The historical V1 `evidence/` directory is not V2/R1 acceptance
evidence. One fresh independent Sol HIGH recheck of the exact head is still
required before merge; no fail-closed acceptance is claimed here.

## R4 output-ownership correction

A successful openout creation records canonical parent plus filename in the
attempt's ownership set. Reopening that directory entry, including an equivalent
`./name` spelling, is permitted; final-component symlinks remain refused.
Failed creations do not confer ownership. A second-open equality test and
second-open followed by a late unrecorded lookup test cover the correction.
This bounded crate-private prototype accepts the rollback contract above as an
engineering scope; no public transactional or before-effects guarantee is made.
