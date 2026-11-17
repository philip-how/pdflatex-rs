# Private bounded retention: authorized coherent implementation

Root read current bounded-checkpoint-selection-2026-11-17 REPORT/SEAM-MAP/REPRO
and actual Session.start, sticky ExpectedLocalWorld.initialize_world, snapshot
instantiate/admission/commit seams. Docs manifest3/3 fresharchive verified;
protected source unchanged. This design is accepted as implementation direction,
NOT source GO. Base remains reviewed c8+comment381/crates4dd,770/0/66/schema33.

## Root decisions / clarifications

- Approve opaque run identity + original/edited-descendant lineage, OUTSIDE Vm/
  State/format/schema. Mint once per successful continuity-enabled Session.start;
  ordinary/untracked sessions must not acquire a new Arc allocation or other
  pool bookkeeping. Plain manual snapshots/instantiate remain supported as now.
  No need to change PublicationOwner initialization or unedited continuity
  instantiate refusal. New start has distinct run, same source/job/Session ornot.
- Approve strong local snapshot leases (Rc is fine for this serial non-Send
  graph; Arc does not imply snapshot is Send). Selection never deep-clones VM;
  instantiate through existing admission does the existing one clone.
- Clear may reset affinity as design specifies, preserving monotonic ids. Make
  cross-pool RetentionId use fail typed rather than accidentally removing an
  entry with the same numeric id in another pool: bind an opaque pool identity,
  or avoid a transferable bare-id lookup/removal interface. No id wrap/reuse.
- RunToken identifies origin-group, NOT publication permission/current head.
  Captured head/world stay diagnostics. Every returned choice passes unchanged
  admit_main_suffix_edit with live latest request/head/verifiedworld; no caches,
  skipped guard/read/lookup/metadata/phase/root/ticket/receipt check.
- Same-Session clean fallback is NOT promised. Root source-verified that sticky
  initialize_world includes captured main/local entries and can refuse fresh
  start after edits. Expose an honest typed recommendation requiring a fresh
  Session where appropriate. No automatic start/tool/reset/reseed. Future proof
  must execute and record actual recovery, not assume sameSession works.
- Failure classifications retain exact candidate errors. Do not collapse caller
  job/source/digest mismatch into an advice that a request increment alone fixes
  it. Prefix filters only necessary-condition hints; full validator is proof.

## Coherent scope

Caller-supplied positive COUNT, one original run/Session/job/canonical source/
origin/original source version per affinity, edited descendants excluded. FIFO
retain eviction, deterministic prefix/rank ties, same-capture duplicate handling,
checked monotonic ids, clear/remove and lease lifetime. No byte/RSS/defaultcap/
auto cadence policy. Count2–4 is an experiment, not product memory guarantee.

Index copies small immutable binding/prefix diagnostics and only orders/rejects;
full admission once at most per remaining candidate, bounded by configured cap.
Read-only selection never registers source requests or changes owner/pool/files,
starts compile, clears resolver cache or creates another admission path. Keep
actual disk/memory origin, fresh candidate input handling and existing scalar/
read/import/publication invariants. No positive-only staging selector.

First proof should include **EndPreamble** fallback, e.g capacity4 with
EndPreamble +pages10/20/25 from ONE original progressive owner, then P0 and
same-directory publications. Put edits LATER→EARLIER and keep earlier revision's
later text: E1 end→C25, E2 middle→C20, E3 earlier→C10, E4 earlybody→preamble,
then repeat; actual choices depend on real buffered raw-prefix cursors, NOT
printed page labels. This avoids pretending a late snapshot can match after
an earlier prefix edit persists. Exact actual-prepass ordinary clean oracle
for every pass, no output/input aux reset/deletion/timestamp rewriting, real
stable aux, distinct PDF edits, immutable retained snapshots, request/head,
write-through inode/receipt facts. Additional capacity1 eviction/fallback and
lease-after-clear/evict proofs. Prefix screen pass/full-validation failure with
older valid fallback, semantic aux invalidation and actual freshSession/C2.

Required negatives: same-byte wrong Session/job/source/origin/version/newrun,
run mismatch/edited descendants, disabled/unsupported profiles, rawmain utility,
read-ahead/earliest prefix/no suffix, request notadvanced/wrong requestedbytes,
no candidates/ids/overflow/crosspool/stalelease, source/aux/lookup/alias/root
change before select or after selected and beforecommit, stale head/request,
ownerUnknown/partial behavior unchanged. Existing V1/manual snapshot/page/
progressive/continuity controls remain green. Actual mixed fieldSensitive/full
Stat and runtimeguards are accepted unchanged, not reimplemented here.

No selector performance/editor/publicAPI/sourceGO claim; no COW/fork/daemon/
poolallocator/capsule/schema/format/corpus changes. No automatic clean fallback.
Whole-feature independent DS pre-review and final native/genuine suite +SolHIGH
required before merge; root owns reviews and small repairs. Implementation owner
NO children/models/Arena/review launch. If incomplete, preserve unverified WIP
and keep any partial selection API closed/unavailable; never omit guard tofit.

Implementation+focused integration budget5–7h/cap8, absoluteSTOP22:00UTC before
00:55buffer. No final fullsuite yet (after coherent DS pre-review/repairs), no
reference/corpus/performance/format campaign. Same isolated feature/thread from
completed design; do not create extra worktree or rebuild existing foundation.

## Storage prerequisite

Root reclaimed only inactive compiler rlib/rmeta1513810453B/903files after
NOWRITERS,231 executable/format pinsunchanged; sixteenth.json. Freeafter
4637003776B (~4.32GiB). Firstbuild >=4GiB, later >=3GiB AND anticipated peak+
artifact allowance; check before each build/run/evidence stage, hardSTOPBEFORE
1.5GiB. Preserve all old sources/history/proofs/helpers/formats, canonicaltarget
serial only CARGO_INCREMENTAL0/-j1/TMPDIRvar/tmp. No cleanup during writer. If
unsafe stop/commit untestedWIP and handoff; root owns compiler-only cleanup.
Pricingguard SAME task updated/verified BEFORE paidlaunch. No providerbypass.
