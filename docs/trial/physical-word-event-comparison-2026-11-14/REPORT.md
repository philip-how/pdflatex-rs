# Physical-word Phase 0: first source/native event divergence (2026-11-14)

Status: **research / evidence only.** No production engine, harness, schema,
format, golden, normalizer, guard, source document or format was edited or
rebuilt. No new waiver is created. **14505 remains RED / NOT ACCEPTED**, **08149
remains NOVERDICT**, the **font-six deferral remains font-six only**, and the
current **108 checkpoint / 106 full-pass** state is unchanged. No acceptance,
parity or performance claim is made.

Question: can actual native operations drive a source-compatible low-memory
history, or which **first** source allocation/write is missing or different?
This report gives the observed first divergence and separates it from
source-proven but uninstrumented dependencies and from format-initial state.

## Start state, inputs, and bound

- First actual tool check: **2026-11-14T01:07:34Z** (Saturday, paid window open).
  Closed at **2026-11-14T01:22:00Z**, inside the 20–30 minute target and well
  before the 35-minute cap. No polling, subagent, review, PR, new worktree,
  main/trial/sibling push, corpus run, full-paper run, reference build, format
  rebuild or production edit was performed.
- The manager notes record the one-time pause
  `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` as enabled, bound to
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`, with
  `nextRunAt=2026-11-16T00:55:00.000Z`. That state was accepted from the notes;
  no scheduled-task tool was polled.
- Read first: `docs/trial/MANAGER-NOTES.md`,
  `docs/trial/physical-word-feasibility-2026-11-14/DESIGN-FEASIBILITY.md`
  including the manager qualifications, `docs/trial/FULL-PAPER-DESTINATION-MEASUREMENT-2026-11-14.md`,
  `docs/trial/FONT6-ADJACENCY-BOUNDARY.md`,
  `docs/trial/FONT6-REFERENCE-DEBUG-2026-11-13.md`, and
  `/var/tmp/nested-dest-audit-96d978c/AUDIT.md`. Their measurements and
  decisions were treated as complete and were not repeated.
- Checkout: `t3/compare-physical-word-events`, HEAD
  `71be5f3f50435791ebb1346071341528fb931707`, clean at start. Only this new
  `docs/trial/` directory was added.
- Reference: `/home/philip/.cache/latex-rs-font6-ref/bin/pdftex-pristine`
  SHA-256 `cc5563287a4715ac4fcf82a47be547d016da98ceab31474555922f64507c82cf`.
- Native: `/home/philip/.cache/latex-rs-build-tmp/middle-type1-union-target/debug/lrs-vm`
  SHA-256 `fbd86fda58bc5482a105cd8375dd6dc26a0926a5ca2a54fa46e5237620ca762c`.
- The retained genuine schema-33 format
  `etex-middle-delimiters-2026-11-13/pdflatex.lfmt`
  (`a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea`) was
  **not loaded**. Both engines were run with `-ini`, i.e. from their own INITEX
  initial state. This deliberately avoids format-restored memory, so a
  difference caused by format state cannot be mistaken for a document-run
  allocation mismatch.

## Paired input and method

`PHASE0.tex` is a minimal INITEX source with six `\message` markers and one
operation per segment:

```
\setbox0=\hbox{\hskip10pt plus2pt minus1pt}   % glue spec + glue node + box
\setbox1=\copy0                              % copied box + copied glue
\setbox0=\hbox{}                             % box replacement, frees old box
\setbox1=\hbox{\kern5pt}                     % normal kern + box, frees old copy
\pdfdest name{d} xyz\relax                   % destination whatsit
\shipout\box1
```

Both engines ran the identical input. Plain runs both exited 0 and wrote two
pages (`ref-run.log`, `native-run.log`). PDF byte equality was not a goal and
was not used; the two PDFs are not claimed equal.

Events were captured without a build:

- Reference: GDB on `zgetnode` and `zfreenode`, with a
  `gdb.FinishBreakpoint` to record the returned pointer `p` from `zgetnode`;
  each line records `s`, returned `p`, and the immediate caller. At free, the
  raw first-word byte `w0` identifies the object class. The six `\message`
  texts are the source markers; `zshowtokenlist` also fires for non-message
  diagnostics, so marker text, not stop count alone, was used.
- Native: GDB on `lrs_vm::nodes::NodeArena::alloc` and
  `lrs_vm::nodes::NodeArena::free_node`; each line records the Rust enum kind
  and immediate caller. `Vm::issue_message` marks the same six source messages.
  Node values are read with the binary's own debug info; `native-glue-value.log`
  shows the first native `Node::Glue` with its inline spec.
- Scripts: `ref-events.gdb`, `native-events.gdb`, `ref-dest.gdb`,
  `native-dest.gdb`, `native-glue-value.gdb`; logs are `*-events.log`,
  `*-dest.log`, `native-glue-value.log`. Reproduce with `run.sh`.

Native NodeIds are arena slots, not source addresses. No reference pointer was
expected to equal a NodeId; events were compared by kind, source size, order,
operation and source marker. Event counts alone were not treated as
equivalence; size, order, lifetime and the destination write were compared as
separate observables.

## Observed first divergence

### Segment START → BOX (first `\hskip`)

Reference source events (log order):

```
RGET s=4 p=1016 from=znewspec
RGET s=4 p=1012 from=znewglue
RGET s=9 p=1003 from=zhpack
```

Native events:

```
NALLOC kind=Glue from=lrs_vm::Vm::append_glue
NALLOC kind=BoxNode from=lrs_vm::Vm::hpack_with_ratio
```

**First missing source allocation: the four-word low-memory glue specification
from `new_spec`.** The source allocates the specification before the glue node;
the native event stream contains only one `Node::Glue` arena slot, whose
`GlueSpec` is already populated inline. GDB shows the native glue value with
`width: 655360, stretch: 131072, shrink: 65536` at allocation. There is no
native spec allocation event to log, route, or infer from the event order.

Source call path: `new_spec` (`pdftex.web:3708–3712`, `get_node(glue_spec_size)`
at 3710) → `new_glue` (`pdftex.web:3734`) → `hpack`
(`pdftex.web:20927`). Native path: `Vm::append_glue` constructs one
`Node::Glue { spec, subtype, leader }` and calls `NodeArena::alloc`
(`crates/lrs-vm/src/nodes.rs:2211–2242`).

The second source allocation in this segment is itself a four-word glue node,
not a two-word node: the retained reference build has SyncTeX enabled and
`pdftex-final.ch` changes `box_node_size` to `7+synctex_field_size` and the
affected medium nodes to `small_node_size+synctex_field_size`
(`pdftex-final.ch:1137–1161`). With `synctex_field_size=2`, the observed sizes
are glue node 4, box 9. The manager map's bare-WEB “box 7 / glue node 2 / spec 4”
does **not** describe this retained reference binary. Destination whatsits are
7 words as observed; the source `get_node(4)` for the glue node and
`get_node(9)` for the box are direct evidence, matching generated C
`znewglue`/`zhpack`. Unset/rule/noad sizes were not measured here; do not extend
this correction beyond the observed node classes.

### Segment BOX → COPY (`\copy`)

```
reference: RGET s=9 p=994 from=zcopynodelist
           RGET s=4 p=990 from=zcopynodelist
native:    NALLOC kind=Glue from=lrs_vm::nodes::NodeArena::copy_node_list
           NALLOC kind=BoxNode from=lrs_vm::nodes::NodeArena::copy_node_list
```

Source `copy_node_list` allocates the copied box first, then copies its glue
child, and allocates **no** specification because the specification reference
count is shared. Native copies the glue first and the box second, and the
inline `GlueSpec` value is copied into the new `Node::Glue` with no identity or
reference-count event.

This rules out a single one-to-one repair at the first segment: mapping each
native `Node::Glue` to “source spec then source glue node” matches the first
`\hskip` but over-allocates at this copy; mapping it to “source glue node only”
matches the copy but misses the first spec. The missing information is the
source sharing/refcount relation, not merely an absent callback.

### Segment COPY → FREE (`\setbox0=\hbox{}`)

```
reference: RGET  s=9 p=981 from=zhpack
           RFREE p=1012 s=4 w0=10 from=zflushnodelist   (glue node)
           RFREE p=1003 s=9 w0=0  from=zflushnodelist   (box)
native:    NALLOC kind=BoxNode from=lrs_vm::Vm::hpack_with_ratio
           NFREE id=1 from=lrs_vm::nodes::NodeArena::flush_node_list
           NFREE id=2 from=lrs_vm::nodes::NodeArena::flush_node_list
```

The spec at `p=1016` is **not** freed here in the source because the copied box
still holds a reference (refcount 2). Native also has no spec event; its inline
copy remains implicitly with the live box. This segment happens to match in
event count, but not in represented state.

### Segment FREE → KERN (`\setbox1=\hbox{\kern5pt}`)

```
reference: RGET  s=4 p=977 from=znewkern
           RGET  s=9 p=968 from=zhpack
           RFREE p=1016 s=4 w0=0  from=zflushnodelist   (spec, refcount reaches 0)
           RFREE p=990  s=4 w0=10 from=zflushnodelist   (old copied glue node)
           RFREE p=994  s=9 w0=0  from=zflushnodelist   (old copied box)
native:    NALLOC kind=Kern from=lrs_vm::Vm::dispatch
           NALLOC kind=BoxNode from=lrs_vm::Vm::hpack_with_ratio
           NFREE id=3 from=lrs_vm::nodes::NodeArena::flush_node_list
           NFREE id=4 from=lrs_vm::nodes::NodeArena::flush_node_list
```

**First missing source free event: the four-word spec at `p=1016` when its
reference count reaches zero.** The native stream frees only the glue node and
box. The native `GlueSpec` is dropped as part of the inline node value, with no
separately observable spec free.

### Segment KERN → DEST (`\pdfdest name{d} xyz`)

```
reference: RGET s=7 p=961 from=znewwhatsit
           raw p+1,p+2,p+3 = 0,0,0   (before any matrix use)
           p+5=1, p+6=13
native:    NALLOC kind=Dest from=lrs_vm::Vm::append_whatsit
           width=-1073741824 height=-1073741824 depth=-1073741824
```

The native destination is constructed with all three dimensions equal to
`NULL_FLAG` (`-0x4000_0000 = -1073741824`) for non-FITR XYZ. Source
`new_whatsit` allocates seven words and leaves `p+1..p+3` untouched; the XYZ
scanner writes only `p+5/p+6`, and only the FITR branch writes
`p+1..p+3` (`pdftex.web:35061–35135`, FITR stores at 35120–35124). In this INITEX
run the inherited source words happened to be `0/0/0`; that is this run's
initial-memory state, not a constant or a seed.

Native code confirms the write: `do_pdfdest` sets the three values to
`NULL_FLAG` for non-FITR (`crates/lrs-vm/src/pdfext.rs:1663–1669`) and
constructs `PdfWhatsit::Dest` with them (1690). At shipout, `dest_rect`
substitutes `(0,0,0)` for non-FITR before `set_rect_dimens`
(`crates/lrs-vm/src/pdf/shipout.rs:3653–3658`), so the native path never reads
the raw words.

**Destination-relevant write divergence:** source deliberately leaves the raw
dimension words untouched for XYZ; native overwrites them with `NULL_FLAG` at
node construction. Even if a future mapper reproduced the source allocation
events exactly, this write would still destroy the inherited words.

## Source-proven dependencies not directly measured here

These are established from code/WEB but were not exercised by `PHASE0.tex`:

- `GlueSpec` is `#[derive(Clone, Copy)]` (`crates/lrs-vm/src/eqtb.rs:600–607`)
  and is stored inline in `Node::Glue`, `glue_regs`, `mu_glue_regs`, glue
  parameters and other values. Register/parameter assignment copies by value;
  native has no spec identity or refcount even outside `NodeArena`.
- Source register/parameter glue uses `new_spec`/`add_glue_ref`/`delete_glue_ref`
  with the same shared low-memory pool (`pdftex.web:3708–3712`, 22229, 37802).
  A native history that only watches list-node allocation cannot see those
  events either.
- Format capture/restore stores typed live nodes and NodeIds, not source free
  blocks, rover, boundary words or free-block payload. A format-loaded run has
  a different **initial** raw memory state; this report does not measure that
  path and does not treat it as a document-run allocation mismatch.

## Effect of format-created initial memory

Both runs here are `-ini`; neither loads a format. The reference starts from
INITEX low memory (zeroed/initialized pool plus the free block and sentinel),
while native starts from an empty typed `NodeArena`. That initial-state
difference is real but is **not** counted as a document-run divergence. The
first divergence reported above is the first document operation, `\hskip`.
A format-loaded Phase 0b would need to compare source format-restored free
blocks/raw words with the native format separately; no such comparison was
made, and no format/schema change is proposed here.

## Verdict

**No, actual native operations as currently represented cannot drive a
source-compatible low-memory history.**

The first missing source allocation is the `new_spec` four-word glue
specification at the first `\hskip`; the first missing free is the same
specification when its shared reference count reaches zero. These are not
missing GDB breakpoints on `NodeArena`: the native representation has no
separate spec object or identity to observe. The copy segment shows why a
value-based patching rule cannot recover it: source shares one spec between
two glue nodes and allocates box-then-glue, while native copies the inline
spec and allocates glue-then-box. The destination construction adds an
independent write mismatch: native writes `NULL_FLAG` into the XYZ dimensions
that source leaves untouched.

A destination-only shadow fed from actual native events is therefore a
**no-go**: the raw destination words are inherited from a low-memory history
whose free-list/block layout includes the missing spec allocations, spec frees
and native copy ordering, and the destination node itself is initialized away
by native. A shadow seeded independently from source/format state is a
different, still-unproven route; this report does not authorize it.

## Smallest next engineering step (not approved by this report)

Bounded, test-only experiment in a scratch checkout, no format/schema/default
engine change:

1. Add a test-only `GlueSpec` creation/copy/drop observer plus the existing
   `NodeArena::alloc`/`free_node` observer, and run exactly `PHASE0.tex`.
2. Require the following source event vector before any shadow work:
   `spec(4) → glue(4) → box(9)`; copy `box(9) → glue(4)` with no spec;
   refcount-zero `spec(4)` before the freed glue/box; destination raw
   `p+1..p+3` unchanged by construction.
3. Success criterion: the observer reproduces that vector exactly and the
   destination words remain `0/0/0` for this pair. Then a shared spec model is
   viable and can be scoped further.
4. Failure criterion: any value-copy ambiguity (two equal specs vs one shared
   spec), any order mismatch, or the `NULL_FLAG` construction write remains.
   Stop and report that a shared `GlueSpecId`/reference-count (or equivalent
   shared glue-spec/allocation) representation is required before a parallel
   low-memory shadow.

Scope: one scratch checkout, test-only instrumentation, this single input, no
format rebuild, no schema version bump, no production defaults, no corpus run.
The observed copy/free evidence predicts the observer alone will fail step 4;
that failure is the precise evidence for the broader shared glue-spec
representation rather than an assumption of a full allocator rewrite.

## Evidence and immutability

- New path only: `docs/trial/physical-word-event-comparison-2026-11-14/`.
- `SHA256SUMS` is self-excluding and covers `REPORT.md`, `PHASE0.tex`,
  `run.sh`, the five GDB scripts and the seven logs in this directory.
- No production engine/harness/schema/format/golden/normalizer/guard/source
  document edit survives. No new waiver, no `14505RED`/`08149NOVERDICT`/
  font-six/108-checkpoint/106-full-pass change.
- No oracle raw-word or transcript seeding, no guessed sentinel, no constant
  derived from a coordinate. The only sentinel named is the native
  `NULL_FLAG` observed by GDB and the source `0/0/0` observed in this INITEX
  run; neither is used as a seed.
- No full-paper/corpus/full-suite/reference build rerun; no retention target
  overwritten.

Gate outcome unchanged: **14505 RED / NOT ACCEPTED**, **08149 NOVERDICT**,
font-six deferral only font-six.
