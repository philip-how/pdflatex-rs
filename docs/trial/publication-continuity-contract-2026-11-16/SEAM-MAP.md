# Seam map: existing fields, new fields, exact producers

Status: design inventory at reviewed source `35b1c2c0`. Paths are relative to
the repository root. "New" means not present in source; no producer is
invented below.

## Existing types and fields to preserve

| Type (source) | Existing fields used | Why it matters |
|---|---|---|
| `Session` ([mod.rs:276](../../../crates/lrs-vm/src/session/mod.rs#L276)) | `identity`, `env.cwd`, `env.output_root`, `profile`, `resolver`, `format` | Scope key and process-local binding; no source epoch exists today. |
| `SessionProfile` ([mod.rs:100](../../../crates/lrs-vm/src/session/mod.rs#L100)) | `observation`, clock/terminal/stdin/profile | Continuity must be a separate opt-in; observation enabled is a prerequisite. |
| `SourceInput` ([mod.rs:233](../../../crates/lrs-vm/src/session/mod.rs#L233)) | `Disk{path}`, `Memory{logical_path,bytes}` | Memory request identity cannot be recovered from the VM overlay after the fact. |
| `CompileAttempt` ([mod.rs:598](../../../crates/lrs-vm/src/session/mod.rs#L598)) | `vm`, `phase`, `status`, `session_identity`, `session_cwd`, `session_format_sha256` | Commit lifecycle and exact session binding. |
| `SessionSnapshot` ([snapshot.rs:171](../../../crates/lrs-vm/src/session/snapshot.rs#L171)) | `identity`, `boundary`, `source_arg`, `capture_id`, `edit_baseline`, `vm` | Immutable checkpoint; `capture_id` is not a publication ticket. |
| `FileLayer` ([io.rs:332](../../../crates/lrs-vm/src/session/io.rs#L332)) | `cwd`, `output_root`, `overlay`, `log`, `pdf`, `handles`, `ledger`, `edit_guard` | No owner/head exists here; keep it that way. |
| `FileEntry` ([io.rs:244](../../../crates/lrs-vm/src/session/io.rs#L244)) | `target`, `base`, `origin`, `bytes`, `dirty`, `mtime`, `generation`, `publication_parent` | Rebind only `target.inode`, `base.kind`, `publication_parent`. |
| `Target` ([io.rs:205](../../../crates/lrs-vm/src/session/io.rs#L205)) | `id`, `path`, `entry_path`, `symlink`, `inode` | Canonical target plus exact entry spelling; no extension logic. |
| `BaseState` / `TargetKind` ([io.rs:222](../../../crates/lrs-vm/src/session/io.rs#L222)) | `Absent`, `Regular{nlink}`, `Other`, `mtime` | Strategy selection and stale absent/type checks. |
| `Committed` / `PublishedFile` ([io.rs:279](../../../crates/lrs-vm/src/session/io.rs#L279)) | roles and path/length only | Insufficient ownership receipt; `Published` PDF event is staged before durable commit. |
| `CommitError` ([io.rs:301](../../../crates/lrs-vm/src/session/io.rs#L301)) | `Preflight`, `EditEpochChanged`, `Partial`, `FatalAttempt`, `NotFinished` | Preserve ordinary diagnostics; add continuity-specific refusals. |
| `EditReadset` / `SessionEditAdmission` ([edit.rs:190](../../../crates/lrs-vm/src/session/edit.rs#L190)) | observations, local/resolver baseline, env, cwd, resolver; snapshot/source/prefix/readset | Immutable captured history. |
| `EditGuard` ([edit.rs:233](../../../crates/lrs-vm/src/session/edit.rs#L233)) | readset, source, admitted digest/len, late receipts, poison | Add derived expected world and physical preconditions; no readset mutation. |
| `LocalEntry` / `LocalBaselineFingerprint` ([observation.rs:375](../../../crates/lrs-vm/src/session/observation.rs#L375)) | root, rel_path, kind, symlink, len, mtime, inode, nlink, sha256 | Baseline is captured history; derive the current world separately. |
| `Observation` ([observation.rs:155](../../../crates/lrs-vm/src/session/observation.rs#L155)) | `Lookup`, `SourceOpen`, `Read`, `Stat`, `OpenInput`, `OutputWrite`, `OutputVersion` | Source of semantic truth; no receipt may rewrite these. |

## New seam additions

| Seam | New data / operation | Bound to existing source |
|---|---|---|
| Session owner | `ContinuityPolicy`, `Rc<RefCell<PublicationOwner>>`, `owner_id: Arc<()>` | `Session::start` ([mod.rs:475](../../../crates/lrs-vm/src/session/mod.rs#L475)) bumps `request_epoch`; default disabled path constructs nothing. |
| Snapshot | `request_epoch`, explicit owner handle beside `vm` | `CompileAttempt::snapshot` ([snapshot.rs:301](../../../crates/lrs-vm/src/session/snapshot.rs#L301)) attaches the captured baseline once; deep clone still sees only `Vm`. |
| Attempt ticket | `ContinuityTicket { key, request_epoch, expected_head, source_sha256, world }` | Attached at `start`, `instantiate` or `instantiate_edited`; not stored in `Vm`. |
| Expected world | `ExpectedLocalWorld` derived from captured `LocalBaselineFingerprint` plus receipts | Admission and pre-publication validation; original baseline remains immutable. |
| Owner advance | `apply_receipt` verifies/writes exact delta and increments `head` | `Committed` receipt; not a rescan. |
| Output rebind | `FileLayer::rebind_output_preconditions(&ticket)` | Exact output entries only, after `edit::derive` ([edit.rs:1776](../../../crates/lrs-vm/src/session/edit.rs#L1776)). |
| Receipt capture | `PublishedFileReceipt`, `PublicationReceipt`, `Committed.receipts`, `CommittedAttempt.continuity_head` | Built inside `FileLayer::commit` ([io.rs:1890](../../../crates/lrs-vm/src/session/io.rs#L1890)) after each write. |
| Refusal/unknown | `CommitError::{ContinuityRefused, ContinuityUnknown}`; `EditAdmissionError::{StaleSourceRequest, StalePublicationHead, ContinuityUnknown}` | Typed errors before/after the first durable write. |
| Guard world | `EditGuard.expected_local`, `EditGuard.physical_outputs` copied as plain data | `check_read`/`check_metadata` use derived current world for future reads; captured observations still come from `readset`. |

## Exact producer/seam behavior

| Seam | Current behavior (source) | Continuity action |
|---|---|---|
| `Session::start` | Clears resolver caches, builds `FileLayer`, installs memory overlay. No request/source revision. | Bump request epoch; deferred ticket; bind key lazily at snapshot capture. Memory request changes epoch even for identical bytes. |
| Snapshot capture | Deep-clones VM, then captures bounded local baseline on the clone ([snapshot.rs:301](../../../crates/lrs-vm/src/session/snapshot.rs#L301)). | Attach that baseline to owner as the only retained checkpoint; snapshot keeps original ledger/readset. |
| `open_output` / `open_log` / `publish_pdf` | Resolve target; record base kind/inode/parent; insert output entry ([io.rs:1356](../../../crates/lrs-vm/src/session/io.rs#L1356), [io.rs:1451](../../../crates/lrs-vm/src/session/io.rs#L1451), [io.rs:1671](../../../crates/lrs-vm/src/session/io.rs#L1671)). | No behavior change during execution. Receipts later describe these roles. |
| `preflight_commit` | Re-resolves target and compares `target.inode`, symlink, base kind, parent identity ([io.rs:1736](../../../crates/lrs-vm/src/session/io.rs#L1736)). | Check ticket world and physical preconditions first; then existing checks. Rebind supplies post-P0 inode/type for C-derived branches. |
| `commit` | Flushes, checks edit guard, sorts roles, writes log/outputs/PDF, reports path/length ([io.rs:1890](../../../crates/lrs-vm/src/session/io.rs#L1890)). | Same order; capture/verify receipt after each write; choose strategy from rebound `entry.base.kind`. |
| `write_direct` / `write_new` | Write-through existing files; temp+rename absent finals ([io.rs:1843](../../../crates/lrs-vm/src/session/io.rs#L1843), [io.rs:1847](../../../crates/lrs-vm/src/session/io.rs#L1847)). | Receipt requires same inode/nlink for direct, new regular inode for rename, unchanged parent identity. |
| `validate_readset` / `revalidate_local` | Readset observations then full local compare, main excluded ([edit.rs:718](../../../crates/lrs-vm/src/session/edit.rs#L718), [edit.rs:1052](../../../crates/lrs-vm/src/session/edit.rs#L1052)). | Semantics unchanged; local comparison uses derived expected world, never the raw scan. Main edit still excluded. |
| `EditGuard.check_read` / `check_metadata` | Late external reads/metadata checked against local baseline ([edit.rs:420](../../../crates/lrs-vm/src/session/edit.rs#L420), [edit.rs:475](../../../crates/lrs-vm/src/session/edit.rs#L475)). | Use derived expected world for future reads; captured observations still authoritative. |
| `Committed` | Only `log`, `outputs`, `pdf`, `journal`; PDF `Published` is staged before durable commit. | Add receipts; keep old fields/method; no claim that `Published` is a receipt. |

## Producer classification that must not change

- `SourceOpen` / `Read` / `OpenInput` = bytes (plus lines/range) + identity.
- `Stat` = `len`, seconds-resolution `mtime`, `inode`, `nlink`; overcaptured
  facts stay facts. No "same bytes therefore metadata-compatible" shortcut.
- `Lookup` = request/format/origin/absence/target; our own output can satisfy a
  prior absence and still invalidate.
- `OutputVersion` / `OutputWrite` = owned generation; never durable-input truth.
- Main raw utility observations (`MainSourceRawUtility`) remain a refusal for
  edit reuse; do not map them into publication metadata.
