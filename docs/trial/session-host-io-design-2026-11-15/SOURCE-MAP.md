# Host/I/O observation and effect map

Read-only source map for the session/Host design. Base commit `dd18284e`
(manager-prepared checkout); reviewed engine `fac9153f` / source `8efa96c0`,
supplied 587/0/66, schema 33. Line references are to this checkout. This file
describes current behaviour and the proposed owner; it does not describe code
that exists.

Labels used below:

- **O** = observation of the external world (resolution, bytes, metadata,
  clock, environment, terminal input).
- **E** = effect on the external world (terminal/log, named output streams,
  PDF, format dump, subprocess).
- **S** = serializable interpreter state (`State`/`FormatState`).
- **R** = runtime-only `Vm`/`Host`/backend state.
- **N** = current private checkpoint/capsule code, not the session path.

## 1. Resolution and search

| # | Operation | Current producer and seam | Kind | Session owner and required record |
|---|---|---|---|---|
| 1.1 | Local-first input lookup | `Host::find_file`: checks `readable_input(Path::new(name))` first, then `kpse().find(...)` (`crates/lrs-vm/src/host.rs:394-426`). | O | Attempt resolver view. Record `LookupKey {format,name}`, outcome (`Present(PathId)` or `Absent`), and whether it was local, database or disk-scan. Overlay local hits are checked before disk. |
| 1.2 | Byte-name lookup | `Host::find_file_bytes`: UTF-8 names delegate; non-UTF-8 tries exact local and suffix variants without lossy re-decoding (`host.rs:432-474`). | O | Same journal key, bytes preserved. Do not normalise non-UTF-8 names through `String`. |
| 1.3 | kpathsea search | `Kpse::find`: explicit paths get suffix variants; otherwise search database then casefold/disk (`crates/lrs-kpse/src/lib.rs:107-141`). | O | Resolver view; record resolved canonical path and the search generation. |
| 1.4 | Database/listing cache | `Kpse` holds `elements_cache`, `disk_scan_cache`, `listings` (`lrs-kpse/src/lib.rs:41-43`); `ls-R`/aliases are loaded in `Kpse::with_env` (`:58-101`). | R | Baseline config/DB may be shared; volatile directory caches must be attempt-scoped or invalidated. A persistent process must not answer a later lookup from a pre-edit listing. |
| 1.5 | Config/environment lookup | `Config::load` reads `texmf.cnf`, `KPSE_DOT`, `TEXMF*`/other variables from a captured environment (`lrs-kpse/src/config.rs:129-158`, `:183-205`, `:312-322`). | O | Capture the environment once per session. Never let a later `std::env` mutation change an existing session. |
| 1.6 | Readability/device check | `readable_input` uses `libc::access(R_OK)` and rejects directories but accepts device files (`host.rs:804-821`). | O | Preserve for native view. A session with unsaved/new files must answer from the overlay before this check. |
| 1.7 | Format lookup | `find_format_file` uses `Host::find_file` with `Format::Fmt` (`crates/lrs-vm/src/dump.rs:539-549`). | O | Session format baseline is loaded explicitly; a persistent session must bind path, length, digest and `format_ident`, and refresh or reject on change. |
| 1.8 | Source/`\input` names | `start_input` appends `.tex` when missing and calls `Host::find_file(..., Format::Tex)` (`crates/lrs-vm/src/input.rs:168-198`). | O | Same resolver/journal as 1.1. Unsaved main source is a shadowing entry for the same logical name. |
| 1.9 | `\openin` | `open_or_close_in` appends `.tex` and calls `Host::find_file(..., Format::Tex)`, then `Host::open_in_file` (`crates/lrs-vm/src/io.rs:70-100`). | O | Resolve then snapshot bytes atomically into `ReadStream`; record the exact bytes/digest and open sequence. |
| 1.10 | Font/map inputs | TFM: `fonts::read_font_info` (`crates/lrs-vm/src/fonts.rs:981-990`). Map: `FontCache::process_file` (`crates/lrs-vm/src/pdf/font.rs:335-359`). Type1/enc: `load_face` (`:1502-1570`). VF: `ensure_vf_kind` (`crates/lrs-vm/src/pdf/shipout.rs:803-856`). | O | All must go through the same attempt resolver/read layer. Each actual read gets its own observation; a cached font/map result is attempt-local. |
| 1.11 | Image/import inputs | `\pdfximage` resolves/read at primitive time (`crates/lrs-vm/src/pdfext.rs:884-976`); `ImageStore::from_table` reopens dumped images (`crates/lrs-vm/src/pdf/image.rs:156-181`); `\pdfobj file` reads at write/shipout (`crates/lrs-vm/src/pdf/shipout.rs:3146-3185`). | O | Resolve/read at the actual seam, not from remembered metadata. Image/PDF bytes must not be reused across attempts. |
| 1.12 | Missing/negative result | `Kpse::find` returns `None`; `Host::find_file` does not cache a local miss. The private checkpoint records negative VF lookups and rejects a later appearance (`crates/lrs-vm/src/checkpoint.rs:1023-1063`, `:1610-1706`). | O/N | Session journal records `Absent` with a resolution generation. A later attempt may see the file appear; this is not a checkpoint-style refusal. The closed allowlist remains checkpoint-only. |

## 2. Source and line input

| # | Operation | Current producer and seam | Kind | Session owner and required record |
|---|---|---|---|---|
| 2.1 | Whole source read | `start_input` reads the entire resolved file with `Host::read_file_lines` (or `read_file_lines_with_bytes` only for tracked aux) into `FileData.lines` (`crates/lrs-vm/src/input.rs:204-225`). | O | Snapshot bytes at open. `FileData.lines` is an attempt-local baseline; do not share it with another attempt. |
| 2.2 | Schema of a file record | `FileData {name, display, lines, next}` (`crates/lrs-vm/src/lib.rs:139-145`). | S | Restored from format only when the format legitimately contains it; otherwise fresh per attempt. `next` is a cursor over buffered lines, not an OS offset. |
| 2.3 | Line consumption | `read_next_line` takes `lines[next]`, increments `next`, and stores one line in `buffer` (`crates/lrs-vm/src/input.rs:88-111`); `store_line` appends `\endlinechar` (`:114-139`). | S/R | Reset with `State`; no cross-attempt cursor. |
| 2.4 | Semantically consumed vs loaded | `FileData.lines` contains the whole file, while `next`/`InputState.loc` identify the current buffered line and cursor. A changed suffix is already in memory even if not tokenised. | S | Journal must distinguish `OpenWhole` from `ConsumeLine`. Future suffix reuse may replace unread lines, but raw whole-file observations invalidate that reuse. |
| 2.5 | `\openin` whole-file read | `Host::open_in_file` `std::fs::read`s the whole file, splits lines, stores a `ReadStream` (`host.rs:304-311`; `ReadStream` at `:85-88`). | O/S | Read through overlay/base view and snapshot bytes at open. `\read` then consumes only the buffered lines. |
| 2.6 | `\read`/`\readline` | `read_toks` calls `Host::next_in_line`, and `Host::close_in` at EOF (`crates/lrs-vm/src/input.rs:927-997`; `host.rs:313-327`). | S | Attempt-local; `read_open` and `open_in` reset per compile. |
| 2.7 | Terminal input | `read_terminal_line` reads `std::io::stdin().lock()` when interaction permits (`crates/lrs-vm/src/input.rs:1008-1022`). | O | Session must bind `StdinPolicy::Closed`/`Queue`; a daemon cannot share process stdin. Nonstop/batch without terminal reads is the first-slice profile. |
| 2.8 | Empty file/EOF | Empty file becomes one blank line (`input.rs:227-246`); `\everyeof` is inserted once per file level (`input.rs:156-167`). | S | Reset with input state. |
| 2.9 | `\inputlineno` | Derived from live `InputState.line` (`crates/lrs-vm/src/lib.rs:1677-1683`). | S | Reset per attempt; no cache across attempts. |
| 2.10 | Source overwrite by attempt | No current path writes the main source. `\openout` can name it. | E | Overlay may create/truncate any named path, including the source path, exactly as TeX would. The source overlay itself is read-only and separate. |

## 3. Named output, log and terminal

| # | Operation | Current producer and seam | Kind | Session owner and required record |
|---|---|---|---|---|
| 3.1 | Log open | `Vm::run` opens `job.log` as soon as the job name is known; `Host::open_log` uses `File::create`, truncating immediately (`crates/lrs-vm/src/lib.rs:1764-1769`, `:1811-1848`; `host.rs:272-275`). | E | Attempt-local log entry; no durable truncation until commit. Record preexisting/created and the exact path identity. |
| 3.2 | Log append/resume | `Host::open_log_append` is checkpoint-resume only (`host.rs:277-285`). | E/N | Leave unchanged. Do not reuse for session attempts. |
| 3.3 | Log/terminal printing | `write_term` writes to `BufWriter<Stdout>`; `write_log` writes to `BufWriter<File>` (`host.rs:260-270`); `print.rs` selects terminal/log streams. | E | Terminal policy (`Forward`/`Capture`/`Closed`) separate from log file. A discarded attempt can discard log bytes but not already-forwarded terminal bytes. |
| 3.4 | `\openout` immediate | `do_openout`/`execute_openout` resolve no search path; `Host::open_out_file` checks checkpoint ownership, uses `File::create` and records creation (`crates/lrs-vm/src/io.rs:159-221`; `host.rs:330-348`). | E | Overlay open handle: resolve output identity, truncate logical bytes, record preexisting/created, stream id and open sequence. |
| 3.5 | `\openout` deferred | Deferred whatsits store stream/name; `out_what` executes them at shipout (`io.rs:176-186`, `:372-391`). | E | Same overlay open; event order must follow shipout order, not scan order. |
| 3.6 | `\write` immediate/deferred | `do_write` and `write_out_tokens`; stream 0..15 writes named output, 16/17 go to log/terminal, 18 is shell (`io.rs:223-300`). | E | Write to the open overlay handle at its current position; log/terminal through sinks. Record write offset/length and stream. |
| 3.7 | `\closeout` | `do_closeout`/`Host::close_out` flushes and removes the stream (`io.rs:263-274`; `host.rs:360-366`). | E | Close handle, flush to overlay (not durable). Keep the file entry for later reads. |
| 3.8 | `\write18` | No subprocess. Disabled reports the source message; restricted reports unsupported and raises a TeX error (`crates/lrs-vm/src/io.rs:302-357`). | E | First slice: keep policy and diagnostics; no external command journal. A future executor is a separate capability, not a file overlay. |
| 3.9 | Format dump | `Host::write_binary` uses `std::fs::write` (`host.rs:382-385`); dump path is CLI/test-only. | E | Not part of session compile. Do not silently route a format build through an attempt transaction. |
| 3.10 | Output directory/job identity | `job_name` comes from `-jobname` or the first input name; log/PDF use `job.log`/`job.pdf` relative to process cwd (`crates/lrs-vm/src/lib.rs:1764-1769`, `:1811-1820`; `crates/lrs-vm/src/pdf/shipout.rs:1260-1267`). There is no `-output-directory`/`TEXMFOUTPUT` implementation. | O/E | Session binds canonical cwd/output root and job name. Do not use process `set_current_dir` for a session; resolve all relative names against the bound cwd. |
| 3.11 | Preexisting aux/out | `File::create` truncates any existing path; `created_new` records whether it existed (`host.rs:340-347`). | E | Overlay must preserve the distinction for rollback and for `\openout` reopen semantics. A successful commit may replace a preexisting file; a discarded attempt must leave it untouched. |

## 4. PDF finalization

| # | Operation | Current producer and seam | Kind | Session owner and required record |
|---|---|---|---|---|
| 4.1 | PDF output name | `check_pdfversion`/`freeze` sets `job.pdf` or `texput.pdf` (`crates/lrs-vm/src/pdf/shipout.rs:1260-1279`). | R/S | Attempt-local; reset with PDF runtime. Bind job/cwd. |
| 4.2 | PDF document runtime | `pdf_doc: Option<PdfDocument>` owns pages/objects; `pdf_font_cache`, `pdf_font_attrs`, `pdf_vf`, `pdf_color`, `pdf_marks`, `pdf_meta`, counters (`crates/lrs-vm/src/lib.rs:693-806`). | R | Never shared. Fresh per attempt. |
| 4.3 | Final serialization/write | `PdfDocument::finish` builds bytes and calls `std::fs::write(&self.output_name, &bytes)` (`crates/lrs-vm/src/pdf/mod.rs:801-878`). | E | Split serialization from publication: return finished name/pages/bytes; publish through Host overlay. Native CLI writes directly as today. |
| 4.4 | Zero-page PDF | `finish_pdf_output` writes an empty file with `std::fs::write` when a document exists but has no accepted pages (`crates/lrs-vm/src/lib.rs:1951-1957`). | E | Same publication seam; an empty PDF is an output entry, not "no output". |
| 4.5 | `\pdfobj file` | File payload is resolved/read at write time, including late shipout, not at scan time (`crates/lrs-vm/src/pdf/shipout.rs:3146-3185`; immediate at `:3237`). | O/E | Overlay must serve the current attempt view at the actual read; a file created by an earlier `\openout` is visible. A file changed after scan is seen at write. |
| 4.6 | PDF images | `\pdfximage` reads bytes and stores both `ImageStore` metadata and runtime `pdf_image_data` (`crates/lrs-vm/src/pdfext.rs:884-976`; `crates/lrs-vm/src/lib.rs:198-208`). Shipout re-reads if bytes were dropped (`crates/lrs-vm/src/pdf/shipout.rs:2410-2440`). | O/R | Attempt-local image bytes; never reuse across attempts. Re-read at shipout must see the same overlay/base view as the attempt. |
| 4.7 | PDF imports | `SourceCache` owns parsed documents and `InObj` maps; `find_add` reads/parses; `source_file_stat` uses `std::fs::metadata` for released-document reuse (`crates/lrs-vm/src/pdf/import.rs:502-512`, `:556-700`). | O/R | Attempt-local cache. Stat through overlay so an attempt-created/changed PDF is observed; do not share parsed documents across attempts. |

## 5. Raw file utilities

| # | Operation | Current producer and seam | Kind | Session owner and required record |
|---|---|---|---|---|
| 5.1 | `\pdffilesize` | `pdfutil::file_size_observed` resolves via `find_input`, then `Host::file_metadata`; primitive records a private receipt (`crates/lrs-vm/src/pdfext.rs:422-446`; `crates/lrs-vm/src/pdfutil.rs:235-249`). | O | Overlay stat: size of logical bytes, not base file. Record `Stat` and result. |
| 5.2 | `\pdfmdfivesum file` | `md5_file_observed` resolves and reads whole file; string form hashes tokens (`crates/lrs-vm/src/pdfext.rs:447-475`; `pdfutil.rs:279-294`). | O | Overlay whole read and digest. String form is not a file observation. |
| 5.3 | `\pdffiledump` | `file_dump_observed` resolves, reads whole file, slices offset/length with clamping; `length=0` returns empty without resolving (`crates/lrs-vm/src/pdfext.rs:477-536`; `pdfutil.rs:251-277`). | O | Overlay range read. `length=0` must not create a lookup/journal read. |
| 5.4 | `\pdffilemoddate` | `file_mod_date` resolves, then `Host::file_metadata`; missing mtime falls back to `pdf.start_epoch` (`crates/lrs-vm/src/pdfext.rs:394-421`; `pdfutil.rs:218-224`). | O | Overlay metadata. Attempt-created file mtime is clock-dependent; see `REPORT.md` §6.5. |
| 5.5 | Missing result | `find_input` returns `None`; utilities return empty bytes (`pdfutil.rs:230-233`). | O | Journal `Absent` plus utility. Later attempts may see a new file; unlike the checkpoint guard this is not a rejection. |
| 5.6 | Canonical target/role | `classify_raw_file_observation` canonicalizes and stamps owned aux/out roles (`crates/lrs-vm/src/lib.rs:438-505`). | O/N | Session journal records canonical target independently of private checkpoint roles. Do not reuse `RawFileObservation` as the session journal. |
| 5.7 | Private checkpoint receipts | V6-V12 capture/revalidate utility results, phases and bounded ledgers (`crates/lrs-vm/src/lib.rs:533-583`, `:1108-1165`; tests `checkpoint/tests.rs:3258-3335`, `:4830-4935`). | N | Leave semantics unchanged. The session journal is dynamic per attempt, not a capsule profile. |

## 6. Clock, environment, randomness, shell

| # | Operation | Current producer and seam | Kind | Session owner and required record |
|---|---|---|---|---|
| 6.1 | Startup clock/date | `Host::new` captures `start_secs/micros`, `SOURCE_DATE_EPOCH`, `FORCE_SOURCE_DATE`, broken-down `year/month/day/time` (`crates/lrs-vm/src/host.rs:126-179`). | O/R | `HostProfile`/`SessionEnv` captured once; an attempt clock starts at attempt begin when matching a fresh process. |
| 6.2 | `\pdfelapsedtime` | `PdfState` timer starts from `Host::start_clock` (`crates/lrs-vm/src/pdfstate.rs:241-255`); primitive reads `Host::now_parts`/`elapsed` (`scan.rs:842`; `pdfext.rs:2097`). | O/R | Attempt-local timer. `\pdfresettimer` only resets the attempt. A session must not expose the process uptime. |
| 6.3 | Random seed | `PdfState::new` seeds from startup micros/secs; `\pdfrandomseed` reads `random_seed` (`pdfstate.rs:241-255`; `scan.rs:850`). | R | Attempt-local seed. Deterministic tests use explicit `\pdfsetrandomseed` or a fixed attempt clock; do not promise matching native random draws otherwise. |
| 6.4 | PDF dates/IDs | `creation_date` uses `pdf.start_epoch` and `SOURCE_DATE_EPOCH`; trailer ID hashes creation date + output name (`crates/lrs-vm/src/pdfutil.rs:172-224`; `crates/lrs-vm/src/lib.rs:1871-1919`). | O/R | Session clock/profile must be fixed for deterministic comparison. Output name is part of identity. |
| 6.5 | File mtimes | `Host::file_metadata` uses real mtime (`host.rs:245-253`); `\pdffilemoddate` exposes it. | O | Preexisting files can be fixed by test setup. Attempt-created outputs have clock-dependent mtime; exact differential handling is unresolved (see `REPORT.md` §10). |
| 6.6 | Environment reads | `SOURCE_DATE_EPOCH`, `FORCE_SOURCE_DATE`, `LRS_MAX_PRINT_LINE`, `LRS_TINYTEX_BIN`, `HOME`, `KPSE_DOT`, `TEXMF*`, `TZ` (via `libc`), `LRS_LOG_OPENOUT` (`host.rs:166-178`, `:209-241`, `:695-704`; `io.rs:364-370`). | O | Capture once. Do not re-read live environment in a session. `TZ` is process-global; one TZ per process unless the process environment is externally fixed. |
| 6.7 | Program/invocation identity | `PROGRAM_NAME` is a process `OnceLock` (`host.rs:66-83`); `Kpse` uses it for qualified variables. | O/R | Bind invocation/progname in `SessionEnv`; do not let two sessions with different progname share the global. First slice: one invocation identity per process. |
| 6.8 | Shell policy | `ShellEscapePolicy` is launch-time `Vm` state; `\pdfshellescape` reports 0/2; no process execution (`crates/lrs-vm/src/shellescape.rs:30-165`). | R | Per-session launch policy. No command journal in first slice. |
| 6.9 | Pipe input | Restricted shell `|` input is explicitly rejected (`crates/lrs-vm/src/input.rs:174-187`). | E | Keep refusal. Do not treat a pipe as a normal file overlay. |

## 7. Format, checkpoint and capsule boundaries

| # | Operation | Current producer and seam | Kind | Session owner and required record |
|---|---|---|---|---|
| 7.1 | Format decode/restore | `Vm::load_format`: read bytes, bincode `FormatState`, validate printable table, restore, scrub, rebuild handlers, reset runtime PDF/font/import state (`crates/lrs-vm/src/dump.rs:229-395`, `:593-680`). | S/R | `FormatBaseline` may cache immutable encoded bytes/identity. Each attempt gets an independent restored `State`/handlers; do not share a mutable VM. |
| 7.2 | Format runtime resets | Load scrubs input/job/log/page/PDF/font/VF/color/regex/marks/meta and resets `PdfState.start_epoch`; it does not replay prefix work (`dump.rs:325-390`, `:593-680`). | R | Reuse this exact semantics. A session's attempt reset should be the same shape, not a new DTO profile. |
| 7.3 | Private checkpoint allowlist | `DependencyKind` is Source/Tfm/FontMap/Type1Font/Encoding/VirtualFont (`crates/lrs-vm/src/checkpoint.rs:284-312`); captured by `collect_dependencies`/`dependency_for` (`:1002-1074`); continuation lookup guard (`:1536-1706`). | N | Do not extend or reinterpret as a dynamic journal. It is a closed continuation contract for pre-first-shipout capsules. |
| 7.4 | Checkpoint source/host/log identity | `SourceIdentity` full bytes; `HostIdentity` clock/TCX/env; log prefix; aux/out baselines (`checkpoint.rs:314-425`; `checkpoint/loaded_aux.rs:254-400`). | N | Leave unchanged. Session has its own journal, not a V13 capsule. |
| 7.5 | Checkpoint output rollback | Created outputs removed; aux/log prefixes restored; PDF removed on refusal (`checkpoint.rs:1759-1773`; `checkpoint/loaded.rs:2134-2160`). | N | Existing profiles keep direct durable writes. Session rollback is in-memory overlay discard; do not claim a common transaction implementation. |
| 7.6 | V11/V12 fixtures | V11 `LATEX_HYPERREF_TWO_PASS` (`crates/lrs-vm/src/checkpoint/tests.rs:9461-9475`) and fixture files (`docs/trial/hyperref-suffix-edit-contract-2026-11-15/FIXTURE.md`); V12 report/negative matrix (`/home/philip/.t3/worktrees/latex-rs/t3-53073bd6-591ff2e043295c00/docs/trial/hyperref-suffix-edit-v12-2026-11-15/REPORT.md`, `NEGATIVE-PLAN.md`). | N | Use as adversarial test inputs only. V12 is unmerged/unreviewed; do not import its implementation or claim its profile. |

## 8. Direct `std::fs`/process bypasses worth naming

These are the places a session layer must intercept or deliberately exclude. Calls
inside `#[cfg(test)]` modules and checkpoint/capsule code are not ordinary
compile seams.

| Bypass | Location | Effect/observation | Session treatment |
|---|---|---|---|
| PDF final write | `crates/lrs-vm/src/pdf/mod.rs:876` | Truncates/writes `job.pdf` at document end. | Replace with finished-bytes return + Host publication. |
| Zero-page PDF write | `crates/lrs-vm/src/lib.rs:1956` | Writes empty PDF. | Same publication seam. |
| PDF import stat | `crates/lrs-vm/src/pdf/import.rs:504` | `dev/ino/mtime/size` for released-document reuse. | Overlay stat. |
| Log create | `crates/lrs-vm/src/host.rs:273` | Truncates log at job start. | Attempt log entry. |
| Output create | `crates/lrs-vm/src/host.rs:341` | Truncates/creates named outputs. | Overlay output handle. |
| Format read/write | `crates/lrs-vm/src/host.rs:383-389` | `.lfmt` bytes. | Session baseline read; dump stays native. |
| TCX read | `crates/lrs-vm/src/host.rs:492` | `.tcx` translation file. | Resolver/read layer. |
| Source/aux/metadata reads | `crates/lrs-vm/src/host.rs:245-258`, `:304-311`, `:526-538` | Whole-file/stat reads. | Base/overlay view. |
| stdin | `crates/lrs-vm/src/input.rs:1013` | Terminal input. | `StdinPolicy`. |
| stdout | `crates/lrs-vm/src/host.rs:130` | Terminal output. | `TerminalPolicy`. |
| Clock | `crates/lrs-vm/src/host.rs:182-187`; `pdfstate.rs:241` | Startup/elapsed/random. | Attempt clock/profile. |
| Environment | `crates/lrs-vm/src/host.rs:170`, `:210`, `:224`, `:230`, `:698`; `io.rs:453` | Live process env. | Captured `SessionEnv`; no live reads after start. |
| `current_dir`/canonicalise | `crates/lrs-vm/src/lib.rs:446-451`, `:502-503`, `:1185-1186`; checkpoints | Path identity relative to process cwd. | Bound session cwd; no `set_current_dir`. |
| `read_dir`/listings | `crates/lrs-kpse/src/search.rs:223-280` | Directory scan cache. | Attempt-scoped/invalidated resolver view. |
| Process output | `crates/lrs-vm/src/main.rs:76`; checkpoint `process::exit` | CLI stdout/exit only. | Session API reports `AttemptOutcome`; no process exit. |

## 9. What must reset per attempt

Reset does not mean "every field was touched by `Clone`". These are semantic
owners:

- `State`: eqtb values/meanings/save stack, nodes/box registers, macro/token
  lists, input stacks/buffer/files/read streams, condition/align stacks, page
  builder/inserts/marks, scanner state, error/history, job/log names, PDF
  object/image/import tables, glyph-to-Unicode table, hyphenation/pattern
  state, font records created during the attempt.
- `Vm` runtime: `handlers` (rebuilt), transient scanner/dispatch fields,
  `pdf_doc`, `pdf_font_cache`, `pdf_font_attrs`, `font_codes`, `font_expand`,
  `pdf_vf`, `pdf_color`, `pdf_graphics`, `pdf_regex`, `pdf_marks`, `pdf_meta`,
  PDF counters, image config/form state, raw/checkpoint ledgers.
- `Host` attempt view: terminal/log policy state, open output handles, open
  input streams, attempt clock/date, attempt file overlay/journal, created
  output identities, current job/output binding.
- Attempt resolver view: directory/listing caches and any negative/positive
  lookup memo that could hide a file appearing between attempts.

Do not share: `BufWriter<File>`/`Stdout` handles, `FontCache` (`Rc<FontFace>`,
descriptors with object IDs, used subset tags), `SourceCache` (`lopdf`
documents and `InObj` maps), `PdfDocument`, `Handlers` as a mutable table (fn
pointers are copyable but the table is rebuilt), thread-local lookup guards,
process-global `PROGRAM_NAME`/`KPSE`/`TZ`.

Can be shared only after measurement: immutable format bytes/identity, Kpse
config/`ls-R` baseline, pure handler fn tables, perhaps immutable token/font
subtables via structural sharing. None of those is required for the first
slice, and none proves semantic snapshot independence.

## 10. Source-map conclusion

The current engine already centralises most ordinary file I/O in `Host`, but
not all: PDF finalization, PDF-import stat, source/aux reads in some paths, and
the private checkpoint writes bypass or augment it. A session must route
**observations** through an attempt view rather than special-casing output
paths. That is the difference between "the engine reads its own overlay" and
"the engine pretends its own outputs are not files."
