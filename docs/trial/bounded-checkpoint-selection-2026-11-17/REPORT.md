# Bounded same-run checkpoint retention and selection — current contract

Status: source-backed design only. No source, test, build, corpus, format,
timing, manager/PLAN or helper change; no GO or implementation authorization.
Actual UTC 2026-11-17 ~12:48 start (Tuesday), docs/read-only slice.

Accepted base:

| Item | Value |
|---|---|
| Worktree head at start | `a278c6c4b5be1692f217fcdcf38bd4b9d034993d` |
| Accepted executable source | `c8a03d1695760c2ed06b732cded00d88c80b543f` + accepted comment `381fbb53` |
| Crates tree | `4dd5a417528d96c410dfa7ac3f30318686feaace` |
| Accounting (supplied, not rerun) | 770 passed / 0 failed / 66 ignored / schema 33 |
| Corpus (supplied, not rerun) | 106 verified passes; 14505 bug (strict FAIL) / 08149 NOVERDICT; font-six unchanged |
| Storage | no build/cleanup; actual free 3,171,094,528 B at design start; prior record `/var/tmp/latex-rs-cache-maintenance-2026-11-17-fifteenth.json` |

The prior `docs/trial/checkpoint-selection-design-2026-11-16/` packet was a
proposal against source 699/`35b1c2c0`. Its lineage/validator core is reusable
as background, but its **one-publication-per-retained-run** restriction is
stale, and its `InputEpochId`/`AuxOutStamp` index is not needed for this slice.
Nothing from that packet is imported as current source fact.

## 1. Decision

Add one crate-private, opt-in **bounded retention set** for complete
continuity snapshots from one original `Session::start` run, plus a read-only
selector:

1. The caller supplies a positive **count** capacity (`NonZeroUsize`). There is
   no byte/RSS budget, no default capacity, no automatic pause/capture cadence.
2. Retained entries are the existing full deep-copied `SessionSnapshot`s held
   as `Arc`s. Retention stores only a small immutable index record beside them.
3. Selection reads the current edited input, orders candidates by captured
   consumed raw-prefix length, rejects only on a condition that is also a
   necessary condition of unchanged admission, then calls the existing
   `SessionSnapshot::admit_main_suffix_edit` on each candidate in deterministic
   order, at most once per candidate. The first success is returned with an
   `Arc` lease. No admission result is cached; every selection is re-proved.
4. The selector is profile-scoped: continuity-enabled, observation-enabled,
   one original run, one `DocumentJobKey`. Ordinary/disabled sessions keep the
   existing manual snapshot path and cannot use this pool.
5. Failure is typed (`NeedsClean`, `NeedsNewSession`, `Unsupported`,
   `RequestNotAdvanced`, `WrongRun`, `NoPrefixCompatible`) with the owning
   component named. It never starts a compile, external tool, output reset or
   automatic clean pass.
6. The only publication seam remains an explicit finished branch commit through
   the existing `FileLayer::commit`, runtime `EditGuard` and continuity commit
   guard. The pool never publishes and never touches durable files.

## 2. Why the old single-publication restriction is stale

Current admission does not compare an old captured publication head or an old
captured world. `build_continuity_admission` requires only:

- a live continuity owner and the same `DocumentJobKey`;
- `owner.request_epoch() > snapshot.capture_request_epoch` (a newer explicit
  source request has been registered);
- the latest requested source digest to match the actual edited bytes;
- the owner's **current** `ExpectedLocalWorld`; and
- a fresh `ContinuityTicket` minted with the current request epoch/head/world
  (`edit.rs:2109–2190`).

`ContinuitySnapshot.capture_head` and `.world_digest` are captured diagnostics;
admission does not read them (`continuity.rs:1174–1180`). Therefore any retained
`C` captured during the original run can be admitted again after our own
publication, provided the **semantic** captured prefix/readset still validate
against current disk/resolver/input state. The accepted normal article
`C -> P0 -> E1 -> E2` proof and the accepted real-02010 same-`C` nine-successive-
edit run are the evidence; this design does not rerun them. Multi-publication
reuse is still not a blanket claim: every pass revalidates immutable
observations and the current local world.

## 3. Identity: what actually exists, what is missing

| Binding | Existing owner/fields | Status for retention |
|---|---|---|
| Same `Session` | `SnapshotIdentity.session: Arc<()>`, `cwd`, `format_sha256`; `same_session` (`snapshot.rs:164–170`, `457–461`) | exists; private accessor needed for pool affinity |
| Same job (actual) | `vm.job_name` set at start/`start_job` | exists |
| Same declared job/source scope | `DocumentJobKey { cwd, output_root, source_path, memory, job }` in `ContinuitySnapshot.key` (`continuity.rs:48–79`, `1174–1180`) | exists; `verify_source_request` already binds declared job/source to actual capture (`continuity.rs:1122–1169`) |
| Canonical main + origin | `MainSourceBaseline.canonical`, `entry_path`, `symlink`, `origin: Disk|SourceOverlay` (`edit.rs:140–161`) | exists |
| Original source version | `raw_len`, `raw_sha256`, `translated_lines_sha256`, `line_count`, `xord_sha256`, `open_seq` | exists |
| Consumed/buffered prefix | `MainPrefixIdentity.raw_prefix_len`, `raw_prefix_sha256`, `next_line`, translated/buffer/pending-token identity (`edit.rs:163–185`) | exists |
| Snapshot binding | `SessionSnapshot.capture_id: Arc<()>` | exists; **per snapshot, not a run** |
| Continuity capture facts | `ContinuitySnapshot.capture_request_epoch`, `capture_head`, `world_digest` | exist; diagnostic only, never an admissibility proof |
| Original run token | — | **missing** |
| Original vs edited-descendant lineage | — | **missing**; `CompileAttempt` has no lineage field (`mod.rs:760–780`), and `instantiate_edited` sets only the continuity ticket (`snapshot.rs:476–518`) |
| Pool entry id | — | **missing**; must be a new monotonic id, not `capture_id` |

Consequence: today two attempts with the same Session, job, source bytes and
cwd are indistinguishable as "same original run", and a snapshot taken from an
`instantiate_edited` branch can look like a new original snapshot. Retention
must not infer lineage from `capture_id`, timestamps, boundary/page count or
ticket presence. The smallest fix is an opaque process-local `RunToken(Arc<()>)`
minted once in `Session::start`, plus a lineage bit carried by
`CompileAttempt` and `SessionSnapshot`:
`Original { run }` or `EditedDescendant { run }`. Only `Original` snapshots are
retainable/selectable. No serialization, path, hash or public identity is added.

## 4. Contract

### 4.1 Pool affinity

`SnapshotRetention` is unbound until its first successful `retain`; that retain
fixes:

```
(session token Arc<()>, RunToken, DocumentJobKey,
 canonical main, entry_path/symlink, origin Disk|SourceOverlay,
 raw_len/raw_sha256/translated_lines_sha256/line_count/xord_sha256,
 actual vm.job_name)
```

Every later retain must match the bound tuple exactly (Arc pointer equality for
session/run; exact value equality for the rest). A different value is a typed
refusal (`DifferentSession`, `DifferentRun`, `DifferentJob`, `DifferentSource`,
`DifferentSourceOrigin`, `DifferentSourceVersion`), and the caller keeps its
`Arc`. `clear` empties entries and **resets affinity to unbound**, which is the
only explicit way to reuse one pool object for a new run; the id counter is not
reset. A new `Session::start` in the same `Session` is a new run and cannot be
mixed into a non-cleared pool. Cross-Session pools are independent; identical
bytes, job name or path do not make them interchangeable.

Retain also returns/refuses, non-destructively:

- a snapshot whose `continuity` is `None` (`ContinuityRequired`);
- an edited-descendant snapshot (`EditedDescendant`);
- `EditSnapshotBaseline::Unavailable(reason)` (`NotSelectable(reason)`);
- the same `capture_id` already retained (`AlreadyRetained(id)`: explicit,
  no eviction and no id change);
- id-space exhaustion before insertion (`IdSpaceExhausted`).

### 4.2 Index (orders/rejects only)

Each entry stores only immutable, cheap fields copied from the snapshot:

```
RetentionId(u64), Arc<SessionSnapshot>,
raw_prefix_len, raw_prefix_sha256, next_line, line_count,
capture_request_epoch, boundary: SnapshotBoundary, pages: i32,
(plus the bound affinity tuple)
```

`boundary`/`pages` are diagnostics, not semantics. The index contains no source
bytes, no VM clone, no aux/out classification, no resolver/local-baseline
result, no admission success/negative cache, no publication-head equality and
no RSS/byte estimate. Aux/out/lookup/root semantics stay exclusively with
`validate_readset`/`revalidate_local`/`revalidate_resolver` and the owner's
current `ExpectedLocalWorld`.

### 4.3 Selection algorithm

Input: the exact live `Session`, the caller's current `RunToken`, and the
current edited input (`EditedInput::Disk` or explicit memory bytes). The caller
must already have registered the explicit edit request through
`Session::request_source_revision` (`mod.rs:512–525`); selection never registers
one and never mutates the owner.

1. Refuse pool/session/run/owner mismatch before candidates
   (`WrongRun`; different Session is `NeedsNewSession`; missing/Unknown/scope-
   changed owner is `NeedsNewSession`). Require `owner.key()` to equal the
   bound `DocumentJobKey` and a `Current` world; otherwise typed refusal.
2. Read the current edited bytes once for screening. This read is a hint and is
   never passed to admission for a disk source.
3. Build the candidate order: `raw_prefix_len` descending, then `next_line`
   descending, then `RetentionId` descending. Ties are deterministic; no
   pointer/hash-map ordering.
4. Screen each candidate in that order:
   - `edited.len() < raw_prefix_len` → reject as prefix-incompatible;
   - `sha256(edited[..raw_prefix_len]) != raw_prefix_sha256` → reject as
     prefix-incompatible;
   - `owner.request_epoch() <= capture_request_epoch` → admission would fail
     its strict-newer-request gate; classify `RequestNotAdvanced` (a caller
     fix, not a semantic invalidation).
   The length/hash and epoch conditions are exactly conditions admission would
   recheck on the same bytes (`edit.rs:2065–2071`, `2140–2147`). A screen reject
   is not an admission proof; a screen pass is not admission either.
5. For each remaining candidate, call
   `snapshot.admit_main_suffix_edit(session, edited)` exactly once, unchanged.
   Stop at the first `Ok`. Cap the number of calls by the pool length, which is
   ≤ capacity. No retry, no second pass, no admission cache.
6. Return `Selected { id, lease: Arc<SessionSnapshot>, admission }`, or a typed
   no-selection outcome with per-candidate failure categories. Precedence when
   nothing is selected: `NoPrefixCompatible` if every candidate failed the
   length/hash screen; otherwise `RequestNotAdvanced` if every prefix-compatible
   candidate failed only the epoch screen; otherwise the admission-failure
   classification. Selection does not change the pool, snapshots, owner
   counters, guard or any durable file.

If the edited bytes change between the screen and an admission read, the
unchanged admission decides; the profile remains serial/no-concurrent-
filesystem-mutation. A later change after admission is caught by the branch
guard and commit guard.

### 4.4 Capacity, eviction, ties, ids

- Capacity is a caller-supplied `NonZeroUsize`; zero is unrepresentable. No
  default and no automatic sizing. Capacity 2–4 is a future test hypothesis,
  not product policy.
- Retaining into a full pool evicts the entry with the smallest `RetentionId`
  (oldest retain order) before insertion and returns it as `evicted` for
  diagnostics. FIFO is deterministic and uncalibrated; no coverage/prefix
  heuristic is invented. `remove(id)` is explicit.
- A duplicate `capture_id` returns the existing id; it never inserts a second
  entry, never evicts and never renumbers.
- `RetentionId` is a monotonic `u64` per pool object, checked with
  `checked_add`; it is not reused after eviction, removal or `clear`. On
  overflow the retain is refused and no entry is silently renumbered. Ids from
  different pool objects are not comparable.
- Double captures at the same prefix/page are two distinct ids; rank ties go to
  the newer id. They are expected to agree under unchanged external state; the
  test asserts actual agreement rather than relying on that expectation.

### 4.5 Lease lifetime, instantiate and commit

`Selected` owns the `Arc<SessionSnapshot>` and the non-`Clone`
`SessionEditAdmission`. Eviction, `remove` and `clear` only drop the pool's
`Arc`; they cannot orphan or invalidate a returned lease. `capture_id` remains
the admission-to-snapshot binding; `instantiate_edited` still checks it before
deep cloning (`snapshot.rs:476–518`). The id is diagnostic, not a capability.

The lease exposes only the existing private operations:
`Selected::instantiate(self)` consumes lease+admission and calls
`instantiate_edited`; it performs the only whole-VM clone in this flow.
Selection itself performs **no** VM clone; admission clones readset metadata and
a fresh resolver memo view, not the interpreter graph.

Between selection/instantiation and commit, the following remain owned and
guarded, with no selector waiver:

- owner request epoch/head/current-world digest
  (`ContinuityCommitGuard::verify_before_write`,
  `FileLayer::commit` pre-write block `io.rs:2458–2486`);
- captured main-source bytes/identity (`EditGuard::revalidate`,
  `edit.rs:643–694`; `MainSourceIdentity::verify_current`,
  `continuity.rs:1048–1115`);
- late external reads/lookups/scalar metadata (`EditGuard`), full captured
  readset, resolver and current local world before publication;
- physical output preconditions, receipt application and `head += 1`.

If the pool is cleared after selection, the branch still commits normally. If
another request/publication advances the owner epoch/head/world after selection,
the old branch's ticket is stale and commit refuses before the first durable
write (`ContinuityNotReady`/`ContinuityRefused`); it does not fall back to a
captured head, another entry or disk adoption. A `Partial`/`ContinuityUnknown`
outcome keeps its existing sticky `Unknown` semantics.

### 4.6 Current-world semantics after our own publication

- The captured observations, `local_baseline` and `MainSourceBaseline` are
  immutable history.
- The owner's `ExpectedLocalWorld` is the current mutable publication world;
  admission bakes it into the fresh readset and checks the live disk against it
  (`edit.rs:2085–2090`, `continuity.rs:1418–1459`).
- Any own-write receipt advances head and the world; it does not invalidate an
  old semantic prefix by itself.
- A changed semantic aux/input observation, changed source prefix, lookup
  presence/origin, root identity or local entry invalidates the candidate and
  requires a fresh pass and new checkpoint. The selector never injects new aux
  bytes into an old VM, never compares owned-output disk bytes as an input
  baseline, and never exempts log/PDF/aux/out paths.

### 4.7 Typed outcomes and owners

| Outcome | Causes (examples) | Owner | Permitted next step |
|---|---|---|---|
| `NeedsClean` | prefix edit before the earliest captured cursor; captured source/aux/input/stat/lookup/local-world mismatch; captured main identity/version changed; no candidate prefix-compatible | candidate readset / run | fresh compile pass and fresh `C`; no automatic start. A changed captured world may make the same continuity Session refuse re-init (`StaleWorld`), in which case a fresh Session is required |
| `NeedsNewSession` | different Session/cwd/format; resolver config/`ls-R`/aliases/env baseline changed; owner `Unknown`; `DocumentJobKey` scope changed; pool affinity mismatch not fixable by clear | `Session`/`PublicationOwner` | new `Session` (or explicit new pool for a new run) |
| `Unsupported` | continuity or observation disabled; snapshot profile not selectable; raw-main-utility/alias/loaded-checkpoint capture refusal | profile / capture | manual snapshot path only; no selector promise |
| `RequestNotAdvanced` | no explicit source request newer than the capture; latest request digest/identity mismatch | caller + owner request epoch | caller registers the current revision, then retries selection |
| `WrongRun` | current `RunToken` differs from pool run | caller/run lifecycle | use that run's pool or clear and start a new run/C |
| `NoPrefixCompatible` | all candidates screen out on length/hash | edit position | `NeedsClean` recommendation; fresh pass/C |
| `Selected` | first full admission success | unchanged admission | instantiate/continue/commit via existing path |

`NeedsClean`/`NeedsNewSession` are advisory classifications; the selector does
not perform the clean compile or create a Session. Exact candidate errors are
retained as small diagnostics (category + id) for the caller.

### 4.8 Important current-source limitation (blocker for "same-Session fresh pass")

`ExpectedLocalWorld::from_captured` includes **every** captured local entry,
including the main source, in `world_digest` (`continuity.rs:1241–1279`,
`1966+`). `Session::start` calls `initialize_world` on every start
(`mod.rs:626–646`), and `initialize_world` refuses a different digest
(`continuity.rs:425–444`). Therefore, after a main-source edit or an untracked
local/aux change, a fresh `Session::start` in the same continuity Session will
normally return `StaleWorld`; the practical clean pass is a **fresh Session**.
This design does not weaken that owner invariant and does not claim a
same-Session fresh pass. The proof plan must assert the actual owner outcome
rather than assume it. Admission from an older `C` is unaffected because
`validate_current` excludes the main source and the owner world is current
after own receipts.

## 5. Non-goals and non-claims

No public API, editor integration, daemon, auto-cadence, background settling,
COW/fork, pool allocator, byte/RSS budget, sold-memory estimate, durable
checkpoint format, cross-process reuse, crash atomicity, race-free claim,
selector performance claim, speed regression/benefit claim, corpus/format
change, schema change or ordinary/disabled path change. The accepted baseline
is direct copying; whole-process memory may later need measurement, but the
cap is a count, not an RSS promise. This slice does not authorize code.

## 6. Smallest coherent implementation plan

| Step | Change | Estimate |
|---|---|---|
| 1 | Add crate-private `RunToken(Arc<()>)` minted in `Session::start`; add `lineage` to `CompileAttempt`/`SessionSnapshot`; propagate in `snapshot`/`instantiate`; mark `instantiate_edited` as `EditedDescendant { run }`; add private accessors for session token/run/lineage | 0.75–1.25 h |
| 2 | New `session/retention.rs`: affinity, index, NonZero capacity, retain/remove/clear, monotonic ids, deterministic order/eviction, read-only selection and typed outcomes; `Selected` lease/instantiate wrapper | 1.75–2.5 h |
| 3 | Unit/negative tests for identity/lineage/cap/id/ties/eviction/clear/lease/screen/outcomes (no durable writes) | 1.5–2.5 h |
| 4 | Focused continuity integration proof + per-pass clean oracles | 2–3.5 h |
| 5 | Debug and one focused pre-review | 1–1.5 h |

Total **7–11 h** across two windows; implementation alone 4–6 h. No source GO or
new build follows from this estimate. A future build requires at least 3 GiB
free plus realistic peak/artifact allowance, with checks at build/run/evidence
stages and hard stop before 1.5 GiB; current free is below 3 GiB, so root must
approve storage first. This slice performs none.

## 7. Future proof checklist

Primary end-to-end (future, with accepted format and a fresh evidence dir):

1. One continuity `Session`, one original `Session::start` owner; manually
   pause/capture page 1/10/20/25 into a capacity-4 pool (2–4 is a hypothesis,
   not policy). Assert each snapshot is `Original`, has a continuity binding,
   `Available` edit baseline, same run/session/job/canonical source/origin/
   version; capture fingerprints and `capture_id`s are immutable.
2. Publish `P0` from the same owner. Copy the actual pre-pass directory to a
   clean ordinary oracle **before** publication; record actual per-pass
   outputs/terminal/status/durables/inventory. No template reset, no output
   timestamp rewrite, no deleted old outputs.
3. For each of several edits at differing unread suffix positions (including
   one repeat), write the edit, copy actual pre-pass state to a fresh clean
   ordinary oracle, register the explicit request, select. Assert the expected
   nearest candidate id (e.g. first-page edit falls back to page 1; mid edit
   page 10; later page 20; end edit page 25), full admission ran, then
   instantiate/continue/commit. Compare every pass exactly with its actual
   pre-pass clean oracle; assert no reset, capture fingerprints unchanged, and
   publication head increments exactly once.
4. Semantic invalidation: change aux/input bytes semantically after a capture
   (and separately a lookup presence/absence and a local root/entry change).
   Selection must return a typed no-selection (usually `NeedsClean`; `NeedsNew
   Session` if the owner world/root cannot be reinitialized); no branch, no
   durable change, no automatic compile. Then run the actual clean pass/C2 and
   verify its output versus the recorded oracle. Record the real owner result
   if the same continuity Session refuses `start` with `StaleWorld`.
5. Required negatives: read-ahead edit before the earliest cursor; edit equal
   to captured source (`NoUnreadSuffix`); wrong run/new `Session::start`; wrong
   Session (same bytes/cwd/job); wrong job; same bytes Disk vs SourceOverlay;
   different canonical/source version; edited-descendant retention/selection;
   raw-main utility/alias capture; empty pool; all-prefix mismatch; prefix
   screen pass but full admission failure with older valid fallback; double
   captures at same prefix/page; duplicate `capture_id`; cap=1 eviction, FIFO
   eviction, `remove`, `clear`, lease survival across eviction/clear, monotonic
   id (no reuse), id-space overflow; selection after clear/new run; stale
   request/head between selection and instantiate/commit; source/aux/lookup/
   root tamper between selection and commit (durables unchanged); wrong-run
   second pool; multiple Sessions/jobs; memory read-ahead.
6. Structural no-clone/no-write check: selection does not call
   `deep_clone_vm`, `Session::start`, `try_*`, `commit`, `request_source_
   revision`, resolver `clear_caches`, or any write; snapshot fingerprints and
   pool entries are unchanged after success and failure.

Every selected branch must pass the unchanged `admit_main_suffix_edit`; tests
must not call admission bypasses, cached outcomes or index-only shortcuts.

## 8. Open questions for root

1. Approve the private `RunToken`/lineage addition? Without it, retention can
   only be conservatively empty or unsound; there is no existing field to
   distinguish a new original run from a branch snapshot.
2. Accept that fresh pass/C2 after source/aux edits will normally be a new
   `Session` because the owner world is sticky? If same-Session fresh start is
   required, that is a separate owner change, not part of this selector.
3. Capacity policy remains caller-supplied and uncalibrated; no product default
   or RSS budget is proposed. A future direct-copy memory measurement is a
   separate task.
4. Root decides the next engineering brief; this packet is not code GO.
