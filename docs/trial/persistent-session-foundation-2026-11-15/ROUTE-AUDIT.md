# Session-mode Host/I/O route audit

This is a targeted audit of every seam named in
`docs/trial/session-host-io-design-2026-11-15/SOURCE-MAP.md`, not a proof that
every future file path is routed.  Native/checkpoint-only static paths are
listed explicitly at the end.

Labels: **A** = ordinary attempt view (`Host::*_io` -> `FileLayer`), **N** =
native/checkpoint direct behavior retained, **J** = journal event.

## 1. Resolution and input

| Seam | Attempt route | Journal / evidence |
|---|---|---|
| Local-first lookup | `Host::find_file_io` -> `FileLayer::find_file`; local spelling remains relative, bound cwd supplies I/O identity | `Lookup{via=Local/Overlay}`; `journal_records_local_database_and_negative_lookups` |
| Byte-name lookup | `Host::find_file_bytes_io` -> `FileLayer::find_file_bytes` | `Lookup` preserves exact byte name; non-UTF-8 suffix fallback retained |
| kpathsea lookup | captured `Kpse` with `with_env_at`, `find_with_overlay`; disk/explicit candidates consult the attempt overlay; relative spellings preserved; volatile caches cleared per attempt | `Lookup{via=Database/Disk/Direct/Overlay}`; local/database/absent and relative-`TEXINPUTS` tests |
| Resolution caches | `Kpse::clear_caches` at `Session::start`; config/`ls-R` baseline shared | later attempt sees file appear; no negative lookup memo |
| Environment/config | captured once in `SessionEnv`; no live `std::env` reads in attempts except documented process-global `TZ`/localtime | two interleaved sessions with different cwd/`TEXINPUTS` test |
| Source whole read | `input.rs:171` -> `Host::read_file_lines_io` -> `FileLayer::read_source_lines` | `Read{mode=Source{lines}}`, `SourceOpen{prefetched_bytes,lines}` |
| Source line consumption | `input.rs:71` `end_file_reading` -> `Host::note_source_consumed` | `SourceConsumed{consumed_lines}`; prefetched vs consumed distinct |
| `\openin` / `\read` | `io.rs:90` lookup -> `Host::open_in_file` -> `FileLayer::open_input`; `next_in_line`/`close_in` route to layer | `OpenInput{bytes,lines}`, `InputConsumed{consumed_lines}` |
| Terminal stdin | `input.rs:1016` -> `Host::read_stdin_line`; session `StdinPolicy::Closed` returns EOF | interactive modes refused by `Session::new` |
| Empty/EOF source | existing `start_input` semantics unchanged | source consumed count 0 |
| Source overlay | `Session::start` installs `SourceInput::Memory` bytes at the actual file name TeX opens (`.tex` appended when absent); reads/lookups/raw utilities of that target see overlay bytes; disk source never written; logical mtime is the attempt clock | `SourceOverlay`; memory-vs-staged and disk-untouched test |

## 2. Named output, log, terminal

| Seam | Attempt route | Journal / evidence |
|---|---|---|
| Log open | `Vm::open_log_file` -> `Host::open_log` -> `FileLayer::open_log` (`io.rs:819`); preflight parent/target, no durable truncation | `LogOpen`; unwritable-parent test |
| Log write/flush | `Host::write_log` -> attempt log buffer; `Host::flush_log`/commit flush to layer bytes; no durable file | log bytes published only at commit; error-time flush behavior retained |
| Terminal | `Host::write_term` -> `Forward`/`Capture`/`Closed`; `flush_term` matches policy | captured terminal begins with banner; terminal is explicitly non-transactional |
| `\openout` immediate/deferred | `io.rs`/`out_what` -> `Host::open_out_file` -> `FileLayer::open_output`; hardlink aliases share one inode view; two concurrent hardlink handles refused | `OutputOpen{created,preexisting_symlink}`; hardlink test |
| `\write` | `Host::write_out` -> `FileLayer::write_output`; 8 KiB `BufWriter`-equivalent visibility, per-stream logical position, zero-fill beyond EOF | `OutputWrite{position,len,total}`; buffer/multi-handle test |
| `\closeout` | `Host::close_out` -> `FileLayer::close_output`; flush then remove handle; entry remains readable | `OutputClose`; native-visibility test |
| Stream selector/open query | `Host::is_out_open` checks attempt handles | read-after-write test |
| `\write18` / pipes | unchanged disabled/restricted diagnostics; no execution | not part of file layer |
| Commit | `FileLayer::commit` flushes output/log buffers, preflights all roles, publishes log → sorted outputs → PDF; dangling symlinks write through the target; short temp names for new paths | `Publish`, `PublishRefused`, `PublishFailed`, returned in `Committed.journal`; symlink/dangling/hardlink/long-name/partial tests |
| Discard | drop `CompileAttempt`/layer; no durable side effect | byte-identical prior artifacts test |

## 3. Raw file utilities

| Seam | Attempt route | Journal / evidence |
|---|---|---|
| `\pdffilesize` | `pdfext.rs:426` -> `pdfutil::file_size_observed_io` -> `find_input_io` + `Host::file_metadata_io` | `Lookup` + `Stat`; raw-utility test |
| `\pdfmdfilemoddate` | `pdfext.rs:394` -> `pdfutil::file_mod_date_observed` -> `Host::file_metadata_io` | `Stat`; attempt-created mtime is attempt-clock policy, not live mtime |
| `\pdfmdfivesum file` | `pdfext.rs:453` -> `md5_file_io` -> `Host::read_file_io(ReadMode::Digest)` | `Read{mode=Digest}` |
| `\pdffiledump` | `pdfext.rs:516` -> `file_dump_io` -> `Host::read_file_range_io` | `Read{mode=Range{offset,requested,returned}}`; `length=0` returns before lookup, no read event |
| String `\pdfmdfivesum` | ordinary token hashing, no file observation | unchanged |
| Missing result | lookup `Absent`; utilities return empty | targeted missing/zero-length test |
| Open output visibility | reads/stat see only flushed bytes; `\closeout` exposes buffered writes, matching native `BufWriter` | `open_output_matches_native_bufwriter_visibility` |

## 4. Fonts, maps, images, imports, PDF objects

| Seam | Attempt route | Journal / evidence |
|---|---|---|
| TFM | `fonts.rs:995` `read_font_info_io`; all VM call sites (`fonts.rs:1455`, `:1527`, `font_expand.rs:230`, `pdf/shipout.rs:750`) use it | `Lookup Tfm` + `Read Whole`; font-journal test |
| Font map | `FontCache::face_io`/`map_operation_io` -> `process_file_in` (`pdf/font.rs:335`) with `Host` | `Lookup Map` + `Read Whole`; map lookup test |
| Type1/encoding | `load_face_in` (`pdf/font.rs:1586`) with `Host`; replacement path `replacement_face_io` | `Lookup Type1/Enc` + reads; font-journal test |
| VF | `ensure_vf_kind` (`pdf/shipout.rs:803`) -> `Host::find_file_io`/`read_file_io` | `Lookup Vf` (including negative) + read |
| `\pdfximage` | `pdfext.rs:961` lookup/read; attempt-local image bytes/caches | `Lookup` + `Read Whole`; image-change test |
| Image re-read at shipout | `pdf/shipout.rs:2421` lookup/read through Host | `Read Whole` |
| `\pdfobj file` | `pdf/shipout.rs:3171` lookup/read at write time | `Read Whole`, sees overlay-created file; pdfobj test |
| PDF import open/stat | `pdfext.rs:995`, `pdf/shipout.rs:3029` -> `Host::source_file_stat_io` -> `FileLayer::stat_identity`; `find_add_with_stat`/`finish_write_with_stat` | `Stat`; duplicate inclusion + changed-PDF reread test |
| Dumped image rows | session format load refuses nonempty `pdf_images.entries` before restore; native format load unchanged | `dump.rs:250` refusal |

## 5. PDF finalization

| Seam | Attempt route | Journal / evidence |
|---|---|---|
| Serialize final PDF | `PdfDocument::finish` returns `FinishedPdf {name,pages,bytes}`; no write inside `pdf/mod.rs` | final bytes owned by layer |
| Final publication | `Vm::finish_pdf_output` `lib.rs:2007` -> `Host::publish_pdf` -> `FileLayer::publish_pdf` | `PdfWrite` then commit `Publish{Pdf}`; PDF last |
| Zero-page PDF | `lib.rs:1967` publishes empty bytes through the same seam | empty `main.pdf` test |
| PDF write failure | typed `io::Error` -> native-like TeX fatal diagnostic, no fake success | `report_pdf_publish_error` |
| Log summary | printed from returned pages/length; identical log campaign | six-case exact logs |

## 6. Clock, environment, format, checkpoints

| Seam | Behavior |
|---|---|
| Startup date/time/random | Host created per attempt from captured `SOURCE_DATE_EPOCH`/`FORCE_SOURCE_DATE`; `PdfState::new` seeds from attempt clock; `\pdfelapsedtime` uses `Host::elapsed_now` (fixed clock = 0, live = attempt start), timer reset after format restore |
| File mtime | preexisting = real metadata; attempt-created = attempt clock; documented limitation |
| `TZ` | process-global; captured only for record, not claimed isolated |
| `PROGRAM_NAME` | session uses its own `progname` for `Kpse`; the process `OnceLock` is not consulted |
| Format baseline | `FormatBaseline::load` reads/validates/hashes bytes once; `Vm::load_format_bytes` decodes/restores/validates/scrubs/rebuilds handlers per attempt (`dump.rs:246`) |
| Ordinary format load | `Vm::load_format` reads bytes and calls the same `load_format_data`; identity uses the native `Path` for checkpoint provenance |
| Format dump | attempt `Host::write_binary` returns typed unsupported |
| Checkpoint V2–V11 | untouched code paths; no session guard installed; static `Host::find_file`/`read_file`/`file_metadata` wrappers remain for checkpoint/native tests |
| `ImageStore::from_table` | only reached by native format restore; session refuses formats with image rows, so it cannot silently read outside the attempt |
| `classify_raw_file_observation` / loaded-input ledgers | only populated by the crate-private checkpoint tracking policy; session VMs are tracking-disabled |

## 7. Remaining direct/static paths and why they are not session bypasses

- `Vm::load_format` / `Host::read_binary` / `find_format_file`: native CLI and
  checkpoint format loading only; a session refuses `write_binary` and binds
  format bytes at session start.  A source argument beginning with `&` is
  refused by `Session::start`.
- `Host::find_file`, `find_file_bytes`, `read_file`, `file_metadata`,
  `read_file_lines`: native/checkpoint wrappers; ordinary-engine call sites
  migrated to the `_io` forms.  `read_file_lines_with_bytes` was removed because
  its only ordinary caller was migrated.
- `pdfutil` non-`_io` wrappers: checkpoint receipt revalidation and tests only.
- `pdf/image.rs` `ImageStore::from_table`: format restore only; session refuses
  image rows.  `pdf/import.rs` `source_file_stat` is the native fallback; the
  session uses `stat_identity`.
- `hyph.rs` static `Host` reads: test-only `load_english` helper, not an
  ordinary compile seam.
- `input.rs` `read_terminal_line` now calls `Host::read_stdin_line`; the
  session policy is closed and interactive modes are refused at session
  creation.
- `io.rs` `write_shell_escape`: no execution; unchanged policy diagnostics.
- `main.rs` CLI and checkpoint process-exit paths are untouched.

## 8. Audit conclusion

Every seam required by the design's source map has a session-mode route and a
focused test or campaign comparison, except ordinary paths that are explicitly
native/checkpoint-only or refused above.  This does not prove journal
completeness, process-global isolation beyond the documented limits, or
crash-atomic publication.

## 9. Repair notes from the independent pre-review

- Lookup now probes disk and explicit search candidates with the attempt
  overlay (`Kpse::find_with_overlay`); database/`ls-R` candidates are not
  synthesized from the overlay because a clean kpathsea lookup would not see a
  file absent from the database.  A relative disk element keeps its relative
  spelling in diagnostics.
- `!!` database roots are compared after resolving the element under the bound
  cwd; the database itself remains a session baseline.
- Existing writable outputs in a non-writable parent are allowed (native
  `File::create` does not require parent write permission); creation still
  requires a writable parent, and dangling-symlink creation checks the target
  parent.
- Output and log visibility follows native `BufWriter` buffering until flush or
  close; commit flushes as a finished process would.
- Hardlink aliases share the overlay view by device/inode; a sequential reopen
  through another name moves the logical entry, and two concurrent handlers
  through distinct hardlink names are explicitly refused.
- A dangling symlink is published by writing its target, preserving the link.
- Temp publication names are short, so a native-valid long basename does not
  fail because of the session's own suffix.
- Released-PDF identity includes a content digest, so same-length rewrites are
  not mistaken for the old document.
- Explicit session `TZ` overrides are rejected; process-global `TZ` remains a
  documented limit.
