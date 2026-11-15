# First useful engineering slice: repeated clean compile with transactional Host I/O

Status: proposed interface/acceptance plan only. No code below exists. No new
serialized profile, no `.lfmt` schema change, no public CLI change, no speed
claim.

## 1. Slice boundary

Build the smallest foundation that is useful if the parallel preamble/snapshot
measurements later choose a different reuse granularity:

1. One process-local `Session` binds launch environment, cwd/output root,
   resolver baseline and validated format bytes.
2. Each `CompileAttempt` creates an independent `Vm`/`State` from that
   baseline and owns an attempt-local in-memory file layer.
3. Repeated clean compiles in one session must produce the same log, aux/out
   and PDF as separate current-engine processes under the same deterministic
   environment.
4. Successful attempts publish outputs; cancelled/failed attempts discard
   their overlay and leave prior durable outputs untouched.
5. Existing private checkpoint paths and ordinary CLI output paths keep their
   current direct-I/O semantics. The ordinary `_in` path may add one
   `attempt.is_some()` branch; if measurement shows that branch or the extra
   method plumbing matters, keep a monomorphised native path for the CLI rather
   than pretending it is free.

Not in this slice: suffix reuse, preamble snapshots, whole-VM `Clone`, fork,
chunked COW, page preview, a daemon/API, external tool execution, or format
builds.

## 2. Module and type sketch

New crate-private module:

```
crates/lrs-vm/src/session/mod.rs
crates/lrs-vm/src/session/config.rs
crates/lrs-vm/src/session/resolver.rs
crates/lrs-vm/src/session/io.rs
crates/lrs-vm/src/session/overlay.rs
crates/lrs-vm/src/session/journal.rs
crates/lrs-vm/src/session/attempt.rs
```

No new dependency. `session` starts crate-private; exposing it later is a
separate API decision.

### 2.1 Session and environment

```rust
pub(crate) struct Session {
    env: SessionEnv,
    resolver: Resolver,
    format: FormatBaseline,
    engine: EngineIdentity,
}

pub(crate) struct SessionEnv {
    pub cwd: PathBuf,                 // canonical, bound; never process cwd
    pub output_root: PathBuf,         // canonical, normally == cwd
    pub invocation: InvocationIdentity,
    pub process_env: EnvSnapshot,     // vars that affect resolution/clock/logging
    pub clock: ClockProfile,          // Fixed {secs,micros,epoch} | Live
    pub source_date_epoch: Option<i64>,
    pub force_source_date: bool,
    pub shell_escape: ShellEscapePolicy,
    pub interaction: u8,
    pub max_print_line: Option<usize>,
    pub log_openout: bool,
    pub terminal: TerminalPolicy,     // Forward | Capture | Closed
    pub stdin: StdinPolicy,           // Closed | Queue
    pub output_policy: OutputPolicy,  // MatchCurrentEngine | WithinRoot
}

pub(crate) struct InvocationIdentity {
    pub name: String,                 // invocation_name(), e.g. "pdftex"
    pub progname: String,             // kpathsea qualifier
    pub selfdir: PathBuf,
    pub executable: PathBuf,
}

pub(crate) struct FormatBaseline {
    path: PathBuf,
    bytes: Arc<[u8]>,
    identity: LoadedFormatIdentity,
}
```

`SessionEnv` is captured once. A later `std::env` mutation, `set_current_dir`,
or `set_program_name` must not change it. `ClockProfile::Fixed` is for exact
tests; `Live` is for interactive use.

`Resolver` wraps one `lrs_kpse::Kpse` built with the captured env and bound
cwd. It is an `Arc`-backed handle so a session and an attempt can share the
immutable config/DB baseline cheaply:

```rust
#[derive(Clone)]
pub(crate) struct Resolver(Arc<ResolverCore>);
struct ResolverCore { kpse: lrs_kpse::Kpse /* + bound roots */ }
```

Volatile `listings` and `disk_scan_cache` are reset at `begin_attempt` (or
moved to an attempt-local view). The first slice is single-threaded and one
attempt at a time; it does not claim concurrent resolver safety. `PROGRAM_NAME`'s
process `OnceLock` is not used to select a session; `progname` is passed to the
resolver directly. First slice: one invocation identity per process.

### 2.2 Request and source overlay

```rust
pub(crate) struct CompileRequest {
    pub source: SourceInput,
    pub job_name: Option<String>,
}

pub(crate) enum SourceInput {
    Disk { path: PathBuf },
    Memory { logical_path: PathBuf, bytes: Arc<[u8]> },
}
```

`Memory` is the unsaved-source overlay. It is installed as a shadowing entry
for `logical_path`; reads of that path (including `\input`,
`\openin`, `\pdffilesize`, `\pdfmdfivesum file`, `\pdffiledump`,
`\pdffilemoddate`) see the overlaid bytes, not the disk bytes. This is not a
path exemption: it is the same file view a clean process would see if those
bytes had been written to disk. The source path on disk is never written.

`FormatBaseline::load` and format restore happen before an attempt: they are
session-baseline observations, not attempt overlay events. The ordinary format
has no runtime image/import rows, but a format that reopens external image
files during `ImageStore::from_table` would need those baseline reads bound
separately. The first slice may explicitly restrict itself to formats whose
restore does not reopen arbitrary external files; it must not silently treat
such a read as an attempt event.

`Disk` reads through the attempt view, so a source changed between attempts is
observed by the next attempt. `job_name` defaults to the logical file stem; it
must be a simple name under the current engine's `simple_job_name` rule
(`checkpoint.rs:486-493`).

### 2.3 Attempt

```rust
pub(crate) struct Attempt {
    vm: Vm,
    started: AttemptClock,
    source: SourceBinding,
}

impl Session {
    pub(crate) fn start(&self, req: CompileRequest) -> Result<Attempt, StartError>;
}

impl Attempt {
    pub(crate) fn vm_mut(&mut self) -> &mut Vm;
    pub(crate) fn run(&mut self) -> AttemptStatus; // TeX errors stay in Vm history
    pub(crate) fn commit(self) -> Result<Committed, CommitError>;
    pub(crate) fn discard(self);
    pub(crate) fn journal(&self) -> &Journal;
}

pub(crate) struct AttemptStatus {
    pub exit_failure: bool,
    pub pages: i32,
}

pub(crate) struct Committed {
    pub job_name: String,
    pub log: PublishedFile,
    pub outputs: Vec<PublishedFile>,
    pub pdf: Option<PublishedFile>,
    pub exit_failure: bool,
}
```

`Attempt::run` calls the existing `Vm::run` after the `Vm`/`Host`/log/PDF sinks
are attempt-backed. `commit` publishes; `discard` drops the overlay. A TeX
error that still produces native outputs is committed and reported with
`exit_failure=true`; a caller cancellation or infrastructure failure is
discarded. This distinction is explicit.

## 3. Host seam

`Host` keeps its existing native fields and checkpoint behaviour. Add one
session field rather than changing public field types used by V6-V12:

```rust
pub struct Host {
    // existing term/log_file/open_out/create bookkeeping unchanged
    pub(crate) attempt: Option<Box<AttemptHost>>,
}

struct AttemptHost {
    resolver: Resolver,
    layer: FileLayer,
    log: Option<OutputHandle>,
    open_out: HashMap<u8, OutputHandle>,
    term: TermCapture,
}
```

`Host` methods branch on `attempt`:

- `find_file_in`, `find_file_bytes_in` → overlay local shadow, then resolver,
  then overlay canonical target. They return `Option<ResolvedFile>` rather
  than the old `(PathBuf, String)` pair:

  ```rust
  pub(crate) struct ResolvedFile {
      pub target: Target,   // survives a path that does not exist on disk yet
      pub path: PathBuf,    // display/path spelling for diagnostics
      pub display: String,
  }
  ```

  A raw `PathBuf` is insufficient for a not-yet-created overlay file: it
  cannot be canonicalized back to the attempt entry. `Host::find_file` stays
  as the native/checkpoint tuple form; ordinary-engine call sites use the
  target-carrying form.
- `read_file_in`, `file_metadata_in`, `read_file_lines_in` →
  `FileLayer` base/overlay read.
- `open_in_file` → same bytes, split lines, fresh `ReadStream`.
- `open_log`, `write_log`, `flush_log` → attempt log handle; native unchanged.
- `open_out_file`, `write_out`, `is_out_open`, `close_out`, `flush_out` →
  attempt handles; native unchanged.
- `write_term`, `flush_term` → `TerminalPolicy` (forward/capture/closed);
  native unchanged.
- `write_binary`/`read_binary` → format dump/read, not an attempt effect;
  session rejects a format dump.
- `set_translate_file` → attempt resolver/read.

Existing static `Host::find_file`/`find_file_bytes` remain for checkpoint and
native tests. Ordinary-engine call sites migrate to the `_in` variants. That is
mechanical but must be complete so no read silently bypasses the session.

`FileLayer` sketch:

```rust
pub(crate) struct FileLayer {
    cwd: PathBuf,
    output_root: PathBuf,
    overlay: Overlay,
    journal: Journal,
}

pub(crate) struct Overlay {
    entries: BTreeMap<TargetId, FileEntry>,
    handles: BTreeMap<u8, OutputHandle>,
}

pub(crate) struct FileEntry {
    target: Target,              // followed target + no-follow directory entry
    bytes: Vec<u8>,              // current logical contents
    base: BaseState,             // Absent | Present {len, mtime}
    created_new: bool,
    dirty: bool,
}

pub(crate) struct OutputHandle {
    target: TargetId,
    stream: u8,
    position: u64,
}

pub(crate) struct Target {
    pub id: TargetId,
    pub path: PathBuf,             // OS-open follows this
    pub directory_entry: PathBuf,  // no-follow, for ownership/rollback
}
```

`TargetId` is an attempt-local index/newtype; it is not a serialized identity.
`Target.path` is used for reads/writes and aliasing. `Target.directory_entry`
preserves the preexisting/dangling-symlink distinction needed for discard and
for "did this attempt create the directory entry?" checks.

## 4. Overlay semantics

### 4.1 Resolution and shadowing

`Resolver::find` keeps the current order: local readable path first, then
kpathsea database/disk. For an attempt:

1. Exact local overlay/source entry for the logical name (including a new file
   created by `\openout`) wins, because it shadows the same local path.
2. Otherwise perform the ordinary native local check and resolver search.
3. If the resolved canonical path has an overlay entry (for example a symlink
   alias or an output written through another spelling), use that entry.
4. Record `Lookup { key, result, via }` in the journal. `Absent` is an
   observation, not a permanent cache.

Only local/TEXMFDOTDIR paths are synthesized as new search hits. A file written
into an arbitrary database-only tree is not invented into a later search; that
matches the existing resolver's database/listing behaviour. This limitation is
explicit in the first slice.

### 4.2 Openout, truncation and positions

`open_out(name)`:

- resolves the name through the same cwd/output-root rules as native
  `File::create`;
- follows a symlink to the target for `Target.path`; keeps the no-follow
  `directory_entry` for ownership;
- if an overlay entry already exists, truncates its `bytes` to empty and
  resets the entry's current contents; otherwise creates an entry with
  `base = Absent|Present` sampled from the current view;
- returns a handle at position 0 with `created_new` and preexisting status.

`write` extends/overwrites at `handle.position`, then advances `position`.
There is no TeX output-seek primitive in this engine today; the explicit
position keeps future `\openout`/`\write` semantics honest. `close` removes the
handle but keeps the entry readable. A second `\openout` on the same target
truncates the shared entry and starts a new handle, matching separate OS handles
that both truncate the same inode. Two concurrent handles to one canonical
target are modelled by shared bytes with independent positions; if that proves
ambiguous, first-slice policy may reject it with a typed error instead (open
decision).

### 4.3 Read-after-write and input baselines

- `\openin`/`\input` snapshots the overlay/base bytes at the open event into
  `FileData.lines`/`ReadStream.lines`; subsequent line consumption does not
  re-read disk.
- An input opened **before** a later `\openout` keeps its baseline; the later
  output does not rewrite already-buffered lines.
- An input opened **after** `\openout` sees the current overlay bytes (empty
  after truncation, then written bytes). This is the read-after-write
  forwarding rule.
- Raw utilities (`size`, `md5`, `dump`, `moddate`) read the current overlay
  bytes/metadata at the actual primitive call. They are not exempt because the
  target is an output or the main source.
- `\pdfobj file`, image re-read at shipout and PDF-import stat also use the
  current attempt view at the actual read.
- A committed pass becomes the durable base for the next attempt. A discarded
  pass does not.

### 4.4 Aliases and canonical identities

- Preexisting files: use `std::fs::canonicalize` on the target (follows
  symlinks).
- Missing/new files: canonicalize the parent and join the final name; do not
  fabricate a canonical path for the missing file itself.
- Dangling symlink: keep the no-follow directory entry; `Target.path` follows
  the link if the target name can be formed. A later write through an alias must
  hit the same `TargetId`.
- A retargeted symlink after an observation is a new observation for the next
  read; it is not silently reused. This is exactly the V11/V12 alias-retarget
  adversarial case, but the session response is re-observation, not a
  checkpoint refusal.
- Search shadowing: a local overlay entry wins over a TeX-tree entry only when
  the native local-first rule would have chosen the local path. Do not flatten
  the resolver's precedence into a path map.

### 4.5 Commit and discard

`discard`: drop overlay/handles; no durable write. Prior log/aux/out/PDF remain
byte-identical. Terminal bytes already forwarded are not rollbackable; the
exactness profile uses `TerminalPolicy::Capture`.

`commit`: publish dirty entries and the PDF/log. A practical first
implementation:

1. Preflight parent directories and output-root policy.
2. For each dirty entry, write a same-directory temporary file, flush, then
   replace the target. Prefer per-file temp+rename for regular non-symlink
   targets; for symlink targets, write through the resolved target so the link
   is preserved. Hardlink/inode identity is not promised.
3. Publish in a deterministic order (log, named outputs, PDF last) so a
   successful report never claims a PDF that was not written.
4. On a mid-commit error, report the files already published and the failing
   target. `CommitError::Partial` is explicit. This is not crash-atomic
   multi-file publication.

Alternative: direct truncate+write for every entry (closer to native inode
semantics, worse partial-publication risk). This is an open decision; do not
claim atomicity either way. A future journal could add a recovery manifest, but
that is a new mechanism, not this slice.

External tools: the session does not run BibTeX/Biber/makeindex. A caller that
needs them must `commit` the pass, run the external tool, then start the next
attempt from the new durable base. A multi-pass transaction spanning external
tools is out of scope.

### 4.6 Log and terminal

- Attempt log bytes are buffered in the overlay; `\openout` success is logged
  in the normal place, but durability waits for commit. A failed attempt can
  discard the log without the native early truncation.
- Terminal is not transactional. For exact tests use capture/closed; for
  interactive use forward. Do not claim a discarded attempt has no terminal
  effect.
- Log-open failure must be detected at attempt start (preflight), not deferred
  to commit, so a normal `\openout`/log error still aborts at the same point.
- `\write18` remains unsupported and never executes; pipe input remains
  refused. No external-tool path is hidden in the overlay.

## 5. Lifecycle and reset table

| Owner | Shared per session? | Per attempt? | Why |
|---|---|---|---|
| Invocation/env/cwd/output root | Yes, immutable | Reused | Kernel/path identity must not change mid-session. |
| `Kpse` config/`ls-R` baseline | Yes after validation | Volatile caches reset | Reuse lookup setup, not stale listings. |
| Format encoded bytes + identity | Yes, immutable | Restored into fresh `State` | Avoid re-reading/decoding on every edit if measurement supports it. |
| `Handlers` | Rebuild | Fresh | Format load rebuilds fn tables; no mutable sharing. |
| `State` | No | Fresh from format | Eqtb, nodes, macros, input/page/PDF stores are mutable. |
| `Host` handles | No | Fresh | File/terminal handles and offsets are not cloneable. |
| Font cache/attrs/codes/expansion/VF | No | Fresh | `Rc<FontFace>`, descriptors/object IDs, subset tags, map mutation. |
| PDF document/meta/marks/objects | No | Fresh | Pages/objects/counters are attempt output. |
| Image/import caches | No | Fresh | Parsed `lopdf` docs, `InObj` maps, raw bytes. |
| Clock/elapsed/random | Policy shared | Attempt start | Match a fresh process, not process uptime. |
| Journal | No | Fresh | Runtime evidence; not serialized, not a capsule. |
| Output overlay | No | Fresh | Commit/discard owner. |
| Thread-local checkpoint guard | No | Not installed | Existing guard remains scoped to checkpoint resume. |

`State`/`Vm` fields that are mechanically copied by a future `Clone` still
need this table: a successful clone is not proof of semantic independence.

## 6. Call-site migration checklist

These are the exact ordinary-engine seams to route through `Host`/`HostIo` in
the first slice. Existing checkpoint paths remain on their current static
methods.

| File | Current seam | Migration |
|---|---|---|
| `host.rs` | `Host::find_file`, `find_file_bytes`, `file_metadata`, `read_file`, `read_file_lines*`, `open_in_file`, `open_log`, `open_out_file`, `write_out`, `close_out`, `write_term`, `write_log`, `set_translate_file` | Add `_in` methods and attempt fields; keep native/checkpoint methods. |
| `input.rs` | `start_input` source read; `read_terminal_line` stdin | `find_file_in`/`read_file_lines_in`; `StdinPolicy`. |
| `io.rs` | `open_or_close_in`, `execute_openout`, `write_out_tokens`, `out_what`, `write_shell_escape` | Attempt openin/openout/write/log; shell unchanged. |
| `pdfutil.rs` | `find_input`, `file_size*`, `file_dump*`, `md5_file*`, `file_mod_date` | Take `&mut Host`/`HostIo`; overlay stat/read/range; keep native wrappers for checkpoint. |
| `fonts.rs` | `read_font_info` TFM read | `read_font_info_in(&mut Host, ...)`; native wrapper for tests. |
| `pdf/font.rs` | `process_file`, `ensure_default_loaded*`, `replacement_face`, `load_face` | Take host/io; map/Type1/enc reads through overlay. |
| `pdf/shipout.rs` | `ensure_vf_kind`, image re-read, `\pdfobj file` | `self.host.*_in`; VF/image/raw object reads. |
| `pdf/image.rs` | `from_table` reopen | `from_table_in(&mut Host, ...)`; keep native wrapper. |
| `pdf/import.rs` | `SourceDocument::open` caller, `source_file_stat` | Pass bytes from attempt read; stat through host. |
| `pdf/mod.rs` | `finish` writes file | Return `FinishedPdf`; `Host::publish_pdf` chooses native/overlay. |
| `lib.rs` | `finish_pdf_output` zero-page write; `classify_raw_file_observation`; `open_log_file`; `run` | Publication seam; session cwd/profile; no direct write. |
| `dump.rs` | `load_format` read/decode/scrub | Extract `load_format_bytes`; `FormatBaseline` uses it. |
| `checkpoint*` | direct capsule/log/PDF/aux I/O | Unchanged. |

Borrow-checking note: most routines need `&mut Host` and `&mut State`
simultaneously. Split field borrows (`let host = &mut self.host; let state =
&mut self.state;`) or pass a small `HostIo<'_>` view; do not add another
process-global/thread-local pointer.

## 7. Acceptance plan

All comparisons use the existing native engine path as oracle under the same
deterministic environment: `SOURCE_DATE_EPOCH=946684800`,
`FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, fixed `LRS_LOG_OPENOUT`, same
format file, same job directory, same `\pdfcompresslevel`/`\pdfobjcompresslevel`
fixture settings. No build/test is run by this design task.

### A. Repeated clean compile

1. Native pass 1 and pass 2 from the same pass-1 aux/out; session attempt 1 and
   attempt 2 in one process.
2. Exact log bytes, exact aux/out bytes, PDF strict gate; for deterministic
   fixtures also exact PDF bytes.
3. Same source twice in one session equals two separate clean processes.
4. Different source between attempts (V11 original → V12 edited fixture) equals
   a clean edited pass 2 from the same pass-1 baseline.

### B. Transaction and cancellation

5. Discard attempt 2 after log/aux/out/PDF work: attempt 1 artifacts remain
   byte-identical; no attempt-2 PDF/temp files; attempt 3 still matches clean.
6. Commit failure injection (unwritable parent, log/aux/PDF publish failure):
   typed error, no false success, partial publication reported exactly.
7. Attempt with a recovered TeX error still publishes native-like outputs and
   reports `exit_failure=true`; caller cancellation discards.

### C. Observation order and files

8. `\openin` before `\openout` reads the baseline; `\openin` after `\openout`
   sees the new/truncated bytes; `\read` consumes only the buffered lines.
9. Missing → present via `\openout`; missing raw utility before/after; a file
   appearing between attempts is observed by the next attempt.
10. Symlink alias openout/read; symlink retarget between attempts; dangling
    symlink; local file shadowing a TeX-tree file.
11. `\pdfobj file` and image re-read at shipout see attempt-created files.
12. Raw utilities on main source, package, aux/out, before/after openout,
    missing, offset/length ranges; compare to native.
13. Attempt-created file `\pdffilemoddate`: compare only where the test fixes
    the clock/mtime; do not claim exact equality for live mtimes.

### D. State-leak probes

14. Fresh attempt after a previous attempt prints `\the\year`, `\the\time`,
    `\pdfcreationdate`, `\pdfelapsedtime` (range/zero policy), a fixed
    `\pdfsetrandomseed` sequence, `\jobname`, a count register, `\pdfshellescape`
    and page/PDF counters; compare with a fresh process.
15. `\pdfmapfile`/`\pdfmapline`, `\pdfglyphtounicode`, `\pdfobj`, `\pdfximage`,
    `\pdfcatalog`, `\font` loading and `\openout` in attempt 1 do not affect
    attempt 2.
16. Two sessions with different cwd/`TEXINPUTS` interleave in one process
    without cross-talk; no `set_current_dir`.

### E. Regression and ownership guards

17. Ordinary CLI log/PDF/aux/out unchanged; no new default-path allocation or
    copy (source review plus later measurement).
18. Existing V6-V12 checkpoint positive/negative tests unchanged; session does
    not install the checkpoint lookup guard or write a capsule.
19. No source/scripts/bench/Cargo/vendor change retained; docs-only manifest.

### F. Adversarial fixtures

Use:
- V11 `LATEX_HYPERREF_TWO_PASS` / `docs/trial/hyperref-suffix-edit-contract-2026-11-15/fixture/article-original.tex` and `article-edited.tex`;
- V12 negative matrix rows B1-B24 as test ideas (raw main-source utility, alias retarget, missing→present, output baselines, late lookup, append failures, rollback), without importing V12 code;
- V11 raw-receipt tests `loaded_raw_file_utility_observations_are_bound_and_string_md5_is_ordinary` and `loaded_raw_file_observation_revalidation_detects_post_observation_change` as evidence of the observation classes.

Targeted observation tests plus differential runs; no blanket randomized
completeness claim. A randomized differential suite can supplement later but
cannot prove the journal complete.

## 8. Acceptance gates for the first implementation commit

- G1: two sequential clean compiles in one process match separate clean
  processes for log/aux/out and PDF gate (byte-exact where fixture deterministic).
- G2: discard/cancel leaves prior durable artifacts exact and no attempt files.
- G3: source overlay exact against a staged clean process with the same bytes;
  source on disk untouched.
- G4: openout truncation, read-after-write, missing→present, alias and raw
  utility probes pass against native.
- G5: state-leak probe matches fresh process; no cross-attempt map/font/image/
  PDF/random/clock carry-over.
- G6: ordinary CLI and all existing private checkpoint profiles unchanged.
- G7: resolver journal shows the expected local/db/disk/negative events; no
  unrecorded ordinary-engine read bypass in the routed call sites.

G7 is an observation-route audit, not a proof that every future path is
covered. G1-G6 are the useful first milestone; suffix reuse is not claimed.
