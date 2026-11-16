# Source seam map — bounded same-run checkpoint retention/selection

Status: docs-only inventory at base `deed58be695c31365e98f378e5cfd48b50bf975a`,
reviewed source `35b1c2c02cf8bfa34f0382f867d8f12e5fda29ff`, crates tree
`1d04032fdb2a093a0d6be03b6ad27a04de30d49e`. Every "current" row was read in
the working tree; "addition" is the proposed private delta, not code written by
this task. Paths are relative to the crate source.

## 1. Ownership and lifecycle seams

| Seam | Current owner/behavior | Needed addition | Invariant |
|---|---|---|---|
| `session/mod.rs:475` `Session::start` | Clears volatile resolver memo caches, builds `FileLayer`/`Host`/`Vm`, restores format, applies optional `job_name`; returns `CompileAttempt` | Mint `RunToken(Arc<()>)` once per attempt; store it on the attempt with the actual job identity | Run token is opaque, process-local, never serialized or path-derived |
| `lib.rs:1741` `start_job` / `input.rs:205` `start_input` | Starts the job, opens the log once job name is known; a job name may come from the request or from the first input file name | Capture the actual `vm.job_name` at snapshot; do not derive it from `source_arg` or a path suffix | Same source bytes under another job name are not interchangeable |
| `session/mod.rs:598` `CompileAttempt` | Owns `Vm`, `source_arg`, setup/run timings, status/phase, pause boundary, session identity/cwd/format | Add `run: RunToken`, `lineage: SnapshotLineage`; expose crate-private accessors | A branch from an edited snapshot is `EditedDescendant`, never a new original run |
| `session/snapshot.rs:301` `CompileAttempt::snapshot` | Deep-clones VM; captures local baseline on the clone; captures edit baseline; new `capture_id` | Copy run/job/lineage onto the snapshot; optionally return an explicit `Unavailable(EditedDescendant)` edit baseline | Ordinary continuation and refused-capture semantics unchanged |
| `session/snapshot.rs:171` `SessionSnapshot` | `identity { session, cwd, format_sha }`, `boundary`, `source_arg`, `capture_id`, `edit_baseline`, `vm` | Add run/job/lineage and any small index accessors; do not add raw source/dependency bytes | Snapshot remains immutable and crate-private |
| `session/snapshot.rs:358` `SessionSnapshot::instantiate` | Requires same session handle, cwd and format SHA; deep-clones the captured VM | Copy run/job/lineage from the snapshot | Does not replay startup/prefix; existing semantics preserved |
| `session/snapshot.rs:387` `same_session` | Session pointer + cwd + format SHA | Keep as the cheap session gate; selection adds run/job/source/resolver/input checks | Never treat same session/cwd as sufficient for reuse |
| `session/snapshot.rs:396` `admit_main_suffix_edit` | Delegates to `edit::admit`; pure/read-only | No change; selection must call it, never bypass | Only full admission produces a token |
| `session/snapshot.rs:406` `instantiate_edited` | Checks `capture_id`; deep-clones; `derive`; paused attempt | No change; `derive` records `EditedDescendant` lineage on the branch | Admission token is bound to one snapshot allocation |
| `session/mod.rs:681` `CompileAttempt::commit` | Consumes a finished attempt; `FileLayer::commit`; publication timing | No change; selected branches commit through the same path | Pool/index never publishes |
| `session/snapshot.rs:196` `try_run_until` | One explicit boundary, normal startup prefix, no prefix replay | No automatic retention hook | No every-page cadence |
| `session/snapshot.rs:248` `try_continue_until` | Same owner, pending token once, later absolute target | No change; caller may capture another snapshot manually | Pending token is never refetched/replayed |
| `session/snapshot.rs:285` `try_continue` | Continue paused owner to completion, one final cleanup | No change | Existing old continuation path preserved |

## 2. Edit baseline and source-version seams

| Seam | Current fields/behavior | Needed index use | Gap |
|---|---|---|---|
| `session/edit.rs:140` `MainSourceBaseline` | `file_index`, `canonical`, `entry_path`, `symlink`, `inode_at_open`, `nlink_at_open`, `open_seq`, `origin`, `raw_len`, `raw_sha256`, `translated_lines_sha256`, `line_count`, `xord_sha256` | Copy into `SourceKey`; require canonical/origin/version equality within one retained run | No run/job/parent lineage in this struct |
| `session/edit.rs:157` `MainPrefixIdentity` | `next_line`, `line_count`, translated prefix hash, `raw_prefix_len`, `raw_prefix_sha256`, endlinechar, file-level/cursor/buffer identity, pending token/reswitch/cur cmd/chr/tok, input-stack depth | Copy the small prefix fields into `PrefixKey`; rank by `raw_prefix_len` and test `raw_prefix_sha256` | Snapshot does not retain original raw bytes, so a global "longest common prefix" is not computed |
| `session/edit.rs:1253` `capture_edit_baseline` | Rejects disabled observation, missing/overflowed local baseline, missing resolver baseline, missing/multiple source receipts, non-identity xord, no unread suffix, changed source, second main occurrence, main raw utility, aliases; computes raw prefix | No change; retention consumes `Available` only | Edited descendants are not explicitly tagged at capture today; add lineage refusal |
| `session/edit.rs:1489` `capture_prefix` | Validates current buffered line/cursor/endlinechar and hashes raw prefix | No change | Prefix hash is candidate-local, not a global original raw prefix |
| `session/edit.rs:1616` `raw_prefix_len` | End of physical line `lines` in raw bytes | No change | No raw bytes retained beyond hashes |

## 3. Admission, local baseline and resolver seams

| Seam | Current fields/behavior | Needed index use | Invariant |
|---|---|---|---|
| `session/edit.rs:1633` `admit` | `same_session`, `main_prefix_matches`, edited raw/prefix, translated prefix, unread suffix, `build_readset`, `validate_readset`, `env_matches` | Called once per candidate in ranking order; never short-circuited or synthesized | This is the only admission source |
| `session/edit.rs:1740` `build_readset` | Clones `ledger.entries()`, local baseline, resolver baseline; fresh resolver memo view; env digest/cwd | No change; selection must not create its own readset | No shared mutable resolver |
| `session/edit.rs:718` `validate_readset` | Re-reads external sources/reads/stats/open-inputs, replays lookups with a fresh view, revalidates resolver, rewrites local baseline | No change | Index metadata never replaces these reads |
| `session/edit.rs:1052` `revalidate_local` | Re-captures every local entry; compares relative path/kind/len/mtime/inode/nlink/symlink/hash; excludes only the main source | Selection must not add aux/out/log/PDF exemptions; old snapshots fail after publication | Conservative all-entry equality is intentional |
| `session/edit.rs:1104` `revalidate_resolver` | Re-reads config files, `ls-R`, `aliases`; presence/absence checked | No change | Resolver config/DB change is `NeedsNewSession`/refresh |
| `session/edit.rs:1175` `main_prefix_matches` | Rechecks file `next`, line count, translated whole/prefix, endlinechar, buffer/cursor, pending token/reswitch/cur command | No change; full admission after prefix gate | Never rewind cursor or replay prefix |
| `session/edit.rs:550` `EditGuard::revalidate` | Main source bytes/hash/len, late lookups, late resources, full `validate_readset` | No change; selected branch guard is independent of the pool | Commit poison before publication |
| `session/edit.rs:420` `check_read` / `475` `check_metadata` | Event-time external/main/late-resource checks; owned output ignored by phase | Index must keep owned output separate | Never compare owned output to disk |
| `session/edit.rs:906` `validate_external_identity` | Re-checks inode/nlink | No change | Metadata identity is not a path-only claim |
| `session/edit.rs:936`/`977`/`1016` lookup replay | Resolves local/byte/Kpse lookups and late lookups with fresh memo view | No change | Missing→present/shadowing refuses |

## 4. Observation and event-time seams

| Seam | Current fields/behavior | Needed index use | Gap |
|---|---|---|---|
| `session/observation.rs:81` `TargetIdentity` | `id`, `entry_path`, `symlink`, `inode`, `nlink` | Copy target ids/metadata into `AuxOutStamp` | No run/job identity in target; supplied by snapshot |
| `session/observation.rs:120` `SourceOrigin` | `Disk`, `SourceOverlay`, `OutputOverlay` | Source key must distinguish `Disk` vs `SourceOverlay`; `OutputOverlay` is not a source input | Do not turn memory overlay bytes into a disk identity |
| `session/observation.rs:127` `ReadPhase` | `ExternalInputBaseline`, `SourceOverlay`, `OwnedOutput { generation }` | `AuxOutStamp.phase`; only external stamps prefilter durable disk | No dedup across phases |
| `session/observation.rs:155` `Observation` | Lookup/source-open/read/stat/open-input/output-write/output-version/overflow | Scan read-only at `retain` to build `InputEpochId`/`AuxOutStamp` | No small summary field today |
| `session/observation.rs:231` `ResolverBaselineIdentity` | Progname/engine/cwd/extension/casefold/env SHA/config/database/digest | Copy `digest`/`env_sha256` into `SnapshotKey` | Not currently in snapshot identity |
| `session/observation.rs:394` `LocalBaselineFingerprint` | Roots/caps/entries/overflow/hashed bytes; entries include root/rel/kind/symlink/len/mtime/inode/nlink/sha | No index bytes; full admission owns it | Includes outputs; no role exemption |
| `session/observation.rs:605` `ObservationLedger` | Policy/entries/sequence/overflow/unavailable/hashed bytes/resolver/local baseline | Read-only source for `InputEpochId`; retention requires enabled/non-overflow/selectable | No epoch summary |
| `session/io.rs:637` `read_phase` | Stamps phase at the actual read; output overlay generation | Keep the index phase values exactly as produced | Never infer phase from a final path list |
| `session/io.rs:1199` `note_source_open` | Source receipt target/origin/raw/translated hashes/lines | Aux/out source-open stamps use this actual receipt | No job-name classification here |
| `session/io.rs:1356` `open_output` / `2110` `write_at` | Owned output version generation 1; writes increment generation | `AuxOutStamp` for owned output records generation; not compared to disk | Do not treat output bytes as input baseline |
| `session/io.rs:1890` `FileLayer::commit` | Flushes outputs/log; guard revalidate; then log/outputs/PDF publication | No change; selection must never call commit on a pool/snapshot | Pool cannot publish |

## 5. Proposed retention/selection module seams

| Proposed item | Calls/reads | Writes | Notes |
|---|---|---|---|
| `SnapshotRetention::new(capacity: NonZeroUsize)` | none | none | Count bound; no default production capacity |
| `retain(snapshot: Arc<SessionSnapshot>)` | snapshot key/prefix/ledger/lineage; `Arc` clone | pool vector only | Refuses non-original/disabled/unavailable/different scope; eviction documented |
| `select(&self, session, edited)` | index gates; edited bytes read; `snapshot.admit_main_suffix_edit` per candidate | none | Read-only; returns Arc lease + admission or typed decision |
| `remove`/`clear`/`Drop` | none | pool ownership only | No resolver clear, no durable write |
| Eviction | retain order | pool vector only | Initial hypothesis: oldest retain id; deterministic, uncalibrated |
| Ranking | prefix key | none | `(raw_prefix_len desc, next_line desc, retain id desc)`; no pointer ordering |

## 6. Data that must **not** be added to the index

- Original raw source bytes or a mutable copy of the edited source: hashes and
  prefix lengths are sufficient for ranking; full admission reads actual
  current bytes.
- New path exemptions for aux/out/log/PDF: the current local baseline is
  all-entry; a future output-generation model is a separate reviewed slice.
- A byte/RSS budget or per-snapshot inferred byte count: snapshots are full
  deep copies; capacity is a count chosen by the caller from measured memory.
- A serialized run id/job key: `RunToken` is process-local `Arc<()>` identity;
  no path/hash-derived fictional identity.
- A shared resolver memo cache or global snapshot pool: snapshot selection is
  process-local, single-threaded and per-run.

## 7. Seams deliberately unchanged

- `dispatch.rs` normal and pause-capable loops: no retention hook, no per-token
  branch.
- `main_control`/ordinary CLI: no automatic pause or snapshot.
- `Session::start` resolver `clear_caches` behavior: only the ordinary attempt
  start; selection never clears the shared resolver.
- `FileLayer` output/open/write/publication order: unchanged.
- `EditGuard` late-resource/late-lookup caps and poison behavior: unchanged.
- `admit_main_suffix_edit`/`instantiate_edited`/`commit`: unchanged except for
  the new lineage marker on derived branches and the selection wrapper that
  calls them.
- schema/format/corpus/gates/font six/V12: unchanged.
