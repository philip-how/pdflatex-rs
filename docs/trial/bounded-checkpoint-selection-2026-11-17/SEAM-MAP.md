# Current seam map — bounded same-run checkpoint retention/selection

Read-only inventory at accepted head `a278c6c4b5be1692f217fcdcf38bd4b9d034993d`,
accepted executable source `c8a03d1695760c2ed06b732cded00d88c80b543f` + comment
`381fbb53`, crates tree `4dd5a417528d96c410dfa7ac3f30318686feaace` (770/0/66,
schema 33 supplied). Line numbers are from the current working tree. "Addition"
is the proposed private delta; **none is implemented by this packet**.

## 1. Session, attempt and run identity

| Seam | Current owner/behavior (read) | Needed addition | Invariant |
|---|---|---|---|
| `session/mod.rs:587` `Session::start` | Clears resolver memo caches, captures clock/source arg, registers a continuity source request, captures the initial local baseline, calls `initialize_world`, creates `FileLayer`/`Host`/`Vm`, restores format, applies optional `job_name`, mints a continuity ticket (`606–725`) | Mint one `RunToken(Arc<()>)` per start and store it with `Original` lineage on the attempt | New start = new original run even with identical bytes/job; never serialize or path-derive |
| `session/mod.rs:512` `request_source_revision` | Explicit revision event; advances checked request epoch then returns token; does not admit/bind/write (`512–525`) | No change; selection must not call it | Caller owns registration; pool is read-only |
| `session/mod.rs:527` `request_source_key` / `continuity.rs:48` `DocumentJobKey` | Absolute caller spelling + cwd/output root + memory bit + declared job; `ScopeChanged` refuses a second key | No change; copy into affinity for identity only | Exact key equality; no canonicalization/extension guess in the key |
| `session/mod.rs:760` `CompileAttempt` | `vm`, source arg, phase, pause boundary, session identity/cwd/format SHA, optional continuity ticket (`760–780`) | Add run token and `Original|EditedDescendant` lineage; private accessors | Branch attempts share the parent run but are not original captures |
| `session/mod.rs:863` `commit` | Consumes finished attempt; builds commit guard; takes layer; `FileLayer::commit`; marks `Unknown` only on Partial/ContinuityUnknown (`863–932`) | No change | Pool never commits; one explicit commit per branch |
| `session/mod.rs:936` `continuity_guard_for_commit` | Rechecks ticket/owner, current world, source request/main identity; requires `Bound` or builds baseline (`936–1000`) | No change | Old captured head/world never permits a write |
| `session/snapshot.rs:306` `snapshot` | Requires paused/clean state, deep-clones VM, captures local baseline on clone, captures edit baseline; with a continuity ticket verifies request/source/job/current world and stores `ContinuitySnapshot` (`306–393`) | Copy run/lineage onto `SessionSnapshot`; no retention hook | Capture refusal leaves original paused owner usable; no automatic cadence |
| `session/snapshot.rs:173` `SessionSnapshot` | Identity, boundary, source arg, `capture_id`, edit baseline, VM, optional `ContinuitySnapshot` (`173–186`) | Add run/lineage; add private accessors for session token, run, lineage, prefix identity | Snapshot remains immutable/crate-private; `capture_id` per snapshot |
| `session/snapshot.rs:418` `instantiate` | Same-session/cwd/format check; refuses continuity snapshots; deep clones (`418–455`) | Copy lineage for the ordinary path; continuity refusal unchanged | No unedited continuity instantiation |
| `session/snapshot.rs:457` `same_session` | Session pointer + cwd + format SHA (`457–461`) | Keep as the cheap gate; affinity adds run/job/source | Same session/cwd is not sufficient reuse |
| `session/snapshot.rs:476` `instantiate_edited` | Checks `capture_id` pointer, deep clones, `derive`, rebinds output preconditions, carries admission ticket (`476–518`) | Mark the produced attempt `EditedDescendant { run }` | Admission token binds one snapshot allocation; derived branches are not candidates |

## 2. Edit baseline, admission and guard

| Seam | Current owner/behavior | Index use / change | Invariant |
|---|---|---|---|
| `session/edit.rs:147` `MainSourceBaseline` | file index, canonical/entry/symlink, inode/nlink at open, open seq, `Disk|SourceOverlay`, raw len/hash, translated hash, line count, xord hash | Copy into affinity/source key; compare exactly for same-run grouping | Same bytes in another file/origin/version are not interchangeable |
| `session/edit.rs:164` `MainPrefixIdentity` | `next_line`, line count, translated prefix hash, raw prefix len/hash, endlinechar, file/buffer/cursor state, pending token, input stack depth | Copy only `raw_prefix_len`, `raw_prefix_sha256`, `next_line`, `line_count` into the immutable index | Prefix hash is a necessary condition, never admission |
| `session/edit.rs:187` `EditSnapshotBaseline` | `Available { source, prefix }` or typed `Unavailable(reason)` | Retention refuses `Unavailable`; no inference from boundary/pages | Existing capture reasons/ownership unchanged |
| `session/edit.rs:213` `SessionEditAdmission` | Snapshot `capture_id`, source/prefix, replacement lines, edited bytes/hash, readset, optional continuity admission | Lease owns this non-`Clone` value; no new admission path | Only `admit_main_suffix_edit` produces it |
| `session/edit.rs:1656` `capture_edit_baseline` | Re-reads/rechecks main receipt/origin/nlink/aliases/raw utilities, computes prefix; returns typed `Unavailable` | No change; retention consumes only `Available` snapshots | Raw-main utility/alias/ambiguous state stays refused |
| `session/edit.rs:1896` `capture_prefix` | Validates buffer/cursor/line bytes and hashes raw prefix | No change | Prefix is capture-time fact; no global longest-common-prefix |
| `session/snapshot.rs:466` / `edit.rs:2040` `admit_main_suffix_edit` | Pure/read-only: `same_session`, `main_prefix_matches`, edited origin check, raw prefix hash, unread suffix, `build_readset`, continuity admission, `validate_readset`, env check (`2040–2107`) | **Caller unchanged, once per screened candidate** | The only admission source; no index shortcut |
| `session/edit.rs:2109` `build_continuity_admission` | Requires snapshot continuity, same key, live request epoch **strictly newer** than capture epoch, latest source matching edited bytes, live `Current` world; mints current-head/world ticket (`2109–2190`) | No change | Captured epoch/head/world are diagnostic; live owner state decides |
| `session/edit.rs:2236` `build_readset` | Clones ledger observations/local baseline/resolver baseline; fresh memo view; env/cwd | No change; selection does not build its own readset | No shared mutable resolver |
| `session/edit.rs:872` `validate_readset` | Re-reads every external source/read/stat/open-input/scalar, replays lookups, resolver config/`ls-R`/aliases, local world; rewrites comparison baseline | No change | Aux/input/lookup/root changes invalidate; no path exemptions |
| `session/edit.rs:1357` `revalidate_local` / `continuity.rs:1418` `ExpectedLocalWorld::validate_current` | Uses owner world when present; compares all non-main entries incl. metadata/hash and root identities | No change; index has no aux/out classification | Own outputs are current world, not input baseline |
| `session/edit.rs:1486` `main_prefix_matches` | Rechecks captured VM/buffer/cursor/pending token against captured prefix | No change | Never rewind/replay prefix; selection cannot synthesize state |
| `session/edit.rs:643` `EditGuard::revalidate` | Re-reads main bytes/hash/len/nlink; replays late lookups/resources/scalars; full readset before commit | No change | Selection→commit stale source/aux/lookup is poison |
| `session/io.rs:2409` `FileLayer::commit` | Flush, guard revalidate, roles, preflight, continuity verify/current world/main verify before first write (`2458–2486`), own-write receipts, head advance | No change; pool cannot call it | Guard failure before write leaves durables untouched |

## 3. Continuity owner and publication world

| Seam | Current fields/behavior | Selection use | Invariant |
|---|---|---|---|
| `continuity.rs:364` `PublicationOwner` | `owner_id`, optional key, latest source, request epoch, head, `Uninitialized|Current(world)|Unknown` | Read-only borrow for key/epoch/head/current world | Serial coordinator beside VM, not inside it |
| `continuity.rs:425` `initialize_world` | Initializes once from captured baseline; equal digest is idempotent; different digest refuses | Not called by pool | Sticky world; no disk re-seeding |
| `continuity.rs:450` `register_request` | Refuses second `DocumentJobKey`; advances checked epoch; latest source; no head/world change | Caller does this before selection | Selection never registers |
| `continuity.rs:483` `check_publication` | Owner/key/Unknown/request epoch/expected head exact checks | Called by admission/commit; pool may precheck state/key only | Old captured head never authorizes |
| `continuity.rs:518` `apply_verified_receipt` | Applies exact own-write delta, advances head; mismatch marks Unknown | No change; world advances after our publication | No invented rollback/reset |
| `continuity.rs:1174` `ContinuitySnapshot` | key, capture request epoch, capture head, world digest, main identity | Copy key/main; **ignore capture head/world for admissibility** | Captured facts are immutable history/diagnostics |
| `continuity.rs:988` `MainSourceIdentity` | canonical/entry/job/origin/raw len/hash/inodes; `verify_current` at commit | No change | Late source tamper/alias refused |
| `continuity.rs:1232` `ExpectedLocalWorld` | Roots/identities/caps/entries/world digest; `from_captured` includes the main entry; `validate_current` excludes main for comparison; `apply_receipt` exact delta | Read current world only via admission; pool stores no world | Full local-world ownership remains here |
| `continuity.rs:1966` `world_digest` | Digests roots, identities, caps, every captured entry incl. main source | Not copied into index | Any new start after a local source edit normally differs; see REPORT §4.8 |

## 4. Proposed retention module seams (new, private)

| Proposed item | Reads/calls | Writes | Notes |
|---|---|---|---|
| `session/retention.rs` `SnapshotRetention::new(NonZeroUsize)` | none | none | Count bound; no default/RSS budget |
| `retain(&Session, Arc<SessionSnapshot>)` | snapshot `edit_baseline`, `continuity`, `vm.job_name`, `capture_id`, new run/lineage accessors; `same_session` | pool vector + id counter | Refuses wrong scope/run/job/source/origin/version, edited descendant, unavailable baseline, duplicate; FIFO eviction |
| `select(&Session, &RunToken, EditedInput)` | owner key/state/current world; source bytes read for screen; `snapshot.admit_main_suffix_edit` per ranked candidate | none | Read-only; ≤ pool length admission calls; no retry/cache |
| `Selected` lease | owns `Arc<SessionSnapshot>` + `SessionEditAdmission` | none | Eviction/clear cannot orphan; `instantiate` consumes both |
| `remove`/`clear`/`Drop` | none | pool ownership only | `clear` unbinds affinity, keeps monotonic id; no resolver/durable effect |
| Screening/rank | stored `raw_prefix_len/sha`, `next_line`, `capture_request_epoch`, id | none | Reject only admission-necessary epoch/length/hash conditions; rank desc prefix/next_line/id |
| Typed outcomes | candidate `EditAdmissionError`, owner state, affinity | none | `NeedsClean`/`NeedsNewSession`/`Unsupported`/`RequestNotAdvanced`/`WrongRun`/`NoPrefixCompatible` |

## 5. Index versus validator (explicit distinction)

- **Index/debug metadata**: run/lineage, session token, job key, source identity,
  prefix length/hash, next line, boundary, pages, retain id/order. It may
  order and may reject only when the same condition necessarily fails the
  unchanged admission on the same current bytes.
- **Real semantic validator**: `admit_main_suffix_edit` →
  `main_prefix_matches` + edited origin/prefix/suffix + `build_readset` +
  continuity current world/request/head + `validate_readset` (external reads,
  stats, scalar probes, lookups, resolver, local world). Only this produces a
  `SessionEditAdmission`.
- **Commit authority**: branch `EditGuard`, continuity commit guard,
  preflight/physical preconditions and receipt application. The pool never
  substitutes for any of these.
- **Never in the index**: source/dependency bytes, admission success/negative
  cache, capture-head equality, aux/out role guesses, path exemptions, resolver
  results, local-baseline result, RSS/byte estimate, pointer-derived order.

## 6. Seams deliberately unchanged

- `dispatch.rs` normal/pause-capable loops; `main_control` and
  `main_control_continue_until`: no retention hook, no per-page branch.
- Ordinary CLI/main-control and ordinary disabled commits: no extra walks,
  hashes, receipts or pool work.
- `Session::start` resolver `clear_caches` and initial baseline capture: only
  the normal attempt start; selection never clears caches.
- `FileLayer` write order, preflight, output/log/PDF handling and journal.
- `EditGuard` late-resource/lookup caps and poison semantics.
- `admit_main_suffix_edit`, `instantiate_edited`, `commit`: unchanged except
  the new private lineage marker on derived attempts and the selection wrapper
  that calls the existing methods.
- format/schema/corpus/gates/font-six/V12 and all protected source.
