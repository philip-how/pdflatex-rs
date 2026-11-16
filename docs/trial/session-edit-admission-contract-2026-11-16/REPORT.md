# Main-source unread-suffix edit admission contract

Date: 2026-11-16 UTC. Status: **docs-only design contract; no source/test
change, build, benchmark, review, PR, new worktree, or main/trial/sibling
push**. Base `89ce2e8ddeb42e3720d61e3dcba12887ec8a27ef`; supplied accounting
remains 635 passed / 0 failed / 66 ignored, schema 33. This report does not
change corpus 106+ limits, font 6 or any gate.

Actual UTC at start: 23:54Z Sunday; this slice is bounded by the 00:40Z cap
(report delivered before it) and the absolute paid stop 00:55Z.  MANAGER-NOTES
and the reviewed snapshot report/ROOT-ERRATA were read first.  No strategic
Arena reserve, agent child or model call was used; no strategic stall occurred.

## Question and answer

Can one compiled `SessionSnapshot` safely accept an edit confined to the
**unread main-source suffix**, without another checkpoint/capsule and without
turning the diagnostic journal into a dependency proof?

Yes, for one deliberately narrow private profile, if the snapshot gains a
typed **main-source edit baseline** and a **complete external-observation
readset**, and the derived branch carries a runtime external-view guard.  The
profile is:

> `session-main-unread-suffix-r1`, crate-private, fixed clock, captured/closed
> terminal, closed stdin, uncommitted session `FileLayer`, same `Session`
> identity/cwd/format, one main `FileData` occurrence, identity character
> translation, disk or memory main source, no main-source raw utility or second
> whole read before capture, and no external input change except the main
> source's unread suffix.

The contract is **admission or refusal**, not repair:

1. Validate every immutable input the attempt already observed.
2. Require the edited source's raw bytes through the end of the buffered line
   to be byte-identical, and require a genuinely different, nonempty unread
   suffix.
3. Derive a branch that rewrites only the main `FileData.lines[next..]` (and,
   for a memory source, the read-only source overlay bytes).
4. Install a fresh resolver memo view and a private guard. Any later external
   observation outside the validated readset poisons the branch, so its
   explicit `commit` publishes nothing.
5. On any failure before branch derivation, leave the snapshot, paused original
   and durable outputs untouched and return a typed reason. The engine does not
   start an automatic clean compile.

The guard is part of admission, not an optional extra: without it, a future
package/image lookup could read changed disk (or a stale resolver memo) after
admission and the branch would no longer match a clean compile from the same
baseline.  A positive-only prototype without the guard is not a sound
incremental-editing milestone.

The retained unread-suffix research is evidence that this mechanism can work
on controlled fixtures; its fixture freeze is not this contract and must not be
presented as general admission.  Its targeted digest also does not prove the
absence of hidden dependencies.  This contract replaces the fixture freeze with
the typed receipt/readset/guard above.

## What the snapshot actually carries, and what is missing

The reviewed core captures a complete typed `Vm` at one boundary
([snapshot.rs:83](../../../crates/lrs-vm/src/session/snapshot.rs#L83),
[snapshot.rs:214](../../../crates/lrs-vm/src/session/snapshot.rs#L214),
[snapshot.rs:277](../../../crates/lrs-vm/src/session/snapshot.rs#L277)).  It
contains every `FileData.lines` bank, the input stack/buffer/cursor, the pending
`after_token`, PDF/image/import/font runtime state and the attempt-local
`FileLayer` overlay ([io.rs:323](../../../crates/lrs-vm/src/session/io.rs#L323)).
That is sufficient to continue captured bytes.  It is **not** sufficient to
prove which external bytes produced the captured state.

Specifically, the current data is missing:

| Needed proof | What exists now | Missing producer/data |
|---|---|---|
| Exact original main raw bytes and raw prefix | `FileData` holds only translated, trailing-space-stripped lines and `next` ([lib.rs:141](../../../crates/lrs-vm/src/lib.rs#L141)); `read_source_lines` returns raw but the caller drops it after splitting ([io.rs:652](../../../crates/lrs-vm/src/session/io.rs#L652), [input.rs:171](../../../crates/lrs-vm/src/input.rs#L171)); the journal has only `prefetched_bytes` | source receipt at open: canonical/entry/symlink/inode, raw length+SHA-256, xord digest, translated-line digest; at snapshot, verify the whole raw file still matches the receipt and compute raw prefix length/hash through `FileData.next` |
| Content of whole/range/digest reads | `JournalEvent::Read` has only `result_len` ([io.rs:110](../../../crates/lrs-vm/src/session/io.rs#L110)); no hashes | typed `ReadObservation` with result SHA-256 and full-file SHA-256 (the range path already materializes the full file at [io.rs:686](../../../crates/lrs-vm/src/session/io.rs#L686)) |
| Lookup identity, not just spelling | `Lookup` records request bytes, format, path and `via`, but not canonical id, entry spelling, symlink value or inode ([io.rs:79](../../../crates/lrs-vm/src/session/io.rs#L79), [io.rs:498](../../../crates/lrs-vm/src/session/io.rs#L498)) | typed `LookupObservation` carrying `Target` identity and resolution origin; absence as a first-class event |
| Metadata identity | `Stat` has len/mtime only; `stat_identity` synthesises a disk inode from path/generation and cannot see a same-size, same-mtime rewrite ([io.rs:712](../../../crates/lrs-vm/src/session/io.rs#L712), [io.rs:728](../../../crates/lrs-vm/src/session/io.rs#L728)) | len, mtime, real inode/nlink, plus the content digest from the corresponding read observation |
| Event-time output version | Overlay entries have `origin`, `dirty`, `generation`, base state and target ([io.rs:199](../../../crates/lrs-vm/src/session/io.rs#L199), [io.rs:238](../../../crates/lrs-vm/src/session/io.rs#L238)); journal records opens/writes | phase-tagged receipts binding `(target, generation, event seq)` so aux/out input baseline is never confused with the same path's later owned-output prefix |
| Resolver launch baseline | `Kpse` has config/DB plus volatile memo caches ([lrs-kpse/lib.rs:46](../../../crates/lrs-kpse/src/lib.rs#L46)); `Session::start` clears caches ([session/mod.rs:433](../../../crates/lrs-vm/src/session/mod.rs#L433)), `instantiate` does not | private immutable resolver-baseline fingerprint over effective config files/environment/cwd/progname/casefold/extension policy and `ls-R`/`aliases` bytes; private fresh memo view for a branch |
| Environment/clock/translation identity | Snapshot binds session identity, cwd and format SHA; host carries fixed clock, date policy, xord and translate display | bind the environment fingerprint, xord digest and translate file digest in the edit baseline; refuse non-identity xord in r1 |

The loaded checkpoint's `RawFileObservation`/`RawFileObservationPhase` types are
deliberately **not** reused ([lib.rs:519](../../../crates/lrs-vm/src/lib.rs#L519),
[lib.rs:568](../../../crates/lrs-vm/src/lib.rs#L568)): session VMs construct with
`LoadedCheckpointTracking::Disabled`
([session/mod.rs:483](../../../crates/lrs-vm/src/session/mod.rs#L483)), so those
ledgers are empty.  V12's capsule/preview machinery is also out of scope.

The journal remains diagnostic.  It is bounded and may overflow
([io.rs:23](../../../crates/lrs-vm/src/session/io.rs#L23)); it must never be the
admission proof.  The new readset is a separate typed owner with
refusal-on-overflow.

## The main suffix contract

### Captured edit baseline

Add to `SessionSnapshot` a private, optional baseline captured at snapshot time
(not serialized, not public):

```rust
pub(crate) struct MainSourceBaseline {
    pub file_index: usize,                 // 0
    pub canonical: PathBuf,                // Target.id
    pub entry_path: PathBuf,               // spelling used to open
    pub symlink: Option<PathBuf>,
    pub inode_at_open: Option<(u64, u64)>,
    pub open_seq: u64,
    pub origin: MainSourceOrigin,          // Disk | SourceOverlay
    pub raw_len: u64,
    pub raw_sha256: [u8; 32],              // whole original file at open
    pub translated_lines_sha256: [u8; 32],
    pub line_count: usize,
}

pub(crate) struct MainPrefixIdentity {
    pub next_line: usize,                  // FileData.next; 1-based physical line in buffer
    pub line_count: usize,
    pub raw_prefix_len: u64,               // bytes through the end of line `next_line`
    pub raw_prefix_sha256: [u8; 32],
    pub end_line_char: i32,                // 0..=255, unchanged
    pub buffer_start: usize,
    pub buffer_loc: usize,
    pub buffer_limit: usize,
    pub buffer_first: usize,
    pub buffer_sha256: [u8; 32],           // transformed bytes currently buffered
    pub after_token: Option<Token>,        // already fetched, must not be refetched
    pub in_open: usize,
    pub input_stack_len: usize,
}

pub(crate) enum EditSnapshotBaseline {
    Available { source: MainSourceBaseline, prefix: MainPrefixIdentity },
    Unavailable(EditUnavailableReason),
}
```

Capture-time derivation must:

1. Require `files[0]` and exactly one source-open receipt for the session main
   file; require the source receipt's whole-file SHA to equal a fresh read of
   the same canonical target (disk origin) or the captured overlay bytes
   (memory origin).  If the disk file changed between source open and snapshot,
   return `Unavailable(SourceChangedBeforeCapture)`; snapshot continuation
   remains allowed, but edit reuse is not.
2. Require exactly one input-stack level with `InputName::File(0)`, and bind
   its `line`, `start`, `loc`, `limit`, `first` and buffer bytes.  Reuse the
   V7 cursor proof shape ([loaded_edit.rs:257](../../../crates/lrs-vm/src/checkpoint/loaded_edit.rs#L257)):
   `line == next`, `start + current_line.len() == limit`, the buffered bytes
   equal `files[0].lines[next-1]`, `buffer[limit] == end_line_char`,
   `first == limit + 1`, `loc` in range.
3. Compute `raw_prefix_len` as the end of physical line `next` in the original
   raw bytes, hash `raw[..prefix_len]`, and store the suffix's line count.
4. Refuse/Unavailable if `next == 0`, `next >= line_count`, the xord is not
   identity, a TCX is active, the main source is not a regular file, the
   source was read by a raw utility, or a second `FileData`/`\openin` stream
   aliases the main canonical id/inode.

### Admission checks (pure, before any clone mutation)

`SessionSnapshot::admit_main_suffix_edit(&self, session, edited)
-> Result<SessionEditAdmission, EditAdmissionError>`:

1. Existing `instantiate` identity checks: same session handle, cwd and format
   SHA.
2. Snapshot is at `EndPreamble` or `AfterFirstShipout`, phase paused, fixed
   clock, captured/closed terminal, closed stdin, no native handles, no loaded
   checkpoint tracking, not fatal/finished.
3. Baseline available and still matches the captured VM:
   `files[0].next == prefix.next_line`, line count, translated-line digest,
   xord digest, endlinechar, buffer/cursor digest and pending token.
4. `edited` is read from the captured `entry_path` for a disk source; it must
   still canonicalize to `canonical`.  A memory source must supply bytes for
   the captured memory logical path.  An atomic-save rename that changes inode
   is allowed only when `nlink == 1`, no other observed target shares either
   old or new inode, and the canonical id is unchanged; otherwise refuse with
   `MainSourceIdentityChanged`.
5. Require `edited.len() >= prefix.raw_prefix_len` and
   `sha256(edited[..prefix_len]) == prefix.raw_prefix_sha256`.  This binds the
   consumed/buffered raw prefix exactly, including CR/LF and trailing spaces.
6. Split the edited bytes with the captured xord; require
   `current_lines[..next] == files[0].lines[..next]`,
   `current_lines.len() > next`, and the suffix differs in both raw bytes and
   translated lines.  Empty-suffix deletion and edits inside the buffered line
   have distinct refusals (`NoUnreadSuffix`, `PrefixOrBufferedLineChanged`).
7. Refuse if the main canonical id/inode is also present in another
   `FileData`, `input_streams`, source/output overlay, output handle, log/PDF
   target, or a raw-file observation; refuse if a source overlay is shadowed
   by an output entry.
8. Revalidate the complete captured external readset, including local
   baseline fingerprint, lookup re-resolution, content hashes and event-time
   output versions.
9. Revalidate the resolver baseline fingerprint and environment/date policy.

Only after all checks pass is a `SessionEditAdmission` value produced.  It
contains the validated baseline/prefix digest, the edited raw length/SHA,
the replacement translated lines, the readset epoch and the resolver view; it
contains no mutable VM borrow.

### Branch derivation

`SessionSnapshot::instantiate_edited(&self, admission) -> CompileAttempt`:

1. Deep-clone the VM exactly as today; all validation already happened.
2. Rewrite **only** `state.files[main].lines[next..]`; keep `name`, `display`,
   `next`, every earlier line and the current `buffer` untouched.
3. For a memory main source, replace the read-only overlay entry bytes with
   the edited raw bytes; keep the entry read-only, never publish it.  For a
   disk main source, do not write the source and do not install an overlay;
   the admitted file is the source of truth.  The guard verifies later re-reads
   of that canonical id against the admitted raw SHA.
4. Rebind the branch `FileLayer` to a private fresh Kpse memo view sharing the
   immutable config/DB baseline; never call `clear_caches` on the shared
   session resolver.
5. Install the `ExternalViewGuard` with the epoch readset and set
   `phase = Paused`, `paused_at = Some(boundary)`.  The existing paused-status
   metadata defect is root-owned and deliberately not designed here.
6. A second admission from the same snapshot is independent; the snapshot's
   fingerprint, overlay and any committed baseline are unchanged.

No startup, `\everyjob`, prefix replay, `final_cleanup` or publication happens
during admission or derivation.  Commit remains explicit and only for a
finished branch.  A successful, explicitly committed edited branch may publish
its new log/aux/out/PDF as the next pass; that is intended.  Admission,
derivation, a refused branch and a discarded branch never do.

## Event-time observation identity, not path exemptions

The readset identity is:

```text
(event_seq, request bytes, format, cwd, capture generation,
 canonical target id, entry path, symlink value, inode/nlink,
 mode/utility/offset/length, event phase, result SHA-256,
 owned-output generation)
```

Rules:

- **Same path, different event time, different observation.**  A pass-2 aux
  read before `\openout` is `AuxInputBaseline`; a `\pdffilesize`/hash after the
  attempt's `\openout` is `AuxOwnedOutput`.  Equal result bytes do not merge
  them.  The existing session journal's order supplies the phase; the new
  typed receipts must stamp it at production time, not infer it from a final
  path list.
- **No path exemption.**  The main source, `.aux`, `.out`, `.pdf`, log and
  arbitrary names all use the same overlay-first semantics.  Nothing is
  ignored because it is "ours".
- **Owned outputs are internal versions.**  `openout` truncates the logical
  file immediately ([io.rs:893](../../../crates/lrs-vm/src/session/io.rs#L893));
  later reads see the overlay bytes and generation, not durable disk.  A
  pre-open external read of the same target is still an external baseline and
  must be revalidated.
- **Committed artifacts are not rewritten by admission.**  Admission only
  reads; derivation is in memory; a poisoned or abandoned branch never
  publishes.  Publication remains the existing explicit commit order
  (log, sorted outputs, PDF) with its existing partial-failure semantics.
- **Symlinks/hardlinks/casefold use canonical identity.**  Resolution keeps
  both followed target and entry spelling ([io.rs:420](../../../crates/lrs-vm/src/session/io.rs#L420)).
  Re-resolution through fresh search state catches retargeting, new local
  shadowing, casefold shadows and absent→present changes.
- **Stale allowed caches are not proofs.**  `FileData` line banks,
  `input_streams`, image/import/font caches and overlay entries are captured
  state.  They may be used only for targets whose readset entry is validated
  at admission and remains valid under the guard.  A cache entry is never an
  exemption from revalidation.

## The external readset and guard

### Readset producers (complete for r1)

One typed `ObservationLedger` owned by `FileLayer`, cloned with the snapshot
and overflow-refusing for edit admission:

```rust
pub(crate) struct ObservationLedger {
    pub entries: Vec<Observation>,
    pub overflow: bool,
    pub resolver_baseline: ResolverBaselineIdentity,
    pub env_baseline: EditEnvIdentity,
}

pub(crate) enum Observation {
    Lookup { seq: u64, request: Vec<u8>, format: Format, origin: LookupOrigin,
             target: Option<TargetIdentity>, absence: bool },
    SourceOpen { seq: u64, file_index: usize, target: TargetIdentity,
                 raw_len: u64, raw_sha256: [u8;32], xord_sha256: [u8;32],
                 line_count: usize, translated_lines_sha256: [u8;32] },
    Read { seq: u64, target: TargetIdentity, mode: ReadMode,
           result_sha256: [u8;32], whole_sha256: [u8;32],
           phase: ReadPhase },
    Stat { seq: u64, target: TargetIdentity, len: u64, mtime: i64,
           inode: Option<(u64,u64)>, nlink: Option<u64>, phase: ReadPhase },
    OpenInput { seq: u64, stream: u8, target: TargetIdentity,
                bytes_sha256: [u8;32], lines: usize },
    OutputVersion { seq: u64, stream: u8, target: TargetIdentity,
                    generation: u64, bytes_sha256: [u8;32], len: usize,
                    preexisting_symlink: bool, created: bool },
    PublishBound { seq: u64, role: PublishRole, target: TargetIdentity,
                   base_kind: TargetKind },
}

pub(crate) enum ReadPhase {
    ExternalInputBaseline,
    OwnedOutput { generation: u64 },
    SourceOverlay,
}
```

Producers are the existing central seams, not individual primitives:

- `FileLayer::find_file` / `find_file_bytes`
  ([io.rs:498](../../../crates/lrs-vm/src/session/io.rs#L498),
  [io.rs:574](../../../crates/lrs-vm/src/session/io.rs#L574)) record lookup
  request, overlay generation, `Target` and absence.
- `FileLayer::read_source_lines`, `read_file`, `read_range`, `file_metadata`,
  `stat_identity`, `open_input` record source/whole/range/stat/stream
  observations ([io.rs:652](../../../crates/lrs-vm/src/session/io.rs#L652),
  [io.rs:671](../../../crates/lrs-vm/src/session/io.rs#L671),
  [io.rs:686](../../../crates/lrs-vm/src/session/io.rs#L686),
  [io.rs:712](../../../crates/lrs-vm/src/session/io.rs#L712),
  [io.rs:728](../../../crates/lrs-vm/src/session/io.rs#L728),
  [io.rs:755](../../../crates/lrs-vm/src/session/io.rs#L755)).
- `open_output`, `write_output`, `close_output`, `open_log`,
  `publish_pdf`, `commit` record target/generation/phase
  ([io.rs:893](../../../crates/lrs-vm/src/session/io.rs#L893),
  [io.rs:972](../../../crates/lrs-vm/src/session/io.rs#L972),
  [io.rs:1128](../../../crates/lrs-vm/src/session/io.rs#L1128),
  [io.rs:1329](../../../crates/lrs-vm/src/session/io.rs#L1329)).
- `Host::*_io` is only a router; all live session I/O already passes through
  these methods.  The seam table lists every audited live producer, including
  TFM/VF/map/Type1/Enc/image/PDF import/raw utility.
- `set_translate_file_io` and the source open both use the same ledger; r1
  refuses a non-identity xord/TCX rather than binding a second translation
  table.

Bounds: e.g. 65,536 ledger entries and 256 MiB of hashed bytes; overflow sets a
sticky `edit_admission_unavailable` flag.  Ordinary compiles never refuse for
it.  This is deliberately a conservative complete readset, not an optimal
fine-grained validator.

### Local baseline freeze and the distribution assumption

The observation ledger alone cannot prove the content of a local image/package
that the continuation has not read yet.  The controlled research froze those
files externally; r1 must do the equivalent in the engine:

```rust
pub(crate) struct LocalBaselineFingerprint {
    root: PathBuf,                    // captured session cwd/output_root
    entries: Vec<LocalEntry>,         // sorted relative path
    overflow: bool,
}
pub(crate) struct LocalEntry {
    rel_path: PathBuf,
    kind: LocalKind,                  // Regular | Symlink | Directory
    symlink: Option<PathBuf>,
    len: u64,
    mtime: i64,
    inode: (u64, u64),
    sha256: Option<[u8; 32]>,         // regular files
}
```

At snapshot capture, walk the session cwd/output root (bounded, e.g. 10,000
entries / 256 MiB hashed bytes; overflow makes edit admission unavailable).
The durable main source entry is stored as the original baseline; all other
entries are immutable.  At admission, recompute and require exact equality
except for the main source entry.  A new, removed, retargeted or rewritten
local file refuses (`LocalBaselineChanged`) even if the continuation has not
read it yet.  A later new local read is allowed only when its path/content is
in this captured fingerprint and still matches; a new local file is a refusal
or poison, not silently picked up.  This is the honest production analogue of
the fixture freeze, not a general filesystem validator.

For inputs outside the cwd (the TeX distribution, `TEXMFHOME`, system files),
r1 **assumes the captured launch distribution is immutable** for the branch.
The assumption is enforced only for the captured resolver baseline
(`texmf.cnf`, `ls-R`/`aliases` bytes, cwd/progname/policy) and for every
distribution file already in the observation ledger.  Unobserved distribution
files are *not* proved unchanged by r1.  Therefore the branch guard refuses a
new outside-root lookup/read that is not already in the ledger; a document
that still needs such a read gets a clear `UnreceiptedExternalInput` refusal
and should use a fresh compile.  A future profile may pre-read/fingerprint the
remaining dependency closure; r1 does not claim that.

### Resolver isolation

`Session::start` clears volatile memo caches, but `instantiate` deliberately
does not ([session/mod.rs:433](../../../crates/lrs-vm/src/session/mod.rs#L433),
[snapshot.rs:214](../../../crates/lrs-vm/src/session/snapshot.rs#L214)).  A
snapshot branch sharing `Arc<Kpse>` can answer from a previous branch's
positive/negative listing or directory scan.  Therefore:

- `Kpse` gains a private immutable `baseline_fingerprint()` (config, effective
  env, cwd/progname, extension/casefold policy, `texmf.cnf` contents, `ls-R`
  and `aliases` contents at load) and `fresh_memo_view()` returning a private
  resolver with empty memo maps and shared immutable config/DB.
- Admission rechecks the fingerprint; a changed config/DB refuses reuse.
- The branch binds `fresh_memo_view()`; it never clears or mutates the
  snapshot/session resolver.  Two branches therefore cannot poison each
  other's memo state.
- Every lookup is re-resolved through the branch view and compared with the
  captured ledger entry.  A changed answer, a new higher-priority local file, a
  casefold shadow, or absence→presence poisons the branch with a distinct
  diagnostic.  It is not silently repaired.

### Guard and commit refusal

All branch external reads/stats/lookups/open-inputs go through `FileLayer`:

- Known external target: re-hash/re-stat before returning; mismatch with the
  ledger poisons the epoch.
- New local path covered by the captured `LocalBaselineFingerprint`: allow
  only after content/identity matches the captured entry; this is how a
  not-yet-read local image/package remains exact.
- Unknown external request outside the root or not in the ledger: poison;
  resolve/read from the current view so the interpreter can continue
  diagnostically, but never publish.
- Main canonical id: allow only if the content equals the admitted edited raw;
  a post-admission change poisons the epoch.  A new read via another spelling
  that resolves to the same main canonical id is allowed; an observed
  symlink/hardlink alias is still refused at admission.
- Owned-output reads: validate target/generation against captured overlay;
  never against durable disk.
- A poisoned attempt's `commit()` returns a new typed preflight-like error
  (`CommitError::EditEpochChanged { first: ... }`) before the first durable
  side effect.  `discard()` is unchanged.  No automatic clean compile is
  started here.

This guard also closes the TOCTOU gap between admission and a later read.  It
does not protect against a concurrent external mutation that happens before
admission but after the snapshot's raw receipt; the admission hash comparison
is the boundary.  Concurrent mutation after admission is detected at the next
ledgered operation or at commit, never silently published.

## Per-attempt baselines, pass 2 aux/out and external tools

- A `Session` attempt sees durable disk as of `Session::start`, plus its own
  read-only memory source overlay and its own output overlay.  The attempt's
  `FileLayer.base` is the durable baseline for pre-existing files
  ([io.rs:223](../../../crates/lrs-vm/src/session/io.rs#L223)).
- Genuine hyperref pass 2 reads the committed pass-1 aux/out as external input.
  Those bytes/stat observations are `AuxInputBaseline`/`SecondOutputInputBaseline`.
  When the attempt later opens the same names for output, `openout` truncates
  the logical file and the new writes get their own `generation`; later raw
  utilities/reads are `OwnedOutput` observations.  The two versions are never
  merged, even if a path or length happens to match.
- The captured overlay at snapshot may already contain part of an owned output.
  Admission validates its generation/bytes and target identity; branch
  continuation appends or overwrites exactly as the cloned handles say.  The
  durable aux/out are not touched until commit.
- User edits **between passes**: the normal flow is commit pass 1, run any
  external tool, then start a fresh attempt (new baseline).  A snapshot from
  before the edit/tool is only reusable if the edit is the admitted main
  suffix and every other observed input still matches; otherwise admission
  refuses.  There is no automatic baseline refresh and no fallback compile.
- External tools (BibTeX/Biber/makeindex) are outside the session.  They must
  run after a commit and before a new attempt; a later snapshot reuse must
  revalidate their changed outputs and will normally refuse, directing the
  caller to a fresh attempt.
- `SOURCE_DATE_EPOCH`, `FORCE_SOURCE_DATE`, `TZ`, `max_print_line`,
  `LRS_LOG_OPENOUT`, shell-escape policy and the format SHA are launch
  identity, not per-branch editable state.  r1 requires the fixed clock; the
  process-global `TZ` limitation remains exactly as documented by the session
  profile.  A fixed-clock random/timer state is captured; live clocks are
  refused.  No hardware timing/speed claim is made.

## Coverage: proved route versus unknown source

Proved route for this slice means: the live session call site was read, it
routes through a `Host::*_io`/`FileLayer` method above, and the listed producer
can observe it.  The full route table is in
[SEAM-TABLE.md](SEAM-TABLE.md).  In summary:

- **Proved live session routes:** main/package source opens, `\openin`/`\read`,
  TFM, font map, Type1, encoding, VF, `\pdfximage`, PDF-import stat/read,
  `\pdfobj file`, log/PDF/output publication, and all four raw utilities
  (`size`, `moddate`, `mdfivesum file`, `filedump`).
- **Frozen local route:** every file in the captured session cwd/output root is
  in the local baseline fingerprint; a future local read is exact only while
  that entry still matches.  The TeX distribution outside the root is assumed
  immutable and only fingerprinted for config/DB and already-observed files;
  an unreceipted outside read is refused.
- **Not a live route / explicitly refused:** native-only `Host::read_file`
  calls (for example hyphenation helper tests), format image-table restore
  (`pdf/image.rs::from_table` reads directly but a session refuses formats with
  runtime image rows), format write/read-back (`Host::write_binary` /
  `read_binary` are refused in sessions), shell-escape execution (unrestricted
  is rejected; restricted does not execute commands here), serialized
  capsule/V12 import, crash-atomic commit guarantees.
- **Unknown source coverage:** this audit covers the tracked call sites, not a
  proof that no future code can bypass `FileLayer`.  The implementation must
  keep the ledger at the FileLayer choke point, add a test that asserts all
  live session read helpers route through it where practical, and treat any
  newly discovered direct `std::fs::read`/`Host::read_file` route as a refusal
  until mapped.  That is honest unknown coverage, not a general validator.

If the captured TeX distribution must be treated as immutable, the explicit
fingerprint is the resolver baseline above (config/`ls-R`/`aliases` bytes) plus
the content hashes of every observed TFM/map/Type1/Enc/VF/image/import/package
file.  r1 refuses when any of those changes; it does not claim the whole
distribution tree was scanned.

## Implementation order and validation gates

Proposed private delta, in dependency order:

1. **Observation producers and identities.** Add `TargetIdentity`,
   `ObservationLedger`, source receipts, digest fields and the bounded
   `LocalBaselineFingerprint` to `session/io.rs`; add resolver baseline
   fingerprint/fresh memo view to `lrs-kpse`.
2. **Snapshot edit baseline.** Add `EditSnapshotBaseline`/`MainPrefixIdentity`
   and capture-time derivation to `session/snapshot.rs`; source receipt makes
   `Unavailable` possible without weakening ordinary continuation.
3. **Admission and derivation.** Add `session/edit.rs` with
   `SessionEditAdmission`, `EditAdmissionError`, readset revalidation and
   `instantiate_edited`.
4. **Guard/commit.** Wire the epoch guard into `FileLayer` and the typed
   commit refusal.  A positive-only branch is not reviewable without this.
5. **Focused tests.** The matrix is in [TESTS.md](TESTS.md); red first, then
   green, on existing fixtures.  No corpus, timing, format build or gate
   change.

Failure ordering is part of the contract: all admission checks are pure reads;
derivation clones before mutating; a refused admission or derivation drop
leaves the snapshot, paused original and durable baseline byte-identical.  A
branch that later becomes poisoned can never publish because commit checks the
epoch before its existing publication preflight.

## Ranked next production delta

1. **P0: source receipt + external observation ledger + resolver baseline
   fingerprint.**  Without these there is no honest positive case; this is
   the smallest foundation that turns the diagnostic journal into evidence.
2. **P1: main prefix/cursor/admission + `instantiate_edited` rewrite.**
   Delivers the useful exact suffix edit for the plain and retained
   hyperref/02010-style fixtures.
3. **P2: fresh resolver view + external guard + commit poison.**  Required for
   safety; do not defer it to a follow-up.
4. **P3: red→green tests and one retained-fixture proof row per boundary.**
5. **Deferred with reasons:** main raw-utility repair (refuse now; needs an
   event-time replay contract), non-identity TCX (bind xord digest later),
   whole-suffix deletion and append-at-EOF when the captured file has no unread
   line, sub-buffered-line edits (need raw-to-buffer mapping),
   automatic fallback to a clean compile, external-tool refresh, hardlink-safe
   commit/fsync/crash atomicity, page/shipout-level reuse, COW/fork, capsule/V12
   import, public API/CLI/editor, speed claims, and any change to schema 33,
   corpus/gates/font 6.

## Bounded first implementation brief

A credible coherent slice is **about 3–4 focused hours**, not 1–2:

- ~60–90 min: `TargetIdentity` + source receipt + read digests + local baseline
  fingerprint + resolver fingerprint/fresh view (P0), with a plain compile
  reaching the capture boundary.
- ~60–90 min: `MainSourceBaseline`/`MainPrefixIdentity`, admission checks and
  `instantiate_edited` rewrite (P1), including memory-overlay handling.
- ~45–60 min: guard wiring and typed commit refusal (P2).
- ~60–90 min: the small test file's positive/negative rows (P3).

A 1–2 hour slice would either omit the guard/readset (unsound) or land only
types with no exact positive case.  I recommend the 3–4 hour slice; if the
window is hard-capped at 2 hours, land only P0 plus the red tests and do not
claim an editing feature.

## Remaining uncertainty

- The exact set of every live external route is proved only for the inspected
  session `_io` call sites listed in the seam table; future/direct
  `std::fs::read` or `Host::read_file` paths must be treated as uncovered and
  refused until mapped.
- Unobserved TeX-distribution content is an explicit immutability assumption,
  not a proved fingerprint.  Only config/DB and observed dependency files are
  enforced; a future outside-root read is refused by r1.  A full distribution
  closure fingerprint is deferred.
- The local baseline walk can be expensive for a large document directory; the
  entry/byte cap makes admission unavailable rather than unbounded.  This is
  not an optimized validator.
- Atomic-save/rename inode semantics, hardlink publication and concurrent
  mutation are conservative refusals, not solved filesystem semantics.
- `\openin` buffered-stream semantics after an overlapping `\openout` are an
  existing overlay limitation; r1 refuses overlapping alias observations
  rather than claiming native truncation equivalence.
- Resolver `ls-R`/`casefold` fingerprints need the small Kpse implementation;
  this report specifies the required data, not the final hash encoding.
- No build/test/corpus/timing campaign was run.  This is a contract, not a
  self-GO; independent review and a later implementation remain required.
- Three Arena strategic reserves were unused; no strategic stall warranted one.
  No agent child, model call, review, PR, worktree or protected-source edit was
  made.
