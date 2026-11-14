# Checkpoint / continuation spike (PLAN milestone 5)

Status: **research spike only — no production checkpoint feature, no CLI
surface, no format/schema/golden change, no incremental-edit support claim.**

- Work window: 2026-11-14T03:55Z–2026-11-14T04:2xZ Saturday (paid window).
- Base: `667c695` (`engine 85b210d` content; released binaries/formats untouched).
- Engine under test: current release `6381f0ccf08ae070d9146f3005e737226867278bf334a7a4b4b12e9542ebed95`
  and source tree at the base commit; both earlier reviewed performance
  optimizations remain in place.
- Genuine schema-33 format was **not** rebuilt and was **not** used for this
  spike. The spike uses INITEX primitives in the test process only.
- `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read, not edited.
- Test-only instrumentation is compiled out of production (`#[cfg(test)]`).
  Production behavior, `.lfmt` DTO/schema, ordinary `load_format`, goldens,
  oracles, preludes, and guards are unchanged.

## Result in one paragraph

A single narrow boundary is executable today: **stable end of a paragraph, in
positive vertical mode at level 0, with an empty contribution list, at most
the main input file open, and no PDF runtime output yet** (the page builder may
already hold the unshipped page). Capturing the live `State` through the
existing `FormatState` DTO, serialising/deserialising it, and restoring it
**in place without `load_format`'s scrub** reproduces the uninterrupted run
byte-for-byte for log, PDF and aux (484,391 captured bytes; 16,562-byte PDF;
hashes below). This is a **same-process / same-Vm-runtime** diagnostic, not
proof of independent fork or edit reuse. The contrasting between-pages probe
(after page 1 was shipped) **fails**: the State DTO restores the persistent PDF
object table but not object bodies/used flags/write log, while `PdfDocument`
keeps only references. The PDF differs (15,434 vs 15,101 bytes), so a page
boundary is not a safe initial checkpoint without a PDF output transaction.
Edit reuse is a separate, unimplemented dependency problem.

## 1. ONE narrow initial boundary

Name: `StableParagraphBeforeFirstShipout`.

Executable check location (spike): `crates/lrs-vm/src/snapshot.rs`,
`checkpoint_probe::step`, called at the top of `main_control` in
`crates/lrs-vm/src/dispatch.rs`, after the previous token was fully dispatched
and before `get_x_token`. The test arms it with the CsId of a `\relax` alias
placed exactly at the intended next-token boundary. The trigger only selects
the call site; the preconditions below are the actual contract.

Exact preconditions (all checked in the probe, fail closed):

- `mode == VMODE` (positive vertical mode; not inner vertical, horizontal or math)
- `nest.is_empty()`, `cur_list.mode == VMODE`
- vertical contribution list empty (`cur_list.head/tail == None`); the page
  builder itself may hold the unshipped page (`page_contents == BOX_THERE`,
  `page_head` present is allowed)
- `param_stack`, `pstack`, `cond.levels`, box spec/context, alignment state empty
- `scanner_status == NORMAL`, `align_state == 1_000_000`, no `\afterassignment`
- no live save-group boundary in the spike input (native test has none); a
  later article boundary must explicitly validate the captured save stack
- input stack: terminal + exactly the main file, top is a `File` level, no
  token-list level, no backed-up token, no pseudo file, no `\read` stream
- exactly one open input file record; Host `open_out`/`open_in` empty
- `output_active == false`, `insert_stack`/held insertions/page insert classes empty
- no marks (class 0 or e-TeX classes), no split marks
- `cur_list.clang == 0`; `cur_list.delim_ptr == None` (the latter is
  serde-skipped and would otherwise be silently lost)
- no transient Vm scanner state: primitive payload, reswitch, cancel_boundary,
  discretionary stack, eqno, scan_toks, leaders, PDF form/page traversal
- **no `PdfDocument` and empty PDF object runtime**
- Host output/input stream tables empty

Observed call context at the trigger:

```
mode=1 nest=0 input_levels=2 files=1 page_contents=2 page_head=true
total_pages=0 cur_list_head=false clang=0 cond_depth=0
```

`input_levels=2` is the normal terminal level under the main file; the probe
requires the bottom level to be the terminal and disallows any further file or
token-list level.

### Safe suspend/resume of the same source vs reuse after an edit

- **Same source, same process, same runtime (demonstrated):** the live `State`
  capture preserves eqtb/save stacks, macro token lists and their sharing,
  node handles, input cursors and the unshipped page; continuation executes
  real `get_next`/`expand`/dispatch and produces identical log/PDF/aux.
- **Same source, independent process (not demonstrated):** additional runtime
  contracts are missing: PDF document/object bodies, Host streams/log
  truncation, font/renderer caches, PDF imports. The structural DTO alone is
  not sufficient.
- **Reuse after an edit (not implemented):** requires a common-prefix/source
  identity and dependency rules. Any edit at or before the checkpoint must
  invalidate it; only an unchanged prefix with edits strictly after the
  checkpoint could be reusable. The checkpoint cannot decide whether the
  changed prefix affects eqtb/macros/fonts/page state without recorded
  dependency hashes. No text diff, parallelism or package accelerator is
  proposed as done here.

### Page-boundary inspection

After page 1 ships (`total_pages=1`, `page_contents=EMPTY`,
`cur_list_head=false`), the same State-only capture/restore was run:

```
baseline PDF 15,434 bytes; roundtrip PDF 15,101 bytes
first log difference = "Output written ... (2 pages, 15434 bytes)." vs
                       "... (2 pages, 15101 bytes)."
```

The log is otherwise identical, confirming token/input/page continuation still
works. The PDF loss is the concrete blocker: `ObjectStore::capture_table`
deliberately keeps only persistent typed definitions/ids and drops runtime
`body`, `used`, object-stream membership/buffers and `write_log`;
`PdfDocument` (a `Vm` field, never in `State`) holds only page/font references.
`load_format` then explicitly resets the whole PDF runtime; a checkpoint must
not.

## 2. Ownership / continuation-state table

Legend: **captured** = represented in `FormatState` (schema 33); **scrubbed**
= captured but ordinary `load_format` resets it; **runtime-only** = lives in
`Vm`/`Host` and is untouched by a State roundtrip; **missing** = not captured
and not reconstructible without a new contract.

| Subsystem / fields | Current capture | `load_format` | Runtime cloneability | Required checkpoint contract |
|---|---|---|---|---|
| `input_stack` / `InputState` (`state`, `index`, `start`, `loc`, `limit`, list, name, line, eof_seen) | captured; inline `backed_up_token` materialised as a one-token list | scrubbed to a fresh terminal input | structural cloneable; `TokenList` is `Rc` via `TokenRef`; file bytes are in `FileData` | restore exact positions; reject live backed-up token at boundary; independent restore reopens source and verifies hash |
| `buffer`, `first`, `files` (`lines`, `next`), `pseudo_files`, `read_open`, `in_open`, `open_parens`, `force_eof`, `name_in_progress` | captured | scrubbed/cleared | in-memory lines are cloneable; OS handles are not | no serialized OS handles; reopen from path+hash or ship bytes; `\read`/pseudo files excluded initially |
| `param_stack`, `pstack`, `cond` | captured | cleared | cloneable | must be empty at initial boundary; later fail closed or preserve |
| `eqtb` meanings, macros, save stack, levels | captured; token lists in owned table | not scrubbed; handlers rebuilt | structural data; macro alias identity is `TokenRef` sharing | preserve macro identity and save levels; no silent default meanings; save stack must match boundary |
| Token pool identities | one `Rc` per `TokenRef`; pointer-identity capture keeps aliases and distinct equal lists | n/a | yes | restore must not merge/split aliases; already covered by existing snapshot tests |
| `nodes` / `NodeArena` (slots, links, free list, box/mark/whatsit nodes) | captured by slot index | not scrubbed | structural; `NodeId` is slot index | stable `NodeId` across capture/restore; no renumbering; node-owned PDF object ids remain meaningful only with PDF contract |
| `nest`, `cur_list` | captured in memory | scrubbed | structural | require empty nest at boundary; `clang` is serde-skipped and recovered from nodes; `delim_ptr` is serde-skipped and **lost** — fail closed if live |
| align stack / preamble / `cur_align`, `cur_span`, `cur_loop`, `cur_head`, `cur_tail`, `align_state` | captured | `align_state` reset; alignment records are normally empty in a format | structural | require empty at initial boundary |
| fonts, `font_param_tables`, `font_char_aliases` | captured; explicit owner graph for shared `char_info`; `FontId` is vector index | metrics restored | structural | stable `FontId`; preserve char-info alias ownership; reject bad owner graph |
| `pdf_font_attrs`, `font_codes`, `font_expand`, `pdf_vf`, `pdf_font_cache` | not in `State` | reset by `load_format` | same-Vm only | independent restore must rebuild deterministically from font names/attrs and verify; no stale renderer cache reuse |
| hyphenation `HyphState` (patterns, trie, exceptions, `cur_lang`) | captured | restored | structural | INITEX-only operations remain out of ordinary resumes; no new schema |
| page builder (`page_*`, `best_*`, `page_ins`, `hold_*`, marks, `insert_stack`, split marks) | captured | scrubbed | structural | allowed unshipped page in initial boundary; marks/inserts excluded initially; no output routine active |
| `output_active`, output-routine tokens | flag captured; routine is eqtb | flag reset | structural/eqtb | require false; output transaction is not yet defined |
| Persistent PDF objects (`pdf_objects` table) | typed raw/form/image definitions, ident/defined/annot, counters | restored | structural | not sufficient alone: runtime bodies/used/write log/object-stream buffers are missing |
| PDF runtime `ObjectStore` bodies, `used`, `scheduled`, `os`, `dest_names`, `write_log`, stream buffers/config | **missing** | reset | not cloneable in DTO | must be checkpointed or spooled transactionally; page boundary currently unsafe |
| `PdfDocument` pages/fonts/page objects/config | **missing** (Vm field) | `pdf_doc = None` | runtime only | independent restore needs committed-page spool and resource/object remap; initial boundary requires `None` |
| `pdf_images` metadata / image bytes | metadata captured; bytes reopened from source | reopened; missing file = error | reopenable | record path+hash; no pixels/handles serialized; reject changed file |
| PDF imports `SourceCache` / lopdf documents / source-object identity maps | **missing**; load recreates from `UndumpImage` | reset/recreated | not serializable | independent restore reopens included PDFs and revalidates identity; not in initial slice |
| color, graphics (`pos`/`matrix`), marks/annotations/links, metadata, regex, savepos, transparent groups, form-active | **missing** (Vm runtime) | reset | same-Vm only | excluded by initial boundary (no PDF output); later must capture or rebuild |
| log/transcript (`log_name`, `log_opened`, selector, offsets, tally, term/file offsets) | names/counters captured | log/job names cleared, selectors reset | Host file handle is not | reopen log with explicit append/truncate transaction; spool terminal bytes; no silent new log |
| Host `open_out` / `open_in` streams, output side effects | **missing**; `read_open` is only state flags | tables not consulted by format load | OS handles not serializable | initial boundary requires empty; later use descriptor+committed-spool and truncation contract; reopen after restore |
| file cursors of the main input | `FileData.lines/next` + `InputState` positions captured | input scrubbed | in-memory cloneable | independent restore: reopen file, verify SHA-256 and position; no handle serialization |
| shell policy, `ini`, handlers, `Host.term` | not in `State` (correct) | launch policy kept; handlers rebuilt | process-owned | keep launch policy, rebuild handlers; never serialize function pointers |

Identity notes:

- `NodeId` is the arena slot index; capture keeps slots (including holes/free
  list), so node handles and links stay meaningful after restore.
- `FontId` is the `State::fonts` index. Restore keeps the vector order and
  rebuilds shared `char_info` from the explicit alias owner graph. Renderer
  caches keyed by `FontId` survive only in the same Vm; an independent restore
  must rebuild them, not reuse stale entries.
- `TokenList` identity is `Rc` pointer identity at capture time and one
  resolved `Rc` per `TokenRef` on restore. Equal contents with different
  identities stay different; shared macro bodies stay shared.
- PDF object IDs in `PdfWhatsit::RefObj/RefXform/RefXimage` survive as numbers,
  but their bodies/used flags do not. This is exactly why the page-boundary
  probe fails.

## 3. Executable continuation check

Test-only code (all `#[cfg(test)]`):

- `crates/lrs-vm/src/dispatch.rs`: one call at the top of `main_control`.
- `crates/lrs-vm/src/snapshot.rs`: `checkpoint_probe` (preconditions, State
  capture → bincode → restore, **no scrub**) and two focused tests.
- `crates/lrs-vm/src/pdf/object.rs`: test-only "runtime object store empty"
  predicate.

Native INITEX program (`spike.tex` in this directory):

1. sets `\hsize=180pt`, `\vsize=80pt`, loads `cmr10`;
2. defines `\later`, sets `\count255=4242`;
3. typesets text **before** the checkpoint (the unshipped page holds it);
4. dispatches `\checkpointhere` (`\relax` alias); probe fires;
5. after restore: boxes text, prints `\message{AFTER-CHECKPOINT: ...}` using
   the pre-checkpoint macro/register, opens/writes/closes `\jobname.aux`;
6. ships page 1 (pre-checkpoint text) through the output routine, then ships
   page 2 using the pre-checkpoint macro/register, then `\end`.

Command (own target, no retained target touched):

```sh
cd /home/philip/.t3/worktrees/latex-rs/t3-3f9a4582-2bb36ae01ac8f356
export PATH=$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/checkpoint-spike-target \
  TMPDIR=/var/tmp cargo test -p lrs-vm --lib \
  snapshot::tests::native_checkpoint_roundtrip_before_first_shipout \
  -- --nocapture --test-threads=1
```

Green result (`pre-first-shipout.log`):

```
checkpoint-probe: fired at mode=1 nest=0 input_levels=2 files=1
page_contents=2 page_head=true total_pages=0 cur_list_head=false clang=0
cond_depth=0 boundary; 484391 bytes captured/restored in place
checkpoint-spike PASS: 484391 bytes; log=828 pdf=16562 aux=25
test result: ok. 1 passed; 0 failed
```

Byte identity (baseline vs roundtrip):

```
0bc791a8fc3e1bcab8d809ad1b8288ad41038d8f3728922dc64103a7089b4981  baseline.log / roundtrip.log
13b247de1b9e8c9aa103a4dc201f07a55a715e193e90f90b2da06c55aebaec15  baseline.pdf / roundtrip.pdf
b4bc37c008f0d4690ffcb44c6c01207b216effb3f6d71ff69c493d307780922e  baseline.aux / roundtrip.aux
```

Contrast command/result (`page-boundary.log`):

```sh
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/checkpoint-spike-target \
  TMPDIR=/var/tmp cargo test -p lrs-vm --lib \
  snapshot::tests::page_boundary_state_roundtrip_loses_prior_pdf_objects \
  -- --nocapture --test-threads=1
```

```
checkpoint-probe: fired at ... total_pages=1 ...; 483747 bytes
checkpoint-spike LIMITED: page-boundary PDF differs (15434 vs 15101 bytes),
log_equal=false, first_log_diff=Output written ... 15434 ... vs ... 15101 ...
test result: ok. 1 passed
```

**Precise label:** the green result is a **single in-place State roundtrip
that preserves the existing Vm/Host runtime**. It is not an independent fork,
process restart, rollback, or edit reuse. A copied excerpt/substructure test
was not used as proof. The page-boundary test is a diagnostic of the missing
PDF output transaction, not a repaired capability.

## 4. Concrete minimal NEXT implementation slice (proposal only)

Slice name: `CheckpointV1StableParagraphBeforeFirstShipout` (internal,
crate-private; no CLI flag, no public API).

Owns:

- boundary kind + precondition report + exact preconditions above;
- structural State capture (reuse `FormatState` internally, or a wrapper with
  the same token/node identity guarantees) **without** `load_format` scrub;
- source identity: path, SHA-256 and the exact input cursor (line/byte and
  TeX input-stack positions); unread input bytes are either shipped in the
  checkpoint or reopened and hash-verified;
- log position and an output transaction record (append offset/truncate target);
- a declared empty-runtime assertion for `PdfDocument`, PDF object runtime and
  Host stream tables.

Restores/resets:

- restores all captured State fields verbatim (no default reconstruction);
- rebuilds `handlers` and process-owned runtime structures, but **does not**
  reset `PdfDocument`/object bodies;
- rejects, does not guess, when any field/identity is absent or mismatched;
- refuses all unsupported conditions listed above (PDF runtime, open streams,
  token-list input, backed-up token, `delim_ptr`, conditionals, alignments,
  marks/inserts, output active, pseudo/read files, changed source hash).

Unread input/output bytes:

- independent restore reopens the source, verifies the recorded SHA-256, and
  positions at the recorded cursor; if the file changed, fail closed;
- log is append-only from the recorded offset; on failed restore/continuation,
  truncate to the checkpoint offset; never silently start a new log;
- no `\openout`/`\openin` at the initial boundary; later streams need
  descriptor + committed spool + truncation/reopen contracts.

Edits (not implemented in this slice):

- require a common-prefix identity (source hash and token-level cursor) and a
  dependency record for eqtb/macros/fonts/page state touched by the prefix;
- any change at or before the checkpoint invalidates the checkpoint; only
  unchanged-prefix + strictly-after-checkpoint edits may be considered later;
- no text diff, parallel page breaking or package accelerator claim.

Red → green acceptance test (must be independent, not the spike's same-Vm
shortcut):

1. **RED (runtime gap):** a fresh Vm/process restore of a between-pages
   checkpoint using only the State DTO must be rejected or produce a
   documented PDF mismatch — proving the missing PDF transaction is visible,
   not hidden by same-Vm caches.
2. **RED (edit gap):** changing one byte before the checkpoint must be
   rejected by source-hash/dependency validation; no silent reuse.
3. **GREEN (independent continuation):** run the native source twice in
   separate Vm instances/processes: uninterrupted vs checkpoint+restore; the
   restored run must have byte-identical log, PDF and aux, with PDF object
   runtime empty at the boundary, Host stream tables empty, and no reuse of
   the baseline Vm.
4. **Fail-closed matrix:** one focused negative test per unsupported condition
   (PDF document present, object runtime non-empty, open output/input stream,
   `output_active`, backed-up token, live `delim_ptr`, conditional/param stack,
   alignment, marks/inserts, non-file input level, changed source hash).
5. **Identity checks:** shared vs equal-but-distinct macro lists, stable
   `NodeId` links, `FontId`/`char_info` aliases, and missing token refs are
   all preserved or rejected explicitly.

No speedup number is claimed: continuation latency was not measured, and the
spike is a correctness probe.

## Current capability / future plan / unknown

**Current:** same-Vm State serialise/restore is byte-faithful at the declared
pre-first-shipout stable-paragraph boundary for this native test; the format
DTO already preserves token/node/font/eqtb structural identity and unshipped
page state without scrub.

**Not current:** independent fork/restart, edit reuse, page-boundary resume,
open streams, PDF imports/annotations/object streams, font-cache rebuild,
article/LaTeX save-group boundary, and any CLI checkpoint feature.

**Unknown / needs measurement:** whether FormatState restore preserves all
alias identities across a genuinely fresh process; article document-group save
stack at the boundary; renderer cache rebuild fidelity; output spool/truncation
semantics; behavior with VF/graphics/imports. No estimate of speed gain should
be made until actual continuation is measured against a real document.

## Evidence files

- `pre-first-shipout.log`, `page-boundary.log` — focused command outputs.
- `baseline.*`, `roundtrip.*` — successful native artifacts (log/PDF/aux).
- `page-baseline.log`, `page-roundtrip.log`, `page-roundtrip.pdf` — limitation.
- `spike.tex` — exact native source.
- `test-hook.diff` — proof that source changes are test-only.
- `MANIFEST.sha256` — hashes of all files above and this report, excluding the
  manifest itself.
