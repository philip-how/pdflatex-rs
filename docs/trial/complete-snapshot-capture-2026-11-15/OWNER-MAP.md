# Complete typed owner map — temporary research capture

This map records the ownership decision for every field reachable from the
session `Vm`. It is the audit companion to `instrumentation/deepsnap.rs`.
`deep_clone_state` and `deep_clone_vm` destruct the actual structs exhaustively
without `..`; a new field fails compilation until it is added here and given
one of these rules.

Rules:

- **D** — deep owned copy (`Vec`, map, tree, struct, or an explicitly deep
  `Rc` clone).
- **I** — immutable `Rc`/`Arc` handle clone; sharing is semantic and exposes no
  mutation. The audit is per payload type, not per field type.
- **A** — alias-preserving deep copy (identity map, new independent payload).
- **H** — host/file clone with refusal if a native OS handle or unsupported
  policy is present.
- **X** — not captured (process-global/transient outside the supported
  profile); listed explicitly with the reason.

The capture covers the **fixed-clock, batch/closed-stdin, captured-terminal,
session `FileLayer`, uncommitted-attempt** profile. It is not a general
editor/fork/daemon snapshot.

## `State` (all fields)

| Group | Fields | Rule | Notes |
|---|---|---|---|
| Symbol table | `eqtb` | D | `Eqtb` cloned with `CsTable` names/hash, `meanings`, primitives, save stack and all register files. Nested `TokenList` handles are I. |
| Node arena | `nodes` | D | `NodeArena.slots`/`free` deep-cloned. Nodes keep `TokenList`/`NodeId` handles; no arena slot is shared mutably. |
| Semantic nest | `nest`, `cur_list` | D | Includes `SemanticNest.clang`/`delim_ptr` runtime fields, not only serde fields. |
| Box scan context | `box_specs`, `box_contexts`, `depth_threshold`, `breadth_max`, `display_prefix`, `font_in_short_display` | D/I | Value/vector copy; `FontId` is Copy. |
| Fonts | `fonts` | A | Deep copy with `CharInfoStore` identity map: a source `char_base` alias becomes one new shared store; independent TFMs stay independent. |
| Font parameter tables | `font_param_tables` | D | Owned `Vec<FontParamTable>` including words beyond active font counts. |
| Hyphenation | `hyph` | D | Patterns/trie/op tables/exceptions/current language. |
| Parameter stack | `param_stack` | D | Each nested `TokenList` is I. |
| Conditionals | `cond` | D | `CondStack` levels and per-file bookkeeping. |
| Modes/show | `shown_mode`, `is_in_csname` | D | Values. |
| PDF timer/random/map | `pdf` | D | `PdfState` including random array, timer fields and glyph-to-Unicode table. |
| PDF object store | `pdf_objects` | D | `ObjectStore` slots, raw/form/ximage definitions, identifiers, bodies, scheduled/used flags, object-stream memberships/builds, destination names, write log and counters. |
| PDF image metadata | `pdf_images` | D | `ImageTable` entries/counters/load warnings. |
| PDF image bytes | `pdf_image_data` | D | Runtime PNG/JPEG bytes, keyed by image index. Empty in these cases; cloned rather than dropped. |
| PDF imports | `pdf_imports` | D | `SourceCache`/`SourceEntry`/`SourceDocument`: `lopdf::Document`, copied-object map, queue, written set, path/stat. Empty in these cases; cloned rather than dropped. |
| Input stack | `input_stack` | D | `InputState` lexer position, file index, token-list handle, inline backed-up token, name, line, `eof_seen`. |
| Input buffer | `buffer`, `first` | D | Exact bytes and first unread position. |
| Open/read files | `in_open`, `files`, `pseudo_files`, `read_open`, `open_parens`, `force_eof` | D | Every `FileData` (`name`, `display`, all `lines`, `next` cursor), pseudo-file lines and 17 `\read` stream states. |
| Paragraph state | `par_loc`, `temp_head`, `pstack` | D/I | Token handles are I. |
| Scanner state | `cur_val`, `cur_order`, `radix`, `align_state`, `align_stack`, `preamble`, `cur_align`, `cur_span`, `cur_loop`, `cur_head`, `cur_tail`, `scanner_status`, `warning_index`, `long_state`, `name_in_progress` | D/I | Includes partial alignment/box-scan state and current node handles. |
| Current token | `cur_cmd`, `cur_chr`, `cur_cs`, `cur_tok` | D | Captured after the loop fetch; a branch must dispatch this pending token. |
| Mode/error | `mode`, `interaction`, `history`, `error_count`, `help_line`, `help_ptr`, `use_err_help`, `long_help_seen`, `deletions_allowed`, `done`, `fatal` | D | Values/strings. |
| Printing/log layout | `selector`, `old_setting`, `term_offset`, `file_offset`, `tally`, `max_print_line`, `error_line`, `half_error_line`, `trick_buf`, `trick_count`, `first_count`, `string_buf`, `context_l`, `log_name`, `log_opened`, `job_name`, `format_ident`, `first_input_line`, `etex`, `startup_done` | D | Log state is partly in `FileLayer`; these are interpreter counters/name/format paragraph state. |
| Delayed token | `after_token` | D | Copy. |
| Page builder | `dead_cycles`, `total_pages`, `output_active`, `pack_begin_line`, `adjust_active`, `adjust_head`, `adjust_tail`, `page_head`, `page_tail`, `page_contents`, `page_goal`, `page_total`, `page_depth`, `page_stretch`, `page_shrink`, `page_max_depth`, `best_page_break`, `least_page_cost`, `best_size`, `page_ins`, `hold_head`, `hold_tail` | D/I | The live page list, insertion classes, held-over insertions and page metrics; node handles. |
| Marks | `top_mark`, `first_mark`, `bot_mark`, `mark_classes`, `split_first_mark`, `split_bot_mark` | D/I | `TokenList` handles I; mark maps/classes D. |
| Last values | `insert_stack`, `last_penalty`, `last_kern`, `last_glue`, `last_node_type`, `last_badness`, `insert_penalties`, `mag_set` | D | Values and glue spec. |

## `Vm` (all fields)

| Group | Fields | Rule | Notes |
|---|---|---|---|
| Interpreter core | `state` | D | See above. |
| Handlers | `handlers` | D | 128 assignment + 128 expansion `fn` pointers; no mutable registry state. |
| Host | `host` | H | See below; native handles refused. |
| Format provenance | `loaded_format`, `loaded_format_loaded`, `loaded_checkpoint_tracking` | D | Optional identity and policy; session VM is tracking-disabled. |
| Launch policy | `ini`, `shell_escape` | D | Values. |
| Transient scanner | `expr_had_error`, `primitive_payload`, `reswitch`, `cancel_boundary`, `disc_stack`, `eqno`, `set_box_allowed`, `scan_toks_head`, `scan_toks_spare` | D | Includes the resume-relevant `reswitch` and pending primitive payload. `scan_toks_spare` is inert capacity but captured rather than defaulted. |
| PDF document | `pdf_doc` | D | `PdfDocument` output name/config/freeze flags, committed pages, page objects, current pages, PDF font resources (`Rc<FontFace>` I + copied `FontInfo`/used set), font index. |
| Font runtime cache | `pdf_font_cache` | D | Map database/slots, face `Rc<FontFace>` (I), replacement faces, descriptor state/objects/glyph sets/tags, used subset tags, warnings/map events. |
| Font attributes | `pdf_font_attrs` | D | Per-font attr byte strings and no-builtin flags. |
| Font code tables | `font_codes` | D | `FontCodeStore` tables and bindings. |
| Font expansion | `font_expand` | D | `FontExpandStore` entries (blink/elink/stretch/shrink/step/ratio/auto/used). |
| VF store | `pdf_vf` | D | Kinds and `Rc<ParsedVf>` (I) per font, including packets/`Rc<[u8]>`. |
| Color stacks | `pdf_color` | D | Page/form stacks/current/init, literal mode/page mode. |
| Regex state | `pdf_regex` | D | Sub-match count, `pmatch` array, match string, success flag. Compiled POSIX handles are transient and not retained. |
| Graphics state | `pdf_graphics` | D | Position/matrix stacks, page mode/height, last rect. |
| PDF marks | `pdf_marks` | D | Annots/links/dests, running link stack and snapshots, appended mark geometry, generation. |
| PDF metadata | `pdf_meta` | D | Info/catalog/names/trailer token lists (I handles), openaction, outline entries/links, first/last/parent. |
| PDF scalar globals | `pdf_last_annot`, `pdf_last_link`, `doing_leaders`, `pdf_last_x_pos`, `pdf_last_y_pos`, `pdf_retval`, `pdf_last_ximage_pages`, `pdf_last_ximage_colordepth`, `pdf_warn_pagebox` | D | Values. |
| Pending PDF objects | `pdf_pending_objects` | D | Per-page object-number list. |
| Page groups/forms | `pdf_transparent_page_group`, `pdf_transparent_page_group_written`, `pdf_page_group_val`, `pdf_image_config`, `pdf_form_active`, `pdf_shipping_page`, `pdf_cur_page_height`, `pdf_aborted` | D | Option/vector/value state. |
| Raw-file ledger | `raw_file_observations`, `raw_file_observation_overflow`, `raw_file_observation_phases` | D | Empty in tracking-disabled session VMs but cloned, not default-restored. |
| Loaded-input ledger | `loaded_input_reads`, `loaded_input_read_overflow`, `loaded_output_opens`, `loaded_event_seq` | D | Empty in the ordinary session profile but cloned. |

## `Host` / `AttemptHost` / `FileLayer`

| Owner | Fields | Rule | Notes |
|---|---|---|---|
| `Host.term` | `BufWriter<Stdout>` | X/H | Process stdout. Not captured. Session `Capture`/`Closed` policy means no attempt bytes are stored here; `Forward` is refused. |
| Native file handles | `log_file`, `open_out`, `open_out_paths`, `open_out_created_new`, `created_out_files`, `open_in` | X/H | The session routes all of these through `FileLayer`; the clone refuses a nonempty native handle/map instead of dropping it. All campaign clones succeeded, so none was present. |
| Host clock/date | `year`, `month`, `day`, `time`, `start_secs`, `start_micros`, `source_date_epoch`, `force_source_date_raw`, `file_date_utc`, `fixed_clock` | D | Fixed-clock exactness; live “now” is not frozen (see gap below). |
| Host printing | `max_print_line`, `translate_display`, `xord`, `xprn`, `log_openout` | D | Captured bytes/maps/policy. |
| Attempt | `attempt` | H | `AttemptHost` below. |
| `AttemptHost.layer` | `FileLayer` | D | See below. |
| `AttemptHost.terminal` | captured bytes | D | Exact terminal prefix and later bytes. |
| `AttemptHost.terminal_policy`, `stdin` | values | D | `Forward` refused; `Capture` supported; stdin closed in this profile. |
| `FileLayer.cwd`, `output_root`, `attempt_secs` | values | D | Paths/logical clock. |
| `FileLayer.resolver` | `Arc<Kpse>` | I | Shared captured config/DB baseline plus `Mutex` memo caches; no TeX-visible mutable state/output. |
| `FileLayer.overlay` | `BTreeMap<PathBuf, FileEntry>` | D | Source/output entries, target/base state, bytes, dirty/generation, logical mtime, publication parent. |
| `FileLayer.journal` | `Journal` | D | Event vector/overflow flag; diagnostic, not output semantics. |
| `FileLayer` streams | `log`, `log_buffer`, `pdf`, `source_lines`, `input_streams`, `handles` | D | Log/PDF prefix, logical positions, 8 KiB buffers, source/input cursors, output handles with positions/buffers. |
| Test injection | `fail_after_publish` | D | `None` in all campaign runs; cloned when present. |

## Immutable sharing audit

| Payload | Representation | Why sharing is safe |
|---|---|---|
| `TokenList` | `Rc<[Token]>` | Sole constructor/operations expose immutable slices; no `RefCell`/`Cell`, no `Rc::make_mut`. Aliases are source semantics (token-list identity). |
| `FontFace` | `Rc<FontFace>` | All fields are plain owned/immutable data; no interior mutability. |
| `ParsedVf` and packet bytes | `Rc<ParsedVf>`, `Rc<[u8]>` | Immutable parsed/packet payload. |
| `Arc<Kpse>` | shared resolver | Config/DB baseline immutable; `Mutex` fields are lookup memo caches only. No write path during continuation; capture does not clear caches. |
| `CharInfoStore` | `Rc<RefCell<Vec<CharInfo>>>` | **Not shared.** Deep-copied with an identity map so source `char_base` aliases stay aliases and branches cannot mutate each other. |

## Explicit exclusions / gaps

1. `Host` native file/log/input handles and `created_out_files` are refused,
   not silently defaulted. This is a supported-session-profile refusal.
2. `Host::term` stdout and `TerminalPolicy::Forward` are not snapshot-able
   (process-global bytes); `Capture` is the measured policy.
3. Live wall-clock `\pdfelapsedtime`: clock fields and timer state are copied,
   but a live `now()` observation after restore is not frozen. Exactness was
   measured only with `ClockProfile::Fixed { 946684800, 0 }`.
4. Process-global `TZ`/localtime, `PROGRAM_NAME` `OnceLock` and native kpse
   `OnceLock` are not captured; session mode uses `SessionEnv`/captured `Kpse`.
5. Checkpoint thread-local lookup guards/capture hooks are not installed in a
   session VM and are not captured. No checkpoint resume path was used.
6. `pdf_image_data`, `pdf_imports`, `pdf_images` loading, `pdf_vf`,
   `font_codes`, `font_expand` and the raw ledgers were **empty** in the three
   predeclared documents. They are cloned, not omitted, but nonempty semantic
   continuation is not exercised by this campaign.
7. `Instant`/`prepared` attempt timing fields are recreated; they are not
   semantic output state. The snapshot does not carry process uptime.
8. File-layer publication temp-name atomic counters are not captured; they
   only choose a transient temp name at commit and do not affect published
   bytes.

## New-owner procedure

1. Add the field to the exhaustive `Vm`/`State` destructuring and to this map.
2. Choose D/I/A/H/X; for I, prove no interior mutability and no observable
   mutation; for A, prove identity relation; for X, provide a refusal or a
   concrete gap.
3. Add it to the boundary stats or exactness artifacts if it can affect
   output/control.
4. Re-run the fixed timing/exactness/commit/mutation controls; a mismatch is a
   missing observation class, not a reason to normalize state.
