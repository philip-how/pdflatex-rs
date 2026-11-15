# Field and phase definitions

All times are milliseconds from the diagnostic `process_start`, except where a
formula explicitly subtracts another event.  The observer writes TSV records to
`LRS_DIAG_FILE` and never to the TeX log.  Complete source is
`instrumentation/diag.rs` plus `instrumentation/instrumentation.patch`.

## E1 events

| event | meaning |
|---|---|
| `process_start` | first statement of `main`, after exec/loader. `t=0`. |
| `vm_new` | `Vm::new` returned in `main`; includes host/kpse setup only. |
| `run_begin` | entry to `Vm::run`, before `&fmt` format selection. |
| `format_load_begin` | entry to `Vm::load_format`. |
| `format_read_end` | format file bytes read. |
| `format_decode_end` | bincode `FormatState` decode finished. |
| `format_restore_end` | `FormatState::restore` returned a live `State`. |
| `format_scrub_end` | `scrub_loaded_state` and font-param validation finished. |
| `format_scratch_begin/end` | scratch `Vm::new` used to rebuild handlers. |
| `format_load_end` | all runtime stores reset and handlers published. |
| `main_file` / `input_open` | a `FileData` level was opened; records job/display/depth. |
| `aux_open` / `aux_eof` | first `<job>.aux` file opened / reached EOF. |
| `preamble_end` | first token fetched from the main source file after the main aux EOF; recorded at top of the main loop, before dispatch. |
| `shipout_begin` | `ship_out_box` entry, before traversal. |
| `shipout_end` | `ship_out_box` return after box-list flush; includes traversal, page commit, font/resource work and list free. |
| `main_control_end` | `main_control` returned. |
| `final_cleanup_end` | `final_cleanup` returned (after `\end`/final paragraph). |
| `final_pdf_begin/end` | around `finish_pdf_output`. |
| `pdf_font_begin/end` | `PdfDocument::write_font_objects` (embedding/subsetting). |
| `pdf_pages_begin/end` | pages tree, outlines, names tree, catalog, info. |
| `pdf_objects_begin/end` | `ObjectStore::finish` (object serialization, object streams, compression, xref). |
| `pdf_write_begin/end` | `std::fs::write` of final PDF bytes. |
| `process_end` | end of `main`; VmRSS/VmHWM recorded. |

Because the CLI is invoked with `-fmt=<absolute>`, the format is selected by
the `&name file` first line and loaded **inside `Vm::run`**, after
`run_begin`.  Therefore:

- fixed startup + format = `format_load_end` (from process start);
- document preamble = `preamble_end - format_load_end`;
- document work to final PDF = `final_pdf_end - format_load_end`;
- `preamble_end - run_begin` (reported in raw records) wrongly includes the
  fixed format load and is **not** used as the preamble fraction.

## E1 derived quantities

- `time_to_page_i` (from format loaded) = `shipout_begin_i - format_load_end`.
- Page body interval 1 = `shipout_begin_1 - preamble_end`; interval i>1 =
  `shipout_begin_i - shipout_end_{i-1}`.
- Shipout duration = `shipout_end_i - shipout_begin_i`.
- Document finish = `final_pdf_begin - last shipout_end`.
- Final PDF = `final_pdf_end - final_pdf_begin`; font/pages/objects/write
  components are the matching event pairs.
- Preamble share (document) = `document preamble / (final_pdf_end -
  format_load_end)`.
- Preamble share of typesetting = `document preamble / (last shipout_end -
  format_load_end)`.
- Body share and finish share use the same `final_pdf_end - format_load_end`
  denominator; shipout share is the sum of page shipout durations over that
  denominator.
- `external_ms` = parent wall minus `process_end` (exec/loader/exit and
  parent measurement outside the in-process span; not apportioned).

## End-of-preamble substantiation and uncertainty

`preamble_end` requires a seeded main aux.  The first aux read in
`\document` reaches EOF, then the remaining `\document` tokens and
begin-document hooks run above the main input level; the marker fires on the
first token actually fetched from the main file after that.  In the six cases
the marker line is 1-4 lines after the source's `\begin{document}`:

| case | `\begin{document}` line | marker line |
|---|---:|---:|
| hello | 2 | 3 |
| gx | 5 | 7 |
| 2611.14493 | 43 | 46 |
| 2401.02010 | 128 | 130 |
| 2611.14140 | 39 | 43 |
| 2611.14514 | 84 | 87 |

The marker is taken after one token has been fetched and before it is
dispatched.  `\ignorespaces`-style lookahead may fetch that token as part of
the tail of `\begin{document}`; this is why the marker can be a line or two
after the call.  It is not first-page time: first shipout follows the marker
by 0.5-49.9 ms depending on the first page.  For these cases no class hook starts
a body paragraph before returning to the main file; if one did, the marker
would move later.  Documents without the standard `\@input{\jobname.aux}` read
or without a seeded aux are outside this measurement slice.

## E2 probe fields

At the boundary the probe consumes `vm.state`, measures:

1. `capture_ms`: `FormatState::capture(State)` including token interning;
2. `encode_ms`: `bincode::serialize(&FormatState)`;
3. `decode_ms`: `bincode::deserialize::<FormatState>`;
4. `restore_ms`: `FormatState::restore()` returning `State`;
5. `path_ms`: sum of 1-4 (lower-bound in-memory path, not a whole-VM clone).

`bytes`/`sha256` are the serialized length and digest.  `MiB = bytes /
1048576`.  `rss_before_kb`/`hwm_before_kb` are Linux `/proc/self/status`
VmRSS/VmHWM immediately before the probe; `rss_after_kb`/`hwm_after_kb` after
decode+restore.  Counts are recorded before capture: CS slots/entries,
meanings, save stack, node slots/used, fonts, input file count/bytes, input
levels, PDF object slots, runtime object bodies bytes, destination-name bytes,
write-log length, PDF pages/fonts.

The probe exits with status 0 **before PDF/aux commit**; `hello.aux` and logs
in E2 run directories are partial or empty.  No E2 run is resumed, and no E2
sample is included in E1 timing.

## What `State`/`FormatState` does not own

Source anchors (clean reviewed tree):

- `crates/lrs-vm/src/lib.rs:160` `State` (no `Clone`); `:636` `Vm`.
- `crates/lrs-vm/src/snapshot.rs:94` `FormatState`; `:266-267`
  `pdf_image_data: _`, `pdf_imports: _` (runtime image bytes and `lopdf`
  source documents are explicitly dropped).
- `crates/lrs-vm/src/pdf/object.rs:341-359`: `ObjectStore` runtime half
  (bodies, used/scheduled/rejected, destination names, object-stream
  level/buffers/write log) is outside the persistent table captured by
  `FormatState`.
- `crates/lrs-vm/src/pdf/mod.rs:268-281`: `PdfDocument` pages, fonts,
  font index, output name/config are outside `State`.
- `crates/lrs-vm/src/pdf/font.rs:526-546`: `FontCache` faces
  (`Rc<FontFace>`), replacement faces, descriptors, tags, warnings.
- `crates/lrs-vm/src/lib.rs:638-...`: `Vm.handlers`, `host`, runtime PDF
  stores (`pdf_font_attrs`, `font_codes`, `font_expand`, `pdf_vf`,
  `pdf_color`, `pdf_regex`, `pdf_graphics`, `pdf_marks`, `pdf_meta`,
  `pdf_pending_objects`, `pdf_image_config`, ...), `raw_file_observations`,
  `loaded_input_reads`, transient scanner/paragraph flags, `scan_toks_spare`.
- `crates/lrs-vm/src/host.rs:90-123` `Host` (terminal/log `BufWriter`,
  open output/input files); `:696` kpse `OnceLock`.
- `crates/lrs-vm/src/checkpoint.rs:1536`, `:2049` and
  `checkpoint/loaded.rs:2062`: thread-local checkpoint state.
- `crates/lrs-vm/src/snapshot.rs:94` `FormatState` is a serializable private
  DTO but has no `Clone`; it is not `Vm`.  `PdfDocument`/`FontFace` use `Rc`,
  and `Host` owns OS handles, so a mechanical `Clone` would not be a complete
  independent snapshot either.
