# Private compiled in-memory snapshot core

Date: 2026-11-15/16 UTC. Status: **crate-private implementation with focused
and retained-fixture proofs; docs/evidence handoff**. This is not a public
API, CLI, daemon, editor, COW/fork path, page-retention policy, V12/V13
capsule, format change, or a claim of clean-build equivalence after external
input changes. Reviewed production accounting before this change was
628 passed / 0 failed / 66 ignored / schema 33.

Base: `c376c2e080dd89a15aa253d44640993cdc784dbd`
(`t3/compiled-session-snapshot`). Format:
`~/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt`,
SHA-256 `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`,
not rebuilt. Frozen ordinary CLI helper
`/var/tmp/lrs-session-r1-r5-2026-11-15/helpers/lrs-vm-release`, SHA-256
`ba99a5d5c7581066ca336389a387e3edd6430087b647f8abcaa4af4f42866d8a`,
not overwritten. Environment:
`SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`,
`CARGO_INCREMENTAL=0`, `-j1`, `TMPDIR=/var/tmp`, canonical serial target
`/var/tmp/hyperref-canonical-role-2026-11-15/target`. Storage stayed above
the 1.5 GiB stop line; no old artifact, helper, format, or history was
deleted.

## What was built

A new crate-private module
[`crates/lrs-vm/src/session/snapshot.rs`](../../../crates/lrs-vm/src/session/snapshot.rs)
captures the complete live `Vm` at one stable main-control boundary:

- `CompileAttempt::try_run_until(boundary)` runs the ordinary startup prefix,
  inserts `\everyjob` exactly once, then uses a **separate** control loop
  (`Vm::main_control_until`) that stops after fetch/reswitch and before
  dispatch. The ordinary hot loop keeps its original shape and pays no
  per-token callback.
- `CompileAttempt::snapshot()` stages a complete typed clone locally. A
  refusal leaves the owning paused attempt untouched and usable.
- `CompileAttempt::try_continue()` dispatches the already-fetched pending
  token exactly once, then falls back to the ordinary loop, and runs
  `final_cleanup`/`close_files_and_terminate` exactly once.
- `SessionSnapshot::instantiate(&session)` produces an independent paused
  attempt only for the same `Session` identity (opaque process-local handle),
  same canonical cwd and same immutable format SHA-256. Startup, format
  restore, `\everyjob` and source prefixes are not replayed.
- `AttemptPhase` (`Prepared`, `Running`, `Paused`, `Finished`, `Fatal`)
  forbids commit before completion, run-after-finish and continue when not
  paused. `CommitError::NotFinished` and `AttemptError` are the typed
  private refusals.

The exhaustive destructuring of `Vm` and `State` makes a new owner a compile
error until this module records an explicit capture decision.  Mechanical
`Clone` derives on existing owner types are crate-internal support for this
copy; the `session::snapshot` module and every snapshot operation stay
private, and no snapshot type is re-exported as public API. The deep copy
carries the live values, not `FormatState`: symbols, register files, node
arena, nest/alignment/box-scan state, fonts and parameter tables, hyphenation,
conditionals, input stack/buffers/`\read` streams and cursors, scanner runtime
and pending control token, page builder and marks, printing/log counters,
PDF object store, committed/current pages, image metadata and runtime bytes,
open imported PDFs and copied-object maps, font caches/attributes/codes/
expansion/VF, color/graphics/marks/metadata, regex match state, pending
objects, raw/loaded ledgers, session `FileLayer` overlay/log/PDF/output
handles/journal, captured terminal bytes, and fixed-clock/date state.

Boundaries:

- `EndPreamble`: main source is current, no page shipped, the job's aux has
  been read to EOF, and the pending token is at the top of `main_control`.
- `AfterFirstShipout`: first loop top with `total_pages >= 1`.

## Ownership audit and the alias bug found

`CharInfoStore` is the only reachable interior-mutable `Rc` in `lrs-vm`:
`Rc<RefCell<Vec<CharInfo>>>`. The capture uses an identity map keyed by the
actual source allocation, so one source `char_base` alias becomes one fresh
shared store in the snapshot, independent TFMs stay independent, and a branch
cannot mutate the snapshot or another branch. `State.fonts` is the only
reachable owner of a `CharInfoStore`; `PdfDocument` and the PDF font caches
own only immutable `Rc<FontFace>`, and `PdfFont`/`DescriptorState` hold that
same immutable face. `TokenList` (`Rc<[Token]>`), `FontFace`, `ParsedVf` and
packet `Rc<[u8]>` are immutable handles and keep source sharing.

The retained research `deep_clone_fonts` inserted a **clone** of the first
font's store into the alias map while returning the original copy's store.
That meant the first captured font and a later source alias received distinct
stores. The research fixtures had zero source alias groups, so their run did
not expose it. This implementation uses `entry(...).or_insert_with(...)` and
then `store.shared()` for every font, and the new synthetic shared-font test
checks source-to-snapshot alias identity and branch isolation. This is a real
correctness repair, not a normalization.

Imported `lopdf::Document` values contain no interior-mutable PDF state; the
only optional `Arc<dyn CryptFilter>` entries are immutable `&self` algorithm
objects in the vendored decoder. Attempt `Instant`/wall-time bookkeeping is
recreated rather than captured because it is process uptime, not TeX output
state; the semantic fixed-clock fields, PDF timer state and publication
buffers are captured.

`Arc<Kpse>` is shared deliberately: its `Mutex` state is lookup memo caches
with no TeX-visible mutation or output; the snapshot path never calls
`clear_caches`. `Host.term` and native file/stream handles are refused.
`Host::clone_session_host` also refuses forwarded terminal bytes, non-closed
stdin, and a live clock. A VM with `LoadedCheckpointTracking::Enabled` is
refused rather than dropping active checkpoint guards. Process-global
`TZ`/localtime, `PROGRAM_NAME`/native kpse `OnceLock`s, devices and external
file changes are outside this profile; the snapshot does not claim otherwise.

## Proof matrix

Retained-fixture campaigns were executed from the final test source with
`LRS_SNAPSHOT_PROOF=1` and `LRS_SNAPSHOT_OUT=/var/tmp/lrs-snapshot-evidence-2026-11-16`.
Every measured attempt starts from a fresh byte-and-metadata-identical copy
of the frozen baseline; the template is re-verified after every row. The
scripts use the compiled production snapshot core, not the research
thread-local `deepsnap` storage.

| Case | Boundary | Clean = same-owner = prefix = A = B | Union bytes | Union SHA-256 |
|---|---|---|---:|---|
| plain two-page | end-preamble | 5/5 identical | 18,242 | `79d8e348f1789acc06f6af5434ae39c5d548c3c998f321bf882026b014134c9d` |
| plain two-page | after-first-shipout | 5/5 identical | 18,242 | `79d8e348…` |
| hyperref + PNG/JPEG + imported PDF pass 2 | end-preamble | 5/5 identical | 45,167 | `db0101feb2ff0f335891a1f8d7ec17f63f8e01d62a16c4621b95fd80840dbf49` |
| hyperref + PNG/JPEG + imported PDF pass 2 | after-first-shipout | 5/5 identical | 45,167 | `db0101fe…` |
| arxiv-2401.02010 warm aux | end-preamble | 5/5 identical | 417,267 | `778086c7fc56e11b04473305075155ee8b9088c8d8f6caaa089cf9bdfea2a158` |
| arxiv-2401.02010 warm aux | after-first-shipout | 5/5 identical | 417,267 | `778086c7…` |

"5/5" is the clean full compile, the continuation of the same paused
attempt, the prefix branch (whose flushed paused bytes were checked as a byte
prefix of the final artifacts), and independent branches A and B instantiated
from one immutable snapshot. Actual output PDFs were also parsed with `lopdf`:
plain and hyperref are 2 pages, hyperref has at least two `/Image` XObjects
and at least one `/Link` annotation, and 02010 is 27 pages; the full byte
equality then covers every variant. A branch dropped before continuation cannot
affect a later branch. Full artifact bytes and terminal bytes were compared;
the union covers log, PDF and every dirty named output (aux/out).

Selected actual artifact rows (machine-derived from retained bytes):

| Row | PDF bytes / SHA-256 | log bytes / SHA-256 |
|---|---|---|
| plain end/after | 15,771 / `9d7b4becc853601643510ab9ca94b4de21693fc17ed36387e282a9e18cb66ff4` | 2,366 / `9c2f7721f22de540bc63d63749488a02d3095f2f992f07811b0ed62b6fe27558` |
| hyperref end/after | 33,506 / `104ca27c513820e6f1e6d5da858135ef21dce34f9689b7b3c32d38f865a7ff72` | 10,593 / `633401830a0e1e7a6921185230384c6973969de2068514ee0caaa290cb38e150` |
| 02010 end/after | 389,826 / `7700c65980807da3ae554e40d4898bd70bbf39f0aa3e220f43dca0ae7f5f98eb` | 18,281 / `ee6003d14fb7e28c9309a7be1eb68af8e34d8bc9e400ed00e8ab8f505b797bf8` |

Hyperref pass-2 aux/out are 696/372 bytes with retained hashes
`fb2ab98f…` and `3b8d7b40…`; the captured end-preamble state had 2 runtime
image byte entries totalling more than 10 KiB and at least one open imported
PDF, and after first shipout retained one committed document page. The
02010 case retained the 9,160-byte warm aux, 1,737-line source and 27 pages.
The report deliberately does not reuse the old inconsistent hyperref hash
table; all values above were recomputed from this campaign's retained bytes.

Lifecycle/refusal controls (11/11 recorded, each before a branch effect):
commit before run, run after finish, snapshot when not paused, active loaded
checkpoint guard, native handle, different session identity, live clock,
forwarded terminal, fatal/ finished state, fatal commit, and failed-capture
owner continuation. A
refused capture followed by clearing the injected handle on the **same**
paused attempt produced the exact clean artifacts and terminal bytes. A
different session with the same cwd/format was refused. Synthetic
`CharInfoStore` tests cover source alias preservation, independent stores,
snapshot/source isolation and two independent captures; the hyperref
retained-fixture branch mutation test appends to actual runtime image bytes,
removes an open imported-PDF cache entry, mutates a real font store, and
mutates copied scanner/buffer state, yet the immutable snapshot fingerprint
is unchanged and a later branch remains byte-exact.

Commit trials are isolated: the durable baseline inventory is verified
unchanged before commit, a branch's continuation publishes nothing, and one
explicit commit publishes bytes identical to the clean artifact union.

## Ordinary CLI control

`Vm::run` was split into the same startup prefix plus the same control and
finalization calls; the `&format` load-abort path still returns without
closing files exactly as before. The ordinary hot loop is unchanged and does
not call the pause path. A representative frozen-release comparison was run
for (a) a plain two-page article and (b) hyperref pass 2 from a frozen pass-1
aux/out baseline:

| Case | Result |
|---|---|
| plain | `diff -r` clean; PDF 15,759 B, SHA-256 `7cd93ed2bad77ac90218f4e1840307640527662a580ea985e15363cb4023d904` |
| hyperref pass 2 | `diff -r` clean; PDF 33,494 B, SHA-256 `f5e4d89ffb113649e698ce1961586f8e6edc95a142ded3c9798b8c0286a2030e` |

The compared union includes stdout, stderr, exit status, log, PDF, aux and
out. Raw ordinary-comparison directories are retained at
`/var/tmp/lrs-snapshot-ordinary-2026-11-16`. No hardware timing or
snapshot-speed claim is made; no matched timing campaign was necessary
because the measured continuation path is not the ordinary loop.

## Validation and accounting

Final full command, executed after the last source/test edit:

```
cargo test -j1 -p lrs-vm -p lrs-kpse
```

with the fixed environment and canonical target. Result: **635 passed / 0
failed / 66 ignored** across 25 test targets, exactly the 628/0/66 reviewed
baseline plus the 7 new snapshot tests. The three retained-fixture proof
tests skip with a printed reason unless `LRS_SNAPSHOT_PROOF=1`; the focused
plain/lifecycle/alias/commit tests run in the ordinary suite. The actual
final libtest executables are frozen at
`/var/tmp/lrs-snapshot-core-2026-11-16/helpers/`:

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| `lrs_vm-libtest-snapshot-core` | 97,416,776 | `61dad554c1c75894200fc9f4cec75e98775e624c7965ebe74253a1333fecb53c` |
| `lrs_kpse-libtest-snapshot-core` | 8,557,216 | `56544a56f3e455365e574c191aaf2df9ff70868edf9da377887f1bd496ddbd32` |

`lrs_vm-libtest-snapshot-core --list` is non-empty (341 named tests) and
contains the seven expected `session::snapshot_tests::*` names. The retained
research helper
`/var/tmp/latex-rs-snapshot-unread-frozen-2026-11-15/lrs_vm-libtest-unread`
(SHA-256 `71fe049d…`) was not overwritten.

Evidence files under `evidence/` hold machine-derived baseline/artifact/
terminal lengths and SHA-256 values plus the 11 refusal records. Raw bytes
for every evidence row are retained at
`/var/tmp/lrs-snapshot-evidence-2026-11-16` (5.5 MiB). `verify_evidence.py`
recomputes every artifact, union and terminal digest from those bytes,
checks the retained baseline copies against the baseline records, and checks
the refusal set; it deliberately treats the journal as diagnostic, not as a
dependency proof.

## Scope, unsupported states, and next work

Supported only: fixed clock, captured or closed terminal, closed stdin, a
session `FileLayer` that has not been committed, and the exact `Session`
identity/baseline that produced the snapshot. Refused: native handles,
forwarded terminal bytes, live clocks, interactive stdin, active loaded
checkpoint tracking, different session identity and unsupported actual
state. The snapshot continues captured inputs/effects only; it does not
accept changed source, does not replay startup/`\everyjob`/prefix, and makes
no clean-build-equivalence claim after external files, the system TeX
distribution, process `TZ` or resolver memo state change. This module does
not validate or relabel arbitrary new source-suffix edits; general
read-journal invalidation remains the next separate feature. No automatic
edit reuse, V13/capsule/FormatState roundtrip, public API/CLI/daemon/editor,
COW/fork/page-retention policy or new dependency was added. Publication
temp-name atomic counters and attempt `Instant`/wall-time bookkeeping are
transient, not semantic output state, and are not captured; the file-layer
journal is captured but remains diagnostic, not a dependency proof.

No corpus 106/108, reference, 14505/08149, font6, format-build or broad
timing campaign was run or changed; those counts remain outside this slice.
No Arena/GPT/Fable call was made, no PR was opened, no manager/PLAN file was
edited, and no main/trial/sibling branch was pushed. The only worktree
created was the authorized single pre-review child's isolated checkout; it
was left clean at its prepared commit and produced no review output.

Feature source/test commits: `37fe71fc`, `448708e4`, `ef927f5e`,
`d12d7236`, plus the tip commit containing this report. Evidence/docs
commits: `b2bbee99`, `31ec3160`, `7205b308`, `9b435b89`, plus the tip.

This is not a self-GO. The remaining acceptance is independent review of this
coherent delta on its exact head.

## Independent pre-review attempt

Exactly one authorized DeepSeek pre-review child
(`opencode/opencode-go/deepseek-v4.1-flash`, variant `max`, isolated worktree,
read-only brief/no-grandchildren/hard stop 00:45Z) was launched after the
first pushed proof head. Its provider required interactive command approval
for its first read-only command, which this implementation sub-agent cannot
grant, so it produced no findings, made no edits and ran no grandchildren; it
was canceled before review output. No child review coverage exists.

The final-head coverage is therefore the implementation sub-agent's own
source/test/doc review plus the retained campaigns. Self-review repairs after
the first pushed proof head: branch-to-branch shared-font assertions, an exact
job-aux filename match, parsed output-PDF page/image/link checks, atomic
evidence-row writes, and copied scanner-runtime assertions at the pause. Final
source/test head is `473c5a13`; the final docs/evidence head is the commit
containing this report. The root still owns independent review and the final
acceptance decision.

