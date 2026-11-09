# M3.7 native PDF raw objects, references and page resources

Status: implementation slice on `t3/nativepdf-objects-resources`, based on
reviewed `origin/tex-engine-trial` `e1f6505` (schema 20).  Serialized schema
**21**.  This slice adds genuine `\pdfobj`, `\pdfrefobj`, `\pdflastobj` and
`\pdfretval`, typed persistent raw-object IDs/references, deferred reference
whatsits, and the existing `\pdfpageattr`/`\pdfpageresources`/`\pdfpagesattr`
hooks with source-exact timing.  It is not a links/annotations/destinations,
images, forms, metadata, object-stream or DVI claim.

## Source contract

- `\pdfobj` and `\pdfrefobj` are pdfTeX `extension` primitives
  (`pdftex.web:33772-33773`, extension codes 9/10).  They are not expandable.
  `\pdflastobj` and `\pdfretval` are read-only `last_item` quantities
  (`:9821`, `:9828`, codes 7/14).  `\pdfobj` checks `\pdfoutput > 0`
  (`check_pdfoutput`, fatal in DVI mode); `\pdfrefobj` does too.
- `\pdfobj` forms actually accepted by the pinned source: plain data,
  `reserveobjnum`, `useobjnum <int>`, `stream`, `stream attr <general text>`,
  `file`, and `stream file`/`stream attr ... file`.  `direct` is **not** a
  `\pdfobj` keyword (it belongs to `\pdfliteral`); unknown words are data or a
  scan error, never silently labelled supported.
- Data and stream attributes use `scan_pdf_ext_toks` =
  `scan_toks(false, true)`: macros expand when the object is defined.
  `reserveobjnum` consumes an optional space and allocates without scanning
  data.  `useobjnum` validates the slot before scanning the data; an invalid
  number emits `pdfTeX warning (\pdfobj): invalid object number being ignored`,
  sets `\pdfretval=-1`, and allocates a fresh object number.
- `\pdfrefobj <int>` validates that the number is a raw object in the source
  `obj_type_obj` list (`pdf_check_obj`); otherwise it is the fatal
  `pdfTeX error (ext1): cannot find referenced object`.  It stores only the
  typed object number in the whatsit.  At shipout the number is appended to
  the page-local `pdf_obj_list`; repeated references and leader replicas are
  deduplicated by the writer's `is_obj_written` test.
- `\immediate\pdfobj ...` scans and writes the object immediately.
  `\immediate\pdfobj reserveobjnum` is the source fatal
  `` `\pdfobj reserveobjnum' cannot be used with \immediate ``.
  `\immediate\pdfrefobj` backs the token up and constructs the ordinary
  reference whatsit, as in `do_immediate`.
- An immediate object runs `check_pdfversion`/`ensure_pdf_open` first: it
  starts the PDF file and freezes major/minor/output/draft at that point,
  before the first page.  Page-level settings (decimal digits, magnification,
  compression) are still frozen at the first shipout, so a config change
  between an early immediate object and the first page follows the source
  initialization point.  The existing major/minor/output/draft guards remain.
- Raw object bodies follow `pdf_write_obj` (`:19451`): non-stream data is the
  rendered bytes plus a newline; `file` data is the raw file bytes (a newline
  is added only for a non-empty non-stream file whose last byte is not LF);
  stream objects use the attr bytes before `/Length`, configured Flate
  compression, the exact compressed `/Length`, and `endstream`.  Binary NUL is
  preserved.  A missing file prints `! NAME not found.` and is the fatal
  `pdfTeX error (ext5): cannot open file for embedding`.  The source's
  `<<NAME>>` file message goes to the log/terminal, not the PDF; this port
  matches that.
- Unwritten reserved objects and defined-but-never-referenced raw objects
  become conventional free xref entries (`is_obj_written` false), not in-use
  empty objects.  A **referenced** reserved object with no definition is
  rejected as the fatal `referenced object N was never defined`; the pinned
  source would emit its freed `\CLOBBERED.` sentinel, which this port
  deliberately does not reproduce.

## Object numbers and source allocation points

`PdfObjectKind` is typed (`Raw`, `Page`, `Pages`, `Font`, `Other`) and the
store is central: object numbers are never font/node/TeX register numbers.
The source allocation order is preserved so observable TeX IDs match:

1. `\pdfobj` before any page: 1, 2, ...; `\pdflastobj` is the last raw object.
2. First accepted page: resources object, Page object, content stream (in that
   order); then first-use font objects during traversal.
3. Page finalization: a Pages object is allocated when
   `total_pages mod 6 = 1` (`<Generate parent pages object>`); referenced raw
   objects are written before the resources dictionary.
4. Document finalization: font definitions, any upper Pages-tree objects,
   catalog (and no Info object in this slice).

`\pdflastobj` therefore observes the same implicit backend allocation point as
pinned pdfTeX.  `\pdfretval` starts at zero, is set to `-1` only by invalid
`useobjnum`, and is runtime-only.  Object streams are a documented deviation:
this slice always writes a conventional xref, so exact object numbers under
non-zero `\pdfobjcompresslevel` are not claimed; object fixtures set
`\pdfobjcompresslevel=0` for exact ID oracles.

## Persistent table and runtime split

- `State.pdf_objects: ObjectStore` is the live object table.
- `PdfObjectTable`/`PdfPersistentSlot`/`RawObjectDef` are the format view:
  object kind, raw definition bytes, `pdf_obj_count` and `pdf_last_obj`.
  pdfTeX dumps `obj_tab`, `pdf_mem`, `pdf_obj_count` and `pdf_last_obj`
  (`pdftex.web:33236-33290`), so this is source-persistent state, not a host
  cache.
- Format capture drops emitted bodies, written flags, page/font bodies,
  pending references and `pdf_retval`; format load rebuilds those runtime
  fields.  A reserved object survives as reserved, a defined object survives
  with its data, and the next object number continues after the restored
  table.  No fallback to a host cache exists.
- Schema 21 replaces the schema-20 layout.  Every 0..=20 header is rejected
  with `has format version N, expected 21`; the serialized DTOs are exhaustive
  over all object kinds and raw forms.  `\pdfrefobj` whatsits round-trip with
  their object number; a boxed reference stored in a format still writes the
  restored object after load.

## Page resources and attributes

- `\pdfpageattr` is read when the Page object is written (after traversal) and
  appended verbatim after the default MediaBox.  If its rendered bytes contain
  `/MediaBox`, the default MediaBox is omitted, so raw `/MediaBox`, `/Rotate`,
  `/CropBox` and other entries override as pinned pdfTeX does.  The token list
  is frozen unexpanded at assignment.
- `\pdfpageresources` is read when the resources dictionary is written and is
  emitted first, before generated `/Font` and `/ProcSet` entries.  Raw entries
  may reference a real `\pdfobj`; the object is written only when a
  `\pdfrefobj` on the page (or an immediate write) makes it in-use.
- `\pdfpagesattr` is read at document finalization and appended to the root
  Pages object, so assigning it after the first page affects the root rather
  than being ignored.  `\pdfpageattr` changes after one page apply only to
  later pages.
- Existing `PageResources`/ObjectStore conventional xref integration remains;
  no `/ID`, Info dictionary, object streams or metadata are added.

## Oracles and tests

Committed pinned pdfTeX 1.40.29 fixtures under
`crates/lrs-vm/tests/pdf/` and `tests/pdf/oracle/`:

- `m37-objects` — initial `\pdflastobj`/`\pdfretval`, definition-time macro
  expansion, `reserveobjnum`, valid/duplicate/invalid `useobjnum`, stream
  data with NUL, `stream attr`, `stream file` binary payload, immediate object,
  page/allocation IDs and exact object bytes.
- `m37-unused` — reserved and defined-unreferenced raw objects become free
  xref entries; page IDs remain source-exact.
- `m37-resources` — real ExtGState object referenced by
  `\pdfpageresources` + `\pdfrefobj` and applied with `\pdfliteral`, together
  with a real `/Font` resource; MediaBox/streams/144 dpi raster and font/CMap
  gates match.
- `m37-pageattr`, `m37-pageattr-late`, `m37-pagesattr-late` — raw
  MediaBox/Rotate/CropBox override, per-page late attrs, and late root
  pagesattr.
- `m37-object-leaders` — deep-copied `\pdfrefobj` whatsits in `\copy` and
  leader replicas write the object exactly once.
- `m37-object-compressed` — compressed stream file with exact `/Length` and
  decompressed binary bytes.
- `m37-immediate-digits` — an early immediate object freezes the PDF version
  but not page-level decimal digits; the first shipout uses the later
  `\pdfdecimaldigits=0`.
- `m37-seven-pages` — the seventh page allocates a new Pages object at the
  source point, so the following `\pdfobj` is object 25.

Negative cases assert the source diagnostics and no PDF: immediate
`reserveobjnum`, invalid `\pdfrefobj`, referenced-but-unresolved raw object,
missing immediate/deferred object file, DVI-mode `\pdfobj`/`\pdfrefobj`, and a
minor-version change after an early immediate object.  The format test dumps
object 1, a reserved slot and a boxed reference, reloads schema 21, fills the
slot, defines the next object and compares the loaded PDF with the direct run.

`cargo test -p lrs-vm --test pdf_shipout` runs **89** tests; the library suite
and the 307 trace gates are unchanged.  Generate oracles with
`bash scripts/pdf-oracle.sh` (pinned pdfTeX only; tests never invoke it) and
verify with `python3 scripts/pdf-verify.py ours.pdf oracle.pdf` plus
`python3 scripts/pdf-fonts.py`.

A fresh schema-21 real `pdflatex.lfmt` was built with
`KEEP=1 LRS_VM=... scripts/vm-latex-fmt.sh none` (both engines exit 0; the
known dump-statistics/filename block is still the only normalized diff).  The
ignored `real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime`
test loads it and verifies the 5,617-entry map (5,404 Numeric, 213 RawHex,
953 `tfm:` keys) plus a fresh empty object table; the ignored
`real_pdflatex_zref_savepos_article_matches_gates` run against that format
still matches the pinned two-pass zref PDF/aux and font/CMap gates.

## Unsupported boundaries

- Object streams/`\pdfobjcompresslevel` parity; conventional xref only.
- `\pdfobj direct` is not a source keyword and is not implemented.
- Non-raw `useobjnum` slots: the source accidentally accepts some aux-0 system
  objects; this typed port restricts user definitions to reserved raw slots.
- Referenced unresolved reserved objects are a visible fatal error instead of
  the source's freed-memory `\CLOBBERED.` sentinel.
- Info dictionary/`/ID`, links/destinations/annotations, images, forms,
  metadata/outlines, general `\special`, runtime map additions, DVI output and
  font subsetting remain later layers.
