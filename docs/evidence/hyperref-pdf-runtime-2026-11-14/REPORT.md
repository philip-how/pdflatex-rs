# Pre-first-shipout PDF runtime ownership spike (2026-11-14)

Status: **research/diagnostic only.**  No production profile, guard, schema,
format, API, format-file or normal-path change is proposed or committed.  The
committed tree restores `crates/` completely; only this evidence directory is
new.  This does **not** unlock hyperref, multi-output checkpoints or general
PDF transactions.

- First actual UTC: **2026-11-14T20:31:36Z** (Saturday, allowed).  Final
  evidence UTC is in `results.json`.
- Prepared checkout: branch `t3/hyperref-pdf-runtime-snapshot` at `dab571c5`,
  engine `a3323011`, reviewed source `503ffba2` / tested `9585e9cb`.
  `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read and not
  modified.
- Hard stop supplied by the manager: pause
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound to
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, next run `2026-11-16T00:55:00Z`.
  It was not independently polled here and applies.
- Budget used: one own target `/var/tmp/hyperref-pdf-probe-target` with
  `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=1`, `TMPDIR=/var/tmp`; no retained
  target/format/evidence tree was written or cleaned.  No full suite, full
  108, reference run, format build, performance run or package matrix.

Retained read-only inputs, unchanged:

| input | bytes | SHA-256 |
|---|---:|---|
| genuine format `etex-middle-delimiters-2026-11-13/pdflatex.lfmt` | 11,326,570 | `a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea` |
| V7 row-3 fixture `fixtures/row3-hyperref.tex` | 322 | see V7 `MANIFEST.sha256` |

## 1. Measured genuine hyperref boundary (current code)

The existing row-3 fixture was run once, unmodified, with the retained format
and a test-only natural-boundary observer.  The observed shape is identical to
the V7 report:

```
mode=1 nest=0 cur_list empty input_levels=2 files=29 in_open=1 active_file=2 line=7
page(contents=2,head=Some(NodeId(5)),total=2877211,total_pages=0,output_active=false)
host open_out_ids=[1,3]  aux/out both created_new, disk length 0
raw_io[34] pdffilesize article.out Missing (External, NotAux)
raw_io[35] pdfmdfivesum file article.out Missing (External, NotAux)
pdf doc: article.pdf output_mode=1 decimal_digits=3 compress=9 objcompress=2
         major=1 minor=7 mag=1000 digits_frozen=false page_settings_frozen=false
         pages=0 pages_objects=0 fonts=0
objects slots=4 active_stream=(object 3; members [1]) completed=[] write_log=[]
slot[0] Other used=true body=31B:a2f60c12b9b0031e os=(3,index0,debug=false)
slot[1] Page ident=num:1 defined=false used=false body=- os=None
slot[2] Other (active ObjStm container 3) unused
slot[3] Other (reserved StartLink object 4) unused
meta catalog len=21 sha=bfd097aa... catalog_openaction=Some(1)
     info/names/trailer/trailer_id/outlines/first/last/parent all absent
scalars last_link=4 warn_pagebox=true image_config=(1,7,1000,2200,true,false,false)
        every other scalar default
stores color/graphics/regex/marks/font-cache/font-attrs/font-codes/expand/VF
       pristine; images/imports/traversal empty
pdf_whatsits: node4 Dest, node8 Dest, node98 StartLink(object 4,
       dims=(-1073741824,-1073741824,-1073741824), geometry exact),
       node121 EndLink
disk: no article.pdf; article.aux and article.out exist at length 0
loaded_validation = REJECT UnsupportedBoundary([
  RawFile("pre-capture pdffilesize observation for \"article.out\" ..."),
  RawFile("pre-capture pdfmdfivesum file observation for \"article.out\" ..."),
  Page("PDF document runtime already exists"),
  Pdf("PDF object runtime is not empty"),
  Pdf("PDF color/graphics/regex/mark/metadata runtime is not at its initial value"),
  Pdf("a PDF runtime scalar is not at its initial value")])
```

So the current profile refusal is unchanged: two `.out` receipt reasons, the
document/object runtime, the metadata group and the scalar group.  No PDF file
or prefix exists at the boundary; the only disk effects are the two zero-length
`\openout` files.  The page-list link/dest whatsits are in `State`; they have
no separate PDF runtime owner.  `StartLink` geometry still equals its scan-time
dimensions, so the serde-skipped field is reconstructible here.

### Producer -> Rust owner -> DTO/runtime omission -> reconstruction invariant

| measured producer | live Rust owner | omitted by `FormatState.pdf_objects` / capsule State | invariant required for exact reconstruction |
|---|---|---|---|
| `\pdfcatalog{...}` | `PdfMetadata.catalog_toks: Option<TokenList>` in `Vm` | whole metadata owner is outside `State` | same expanded token sequence and control-sequence identities; observed `len=21 sha=bfd097aa...` (row 3), `len=17 sha=c23706a4...` (generic) |
| `\pdfcatalog ... openaction user{...}` | `PdfMetadata.catalog_openaction: Option<PdfObjId>` | outside `State` | same object id (1 in both fixtures) |
| action object write (`write_action_object`) | `ObjectStore` slot 1 kind `Other`, `used=true`, `body` 31 B (row 3) / 56 B (generic), `os=(container,index=0,debug=false)` | body, `used`, `os`, container, member order, stream config are runtime-only; `capture_table` keeps only kind/raw/form/ximage/ident/defined/annot | exact body bytes, same object number, same container id, same zero-based index and debug-prefix flag, same active-member order |
| `pdf_begin_obj`/object stream | active `ObjStreamBuild { object, members }`; container reserved as `Other`; `write_log=[]` until flush | `active_stream`, config and container runtime not serialized | same container id/member order; no accidental flush/reallocation |
| `start_pdf_output` | `Vm.pdf_doc: Option<PdfDocument>` shell, no pages/fonts; `digits_frozen=false`, `page_settings_frozen=false`; output name/config | `pdf_doc` absent from the whole DTO | same output name, output mode, digits, compression, object compression, version, mag and both freeze flags |
| `check_pdfversion` image freeze | `Vm.pdf_image_config: Option<ImageConfig>` | absent from the DTO | same 7 fields: major/minor/gamma/image_gamma/hicolor/apply_gamma/copy_fonts |
| `\pdfstartlink` | `ObjectStore` reserved `Other` slot + `StartLink` whatsit; `Vm.pdf_last_link` | node is in `State`; `pdf_last_link` is a runtime C-global absent from the DTO; `StartLink.geometry` is serde-skipped | same object id, width/height/depth, attr/action token identities, geometry equal to dimensions, and same `last_link` |
| `\pdfdest` | `Dest` whatsit only | none: id/type/zoom/dimensions are all in `State` | exact `FormatState` roundtrip; no extra runtime owner |
| first paragraph / page list | `State` node arena and page builder | none in this slice | complete `FormatState` roundtrip |
| `article.out` utilities | raw-file receipt ledger (Vm) and Host stream | outside `State` | **separate required Host slice**; not solved here |

The generic fixture was chosen from these measured calls, not from package,
font or name matching: it calls `\pdfcatalog ... openaction user{...}` and
`\pdfstartlink ... user{...}` plus ordinary text.  It carries one ordinary
main aux, no `.out`, no `Dest`, no page slot and no hyperref.

## 2. Smallest accepted subset and its native output

`fixtures/row5-primitives.tex` (432 B) is the generic primitive fixture.  It
adds only a two-line active-character marker after the first paragraph; the
marker is `\relax` and contributes no typeset material.

Measured at its natural marker boundary:

```
mode=1 nest=0 cur_list empty input_levels=2 in_open=1 line=6
page_contents=2 page_total=1441792 total_pages=0
host open_out_ids=[1] article.aux created_new disk_len=0
pdf doc=article.pdf config(1,3,9,2,1,7,1000) digits_frozen=false page_settings_frozen=false
    pages=0 pages_objects=0 fonts=0
objects slots=3 active_stream=(2,[1]) completed=[] write_log=[]
slot[0] Other used body=56B os=(2,0,false)
slot[1] Other container 2 unused
slot[2] Other reserved StartLink object 3 unused
meta catalog len=17 sha=c23706a4... openaction=Some(1)
scalars last_link=3 image_config=(1,7,1000,2200,true,false,false) rest default
stores all pristine; images/imports/traversal empty
pdf_whatsits: node19 StartLink(object 3, geometry exact), node29 EndLink
disk: no article.pdf; only article.aux length 0
loaded_validation = REJECT UnsupportedBoundary([
  Page("PDF document runtime already exists"),
  Pdf("PDF object runtime is not empty"),
  Pdf("PDF color/graphics/regex/mark/metadata runtime is not at its initial value"),
  Pdf("a PDF runtime scalar is not at its initial value")])
runtime_subset = ACCEPT doc=true slots=3 active=(2,[1]) catalog=Some(0)
                 openaction=Some(1) last_link=3 image_config=true
```

The marker copy compiled natively to a 1-page / 16,820 B PDF, 32 B aux and
2,493 B log; it is a retained diagnostic fixture, not a new support claim.

## 3. Serialized State + live PDF runtime roundtrip

One combined test-only snapshot was serialized at the boundary:
`bincode(FormatState + PdfRuntimeSnapshot)` = **8,096,463 B**, SHA-256
`09b17b386875638f1c5b2bd675dee671718ac5866a6bd8f4016cef18b8f552eb`.
`FormatState` carries the complete interpreter state including the page list
and pending `StartLink`/`EndLink`; `PdfRuntimeSnapshot` carries the document
shell, full object runtime, catalog token table, openaction, `last_link` and
image config.  Both the full and State-only runs used exactly those bytes.

After writing the bytes, all live PDF owners were reset (`pdf_doc=None`,
metadata default, `last_link=0`, image config `None`, all other scalars
default), the State was rebuilt by `FormatState::restore`, and the PDF runtime
was either applied from the decode (`apply_runtime=true`) or deliberately not
applied (`apply_runtime=false`).  Continuation used the same `Host` and the
same `Vm`; this is **not** an independent-process or fresh-Vm resume.

| run | log | PDF | aux |
|---|---|---|---|
| uninterrupted native | 2,493 B `576ffb2b72d8e2ac720fb9609d514f0361dcab141b5b25ad18b9ead54e3b3c32` | 16,820 B `f6853f0b885b89b3f50287089fd7f42d4f6a3ee5c448243b52a82a8624e9a08b` | 32 B `fbabe80c887f95a1ede6847f22dd91b380bda9d17ae8bfaa72e1741b16aa41e9` |
| full roundtrip (`apply_runtime=true`) | identical | identical | identical |
| State-only (`apply_runtime=false`) | **differs** `381c2023...` (only `Output written ... 16820` → `16797`) | **differs** `6c6c70f8...` | identical |

The State-only restored values are measured in `raw/generic/state-only.stderr.txt`:
`doc=false objects slots=3 active=None meta_catalog=None openaction=None
last_link=0 image_config=None`.  Its PDF is not just a byte difference:

- native: `/Size 16`, `/Root 13`; one `/ObjStm` with `N=9`, first member is the
  56-byte raw action body; catalog contains `/PageMode/UseNone` and
  `/OpenAction 1 0 R`; the link annotation is object 3.
- State-only: `/Size 18`, `/Root 15`; `/ObjStm` has `N=8`; the action body is
  gone, the catalog contains only `/Pages 10 0 R`, and the link annotation is
  reallocated as object 8.

This is the useful red control: the State alone silently loses the
pre-written action object and both catalog fields, and the finalizer still
writes a plausible PDF.  The full runtime snapshot restores them and matches
the uninterrupted run exactly.

One measured environment requirement: the first decode attempt aborted with
`thread ... has overflowed its stack` on the default test-thread stack.  With
`RUST_MIN_STACK=67108864` (64 MiB) the same 8,096,463 B snapshot decodes and
restores.  This is a test-harness stack limit, not a missing runtime owner; no
production claim follows.

### First blocker if reconstruction had failed

Reconstruction was not blocked.  The first actual failure observed was the
default test-thread stack overflow above, fixed only by the harness stack
setting.  No original V9 validation code or bug was imported; this probe has
its own DTO and its own refusals, and it never calls the V9 capture/validate
path.

## 4. What remains separate (explicitly not solved)

- Hyperref's second `.out` Host stream and its `\openout`/receipt ownership.
- The main-aux existing-input/new-output baseline (V8) and the second `.out`
  existing-input analogue.
- Event-time raw receipts for `.out` (the two measured `Missing` observations)
  and their capture-time revalidation.
- Path aliases, append position, output-prefix rollback and multi-output
  ownership.
- Any after-shipout, partial-PDF, filesystem-transaction, cross-process or
  fresh-Host resume.

Handling these in-memory PDF objects does not unlock hyperref.  The current
guards must keep refusing the row-3 shape until those Host slices and a
reviewed private profile exist.

## 5. Smallest runnable NEXT private implementation contract

Implement (in a new private frame, not schema 33 and not a public API) a
pre-first-shipout PDF-shell owner with exactly this shape:

1. **Capture DTO**: `PdfShellRuntime { doc: Option<PdfDocumentSnapshot>,
   objects: PdfObjectRuntimeTable, catalog: Option<TokenRef>,
   openaction: Option<PdfObjId>, last_link: i32,
   image_config: Option<ImageConfigSnapshot> }`, with its own owned token
   table and typed refusals for every field outside `PREDECLARED-SHAPE.md`.
2. **Restore order**: restore `FormatState` first (persistent object slots,
   page list, pending whatsits), then apply the object runtime.  Reject any
   slot-count mismatch, kind mismatch, non-default page runtime, missing
   action body, container/index/order mismatch, unknown token ref, or
   `StartLink`/`Annot` geometry not equal to its dimensions.
3. **Pre-publish validation**: recompute a canonical runtime digest (object
   kinds/ids/bodies/used/os/container/member order; catalog token bytes;
   openaction; last_link; image config; both freeze flags) and compare it to
   the captured digest before publishing state or continuing.
4. **Continuation proof**: live-fixture native vs full roundtrip byte-equal
   log/PDF/aux, and the existing State-only red control preserved.
5. **Keep Host separate**: one ordinary main aux only; `.out`, existing-input
   baseline, event-time receipts, aliases, append and rollback remain a
   separate required slice.  Do not relax the current `check_loaded_runtime`
   or `capture_aux` checks and do not claim a PDF or filesystem transaction.

No production source, guard, schema, format or API change is part of this
research.  No self-GO.

## Manager evidence qualification (2026-11-14)

The manager verified all 24 manifest entries from a fresh archive of `10e30dc6`,
read actual complete native/full/State-only log/PDF/aux bytes, and verified both
8,096,463-byte snapshots equal with the reported digest. Native/full equality
and the State-only loss are confirmed. The actual log size is 2,493 bytes.

The generic fixture's `openaction user{...}` passes annotation-style fields
without an outer action dictionary. `write_action` emits user bytes verbatim;
MuPDF reads native object 1 as the name `/Subtype`, not a dictionary. Its link
annotation uses the appropriate inline fields, but the startup action is not a
valid action dictionary. Thus these raw bytes prove runtime transfer and the
State-only loss, **not a functioning OpenAction**. The next restart proof must
use a valid dictionary (for example `user{<< /S /URI /URI (...) >>}` for
OpenAction), inspect the actual dictionary/link structure, and preserve the
original fixture/results as historical evidence. No native/reference engine
change or source acceptance claim is implied by this qualification.

The diagnostic runtime apply helper checks slot count, not the complete object
graph/membership/token invariant required by a production private profile. It
is a spike, not an approved implementation to promote verbatim.
