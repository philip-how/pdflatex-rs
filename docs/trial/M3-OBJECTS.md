# M3.7 native PDF raw objects, references and page resources

Status: substantial storage/render-lifecycle correction on
`t3/pdf-object-lifecycle-fix`.  Built by merging the reviewed candidate
`origin/t3/nativepdf-objects-resources` `0062e80` into the latest
`origin/tex-engine-trial` `46bb1b4` (base `e1f6505`).  Serialized schema
**22**.  This slice provides genuine `\pdfobj`, `\pdfrefobj`, `\pdflastobj`
and `\pdfretval`, typed persistent raw-object IDs/references, deferred
reference whatsits, and the `\pdfpageattr`/`\pdfpageresources`/
`\pdfpagesattr` hooks with source-exact timing.  It is not a
links/annotations/destinations, images, forms, metadata, object-stream or
DVI claim.

The schema-22 correction fixes three independent-review blockers from
`/tmp/review-m37/REVIEW.md` against source
`.spec/pdftex.web` SHA256
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
(cached `/tmp/opencode/pdftex2026.web` is a different file and was not used):

1. raw PDF dictionaries are byte sequences, not UTF-8 strings;
2. persistent raw-object definitions keep expanded token lists and
   control-sequence identities, rendering only at the source write point;
3. raw streams read the live `\pdfcompresslevel` at each write.

## Source contract

- `\pdfobj` and `\pdfrefobj` are pdfTeX `extension` primitives
  (`pdftex.web:33772-33773`, extension codes 9/10); `\pdflastobj` and
  `\pdfretval` are read-only `last_item` quantities (`:9821`, `:9828`).
- Accepted `\pdfobj` forms: plain data, `reserveobjnum`, `useobjnum <int>`,
  `stream`, `stream attr <general text>`, `file`, and
  `stream file`/`stream attr ... file`.  `direct` is not a `\pdfobj`
  keyword.  Unknown words are data or a scan error, never silently labelled
  supported.
- `scan_pdf_ext_toks` is `scan_toks(false, true)`: macros expand at
  definition time (`:34347-34360`).  The source stores the resulting
  `def_ref`; it does **not** call `tokens_to_string` there.  The port keeps
  the expanded `TokenList` (including `CsId` identities) in the persistent
  definition.
- `pdf_write_obj` (`:19451-19505`) renders `obj_obj_data` with
  `tokens_to_string` only when the object is written: immediate objects at
  `\immediate\pdfobj`, deferred objects at `<Write out pending raw objects>`
  during shipout.  `tokens_to_string` (`:15777`) is `show_token_list`, so
  the live `\escapechar` and printer settings determine the bytes.  The
  stream attributes are rendered at the same write point.  A `file` object's
  name is the rendered data string, and the file is opened/read then, not at
  definition.  The port reproduces that order and prints the raw name bytes
  in diagnostics.
- After rendering, the source `delete_toks` frees `obj_obj_data` and the
  stream attribute list; a later reference in a reloaded format then reads
  freed memory (the source can print `\CLOBBERED.` or crash).  The port keeps
  the real expanded tokens as its bounded recovery.  Rendered bodies remain
  runtime-only, so a dump never stores emitted bytes; it can only re-render
  the definition that was actually scanned.
- `\pdfrefobj <int>` validates the raw object list (`pdf_check_obj`); a
  missing raw object is the fatal `pdfTeX error (ext1): cannot find
  referenced object`.  It stores only the typed number in the whatsit.
- `\immediate\pdfobj ...` writes now (`pdf_begin_obj`/`pdf_write_obj`), and
  `\immediate\pdfobj reserveobjnum` is the source fatal
  `` `\pdfobj reserveobjnum' cannot be used with \immediate ``.
- An immediate object runs `check_pdfversion`/`ensure_pdf_open` first: it
  starts the PDF file and freezes major/minor/output/draft at that point,
  before the first page.  Page-level settings remain fixed at first shipout.

## Object numbers and source allocation points

`PdfObjectKind` is typed (`Raw`, `Page`, `Pages`, `Font`, `Other`) and the
store is central: object numbers are never font/node/TeX register numbers.
Allocation order matches the source:

1. `\pdfobj` before any page: 1, 2, ...; `\pdflastobj` is the last raw
   object.
2. First accepted page: resources, Page, content stream (in that order);
   then first-use font objects during traversal.
3. Page finalization: a Pages object when `total_pages mod 6 = 1`;
   referenced raw objects are written before the resources dictionary.
4. Document finalization: font definitions, upper Pages-tree objects,
   catalog (no Info object in this slice).

`\pdflastobj` observes the same implicit allocation points as pinned
pdfTeX; the seventh-page fixture pins `AFTER=25`.  `\pdfretval` starts at
zero, is set to `-1` only by invalid `useobjnum`, and is runtime-only.
Object streams are implemented in `M3-PDF-OBJECT-STREAMS.md`: nonzero
`\pdfobjcompresslevel` with PDF >= 1.5 writes genuine `/ObjStm` containers,
which consume object numbers, and an `/XRef` stream.  Level 0 keeps the
conventional xref path.

## Persistent table and runtime split

- `State.pdf_objects: ObjectStore` is the live object table.
- `RawObjectDef` holds `stream`, `attr: Option<TokenList>`, `file` and
  `data: TokenList`, matching `obj_obj_is_stream`, `obj_obj_stream_attr`,
  `obj_obj_is_file` and `obj_obj_data`.
- The format view is `PdfObjectTable`/`PdfPersistentSlot`/
  `FormatRawObjectDef`; its `attr`/`data` are typed `TokenRef`s into the
  same owned token table as macros, marks, literals and other whatsits.
  Sharing is preserved by `TokenCapture` and restored by one `Rc` per table
  entry, so control-sequence identities and token-list aliases survive
  dump/load.  No rendered byte string, `Rc` address or process pointer is
  serialized.
- `PdfObjectTable` also stores object kind, `pdf_obj_count` and
  `pdf_last_obj`, the parts of `obj_tab`/`pdf_mem` pdfTeX dumps
  (`:33236-33290`).  Runtime body bytes, written flags, page/font bodies and
  `pdf_retval` are deliberately rebuilt/dropped on load.
- Schema 22 replaces schema 21 because schema 21 stored rendered object byte
  strings; rendered bytes cannot be converted back into expanded token
  lists and `CsId` identities.  Every header `0..=21` is rejected with
  `has format version N, expected 22`.  The DTOs are exhaustive over all
  object kinds and raw forms.  A boxed reference, a reserved slot filled
  after load and the next allocation all survive; a unit test also pins
  shared token-list aliasing through capture/restore.

## Page resources and attributes

`pdftex.web` splices token strings directly as bytes:

- `@<Print additional resources@>` (`:18729-18745`) prints
  `pdf_page_resources` before generated font/ProcSet entries;
- the Page dictionary (`:19388-19405`) appends `pdf_page_attr` with
  `pdf_print_toks_ln`;
- the root Pages object (`:20199`) appends `pdf_pages_attr`.

The port builds these dictionaries with `Vec<u8>` appends.  It never runs
raw resource/attribute/object bytes through `String::from_utf8_lossy`, so
non-UTF-8 names, NUL/whitespace where the source prints them, and binary
object data are preserved.  `/Custom (^^ff)` page attributes,
`/Custom (^^fe)` root attributes and a `/GS^^ff` resource referenced by a
literal `/GS^^ff gs` therefore remain byte-identical and MuPDF paints the
same opacity/raster as pdfTeX.  `/MediaBox` detection and the raw page
dictionary override are still performed on the exact bytes.  Encoding
`/Differences` names are appended as bytes too.

- `\pdfpageattr` is read when the Page object is written (after traversal)
  and appended after the default MediaBox.  If its bytes contain
  `/MediaBox`, the default is omitted.  The token list is frozen
  unexpanded at assignment.
- `\pdfpageresources` is read when the resources dictionary is written and
  emitted first, before generated `/Font` and `/ProcSet` entries.
- `\pdfpagesattr` is read at document finalization and appended to the root
  Pages object.

## Raw stream compression

`pdf_begin_stream` (`:15574-15592`) reads the live `pdf_compress_level`
every time a stream is started.  The correction keeps page/font stream
configuration frozen at first shipout (the existing accepted behaviour) but
makes each raw-object stream use `\pdfcompresslevel` at its own write point:

- an immediate stream written while the level is 9 is Flate-encoded even if
  the level changes before the page;
- a deferred stream defined while the level is 9 but written after it
  returns to 0 is uncompressed;
- the first shipout still freezes the page content/font compression setting;
- `/Length` is the exact payload length and a repeated reference or leader
  replica still writes the object once.

The existing `\pdfcompresslevel` validation/clamping at PDF start and the
other frozen document settings are unchanged.

## Oracles and tests

`cargo test -p lrs-vm --test pdf_shipout` runs **93** tests; the library
suite and **307** trace gates are unchanged.  Committed pinned pdfTeX
1.40.29 fixtures under `crates/lrs-vm/tests/pdf/` and `tests/pdf/oracle/`:

- `m37-objects` — allocation/query forms, definition-time macro expansion,
  reserved/duplicate/invalid `useobjnum`, stream NUL data, stream attr,
  binary stream file, immediate object, exact object bytes.
- `m37-unused` — reserved and defined-unreferenced raw objects become free
  xref entries.
- `m37-resources` — real ExtGState object referenced by
  `\pdfpageresources` + `\pdfrefobj`, font resource, MediaBox/streams/
  144 dpi raster and font/CMap gates.
- `m37-pageattr`, `m37-pageattr-late`, `m37-pagesattr-late` — raw
  MediaBox/Rotate/CropBox override, per-page late attrs and late root
  pagesattr.
- `m37-object-leaders` — deep-copied `\pdfrefobj` whatsits in `\copy` and
  leader replicas write once.
- `m37-object-compressed` — compressed stream file with exact `/Length`
  and decompressed binary bytes.
- `m37-immediate-digits`, `m37-seven-pages` — source config/allocation
  points, including the seventh-page Pages allocation.
- `m37-byte-dicts` — non-UTF-8 ExtGState resource name plus literal,
  `^^ff` page attribute, `^^fe` root attribute, object data with FF and NUL
  bytes, CropBox/Rotate/MediaBox Page bytes and 144 dpi raster; object 1/2/3
  bytes are exact and Page/Pages bodies match after the existing `<<` line
  separator difference.
- `m37-deferred-tokens` — non-stream data, stream attr and `file` name all
  render after `\escapechar=-1` at write; objects are byte-identical to
  pdfTeX (`(relax )`, `(relax )`, file payload).
- `m37-live-compress` — immediate level-9 stream is Flate, deferred
  level-0-at-write stream is plain, page content stays frozen, duplicate
  reference writes once; payloads match pdfTeX.

Negative cases assert the source diagnostics and no PDF: immediate
`reserveobjnum`, invalid `\pdfrefobj`, referenced-but-unresolved raw object,
missing immediate/deferred object file, DVI-mode `\pdfobj`/`\pdfrefobj`, and
a minor-version change after an early immediate object.

The format tests dump object data/attr/file definitions, a reserved slot and
a boxed reference, reload schema 22, fill the reserved slot, define the next
object, and compare the loaded PDF and exact object bodies with the direct
run and the pinned pdfTeX `m37-deferred-tokens` oracle.  A separate unit test
verifies shared `TokenList` aliases collapse to one format entry and restore
as one `Rc`.

Generate oracles with `bash scripts/pdf-oracle.sh` (pinned pdfTeX only;
tests never invoke it) and verify with `python3 scripts/pdf-verify.py
ours.pdf oracle.pdf` plus `python3 scripts/pdf-fonts.py`.

A fresh schema-22 real `pdflatex.lfmt` was built with
`KEEP=1 LRS_VM=target/release/lrs-vm scripts/vm-latex-fmt.sh none` at
`/tmp/lrs-vm-latex-fmt.7TeHRs/ours/pdflatex.lfmt` (11,319,138 bytes).  Both
engines exited 0 (pdfTeX 4.7 s, lrs-vm 8.3 s); the normalized logs differ
only in the known dump filename/statistics/trailing-space block (1,439 vs
1,457 lines), not in loaded content.  The ignored
`actual_real_format_map_and_primitives` and
`real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime` tests
load it and verify the 5,617-entry map (5,404 Numeric, 213 RawHex, 953
`tfm:` keys) plus a fresh empty object table.  The ignored
`real_pdflatex_zref_savepos_article_matches_gates` run against that format
still matches the pinned two-pass zref PDF/aux and font/CMap gates
(14 resolved positions, stable pass 2).  Evidence:
`/tmp/opencode/m37fix/real-format*.log`, `real-zref.log`.

## Unsupported boundaries

- Object streams/`\pdfobjcompresslevel` parity; conventional xref only.
- `\pdfobj direct` is not a source keyword and is not implemented.
- Non-raw `useobjnum` slots: the source accidentally accepts some aux-0
  system objects; this typed port restricts user definitions to reserved raw
  slots.
- A referenced but unresolved reserved object is a visible fatal error
  instead of the source's freed-memory `\CLOBBERED.` sentinel.  Likewise, an
  object written before a format dump keeps its real expanded definition in
  this port; the source has freed the token list and a later reference is
  undefined (`\CLOBBERED.`/crash, confirmed with pinned pdfTeX).
- Links/destinations/annotations are documented in `M3-LINKS.md`; Info,
  catalog, names, trailer `/ID` and outlines in `M3-METADATA.md` (schema 24);
  reusable forms in `M3-FORMS.md` (schema 25) and native PNG/JPEG Image
  XObjects in `M3-IMAGES.md` (schema 26).  PDF page import, general
  `\special`, runtime map additions, DVI output and font subsetting remain
  later layers.
