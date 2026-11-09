# M3.8 native PDF destinations, links and annotations

Status: implemented on `t3/pdf-dest-links-annotations` from reviewed
`origin/tex-engine-trial` `ee07121`, then corrected on
`t3/link-geometry-name-tree-correction` after the M3.8 focused review.
Serialized schema **23** (unchanged; the correction adds runtime node words
only).  This slice
adds genuine `\pdfdest`, `\pdfannot`, `\pdfstartlink`, `\pdfendlink`,
`\pdflastannot` and `\pdflastlink`, page `/Annots`, destination objects,
sorted destination name trees and catalog `/Names`, with source action
records and source rectangle geometry.  It is not a metadata/outline,
form, image, object-stream or full-hyperref claim.

Source references are to the reviewed `.spec/pdftex.web` SHA256
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
and the pinned C `utils.c`; the cached `pdftex2026.web` is a different file
and was not used.  Live oracles are pdfTeX 3.141592653-2.6-1.40.29.

## Primitives and scanning

- Extension codes are source-exact: `\pdfannot` 15, `\pdfstartlink` 16,
  `\pdfendlink` 17, `\pdfdest` 19 (`pdftex.web:33778-33782`,
  `:33851-33859`).  `\pdflastannot`/`\pdflastlink` are `last_item`
  quantities 11/19 (`:9825`, `:9833`).
- `\pdfdest` accepts `num`/`name`, `xyz [zoom n]` and the
  `fit`/`fith`/`fitv`/`fitb`/`fitbh`/`fitbv`/`fitr` variants.  `fitr`
  scans the source `<rule spec>`; absent `width`/`height`/`depth` are
  running dimensions.  The destination object is **not** allocated while
  scanning: the source uses `find_obj` only for its duplicate check
  (`:35061-35135`), and `do_dest` calls `get_obj` at shipout (`:36704`).
- `\pdfannot` supports plain data, `reserveobjnum` and `useobjnum <int>`.
  `useobjnum` requires an existing object that no earlier annotation has
  claimed (`obj_annot_ptr(k) = 0`, `:34903-34922`); `\pdfannot` inside
  leaders is skipped at shipout (`:36464-36476`).
- `\pdfstartlink`/`\pdfendlink` are horizontal-mode primitives; vertical
  mode is the source fatal `pdf_error` (`:34924-34945`).  `StartLink`
  stores the rule dimensions, optional expanded `attr` tokens and an action.
- Actions parse `user`, `goto`, optional `file`, `page`/`name`/`num`
  identifiers and `newwindow`/`nonewwindow` with the source ordering and
  validation (`:34774-34868`).  `thread` actions are a visible first-slice
  fatal boundary: article-thread/bead construction and the `/Threads`
  catalog are later.
- Every token-bearing field uses `scan_pdf_ext_toks` (`scan_toks(false,
  true)`): macros expand at box construction, while annotation dictionaries,
  attribute dictionaries, file/page names and user action payloads call
  `tokens_to_string` only when the mark object is written at shipout.
  Destination names are rendered by `get_obj` at shipout; the scan-time
  duplicate probe renders them only for lookup.  Raw bytes never pass
  through UTF-8.

## Destinations, name tree and missing references

- `do_dest` gets a typed `PdfObjectKind::Dest` slot keyed by numeric id or
  exact name bytes (`PdfObjIdentifier`).  A second destination at shipout
  with the same identifier is ignored with
  `pdfTeX warning (ext4): destination with the same identifier ...`
  (`warn_dest_dup`, `:35036-35053`); `\pdfsuppresswarningdupdest` suppresses
  it.  A duplicate already defined on an earlier page is dropped at scan
  time, exactly where the source checks `find_obj`.
- A local `goto name{...}` action calls `get_obj` even though it emits a
  string destination (`:36390-36402`), so it creates a name-tree entry that
  a later `\pdfdest name` can define.  A `goto num` for a never-defined
  destination creates the object; document finalization replaces it with
  `[first-page 0 R /Fit]` and warns
  `... has been referenced but does not exist, replaced by a fixed one`
  (`pdf_fix_dest`, `:20013-20058`).
- Forward `goto page N` references create a Page slot through
  `get_obj(obj_type_page, N, false)`; if page `N` is never shipped the
  source warns `Page N has been referenced but does not exist!` and leaves
  that object free.  The next `\shipout` reuses the pre-created slot.
- Named destinations are collected in the runtime `dest_names` list when
  `get_obj(..., byname)` first creates the object.  The list is not dumped
  by pdfTeX.  Document finalization sorts the rendered spellings with
  `str_less_str` (`:19854-19920`) and emits six-name leaves, six-child
  internal levels, `/Limits`, the `/Dests` dictionary and catalog `/Names`
  (`:20213-20303`, `:20308-20317`).  A single leaf is the root, matching
  the source; named objects emitted after shipout use `/D [...]`, numeric
  destinations are array objects.
- `str_less_str` decodes PDF literal-string escapes before comparing
  bytes: up to three octal digits (the third only while the first two are
  below 32), `\b`, `\f`, `\n`, `\r`, `\t`, and any other escaped character
  as itself, including `\\`, `\(` and `\)`.  Bytes are unsigned 8-bit
  values; NUL is an ordinary byte, not a terminator.  The raw spelling is
  retained for output and identifier equality, so `\pdfescapestring`
  output such as `\377` sorts as byte 255, not as a backslash.
  Equal decoded spellings follow the source midpoint-pivot quicksort swaps,
  including ties; neither stable sorting nor an arbitrary unstable sort is
  equivalent. Raw spellings are never used as an invented tie-break.
  `/Limits` and leaf boundaries follow this decoded order across fanout.

## Links, annotations and geometry

- Page mark lists (`pdf_annot_list`, `pdf_link_list`, `pdf_dest_list`) are
  runtime page state reset at accepted page start (`:19207-19211`).  Page
  `/Annots` lists every general annotation first and links second
  (`:19423-19433`).
- `\pdfannot` dictionaries contain `/Type /Annot`, the rendered raw data,
  then `/Rect` (`:19592-19604`).  Inside leaders the node is ignored; no
  annotation object is scheduled, matching the source.
- Link dictionaries contain `/Type /Annot`, `/Subtype /Link` unless the
  action is a raw `user` action, optional `attr` bytes, `/Rect`, and the
  action (`:19605-19624`).  Action output preserves the source
  `/F`/`/NewWindow` handling, local `GoTo` destinations, `GoToR` page/name
  forms and raw user dictionaries.
- `set_rect_dimens` (`:36434-36462`) ports running `width`/`height`/`depth`
  from the enclosing h/vbox, exact `\pdflinkmargin`/`\pdfdestmargin`
  application, and the source order “matrix transform first, margin second.”
  XYZ/FitH/FitV transformations use `matrixtransformrect`; `\pdfendlink`
  uses `matrixrecalculate(cur_h + margin)` for running-width links exactly
  as `:36550-36557`.  The reviewed `GraphicsState` matrix stack supplies the
  CTM; no transform is ignored or applied twice.
- The whatsit words are source `mem[p+1..p+4]`: words 1..3 are
  width/height/depth before the first `set_rect_dimens`, and all four are
  the rectangle afterwards (`:16540-16552`).  `do_link` snapshots the node
  in `push_link_level`, then `set_rect_dimens` rewrites the original node
  words, records that same node in `obj_annot_ptr` and appends the object
  to the page list (`:36522-36537`).  A later visit of the physical node
  (leader replica) reads the previous rectangle as its dimensions and
  rewrites it again.  Page mark writing reads the final shared node
  (`:19605-19623`), so every replica's dictionary carries the same final
  `/Rect`.
- The port stores those four words as runtime `PdfMarkGeometry` on the
  whatsit node and page/annotation entries carry the node identity, not an
  independent rectangle snapshot.  This is ordinary node-field mutation,
  not a leader special case: `\copy` clones the current words, direct
  shipping mutates the original, and nested leaders recurse normally.
- A running link gets one annotation segment at every hbox entry at its
  start nesting level (`:18790-18797`).  `append_link` copies the
  push-time `link_node`, runs `set_rect_dimens` on that standalone copy and
  records a new object; `\pdfendlink` updates only the last segment's right
  edge.  The link stack is **not** reset at page boundaries, so running
  links span lines and pages.  `\pdfendlink` underflow is the source fatal
  `pdf_link_stack empty, \pdfendlink used without \pdfstartlink?`; a
  nesting-level mismatch warns; eleven nested links hit the source
  capacity (`pdf link stack size=10`).
- Object scheduling follows `obj_offset`: the first use keeps the scanned
  object number, later visits allocate fresh ones (`do_annot`/`do_link`,
  `set_obj_scheduled`) and store the new number back in the node.
  Leader replicas therefore create one link object per replica while all
  those objects resolve the same final node rectangle.

## Object table, format and lifetime

- `PdfObjectKind` now includes `Dest` and `Thread`; `PdfObjIdentifier` is
  `Num(i32)` or exact `Name(Vec<u8>)`.  Slots persist identifier, the
  `defined` flag (`obj_aux`) and `annot` flag (`obj_annot_ptr`).  Runtime
  page/mark lists, the running-link stack, rendered bodies and `scheduled`
  status are not serialized; undump marks every loaded slot scheduled,
  matching `obj_offset := -1` (`pdftex.web:33275-33280`).
- Schema **23** adds `Annot`, `StartLink`, `EndLink`, `Dest` and action
  DTOs to `PdfWhatsit`/`FormatPdfWhatsit`, with `TokenRef` interning for
  every expanded token list.  Headers `0..=22` are rejected with
  `has format version N, expected 23`.  `PdfObjectTable` gains the
  persistent identifier/`defined`/`annot` fields; the runtime
  `dest_names` list deliberately starts empty after load.
- Source formats **do dump node memory**. The unchanged schema-23 DTO stores
  scanned dimensions and reconstructs live words. For ordinary dumps in this
  supported slice, shipout consumes and flushes mutated trees; shipping a copy
  mutates only the consumed deep copy. Surviving registered boxes retain scanned
  dimensions. This bounded compatibility argument excludes future forms and
  arbitrary internal snapshots; the synthetic DTO test alone is not proof.
- `\pdflastannot` and `\pdflastlink` start at zero, update on scan/reserve,
  are read-only and reset on format load.

## Oracles and tests

`cargo test -p lrs-vm --test pdf_shipout` runs **118** tests (25 new) and
the library suite runs **119** (including the new `str_less_str` comparator
and link-node geometry format/copy tests).  The 307 trace
gates and all earlier PDF fixtures/normalizers are unchanged; nothing is
normalized away beyond existing whitespace/token-spacing handling.
Committed pinned oracles:

- `m38-dests` — all destination variants, zoom/FitR dimensions, duplicate
  numeric/named destinations, a raw `^^ff` name, missing named destination,
  sorted name tree and two-page object allocation.
- `m38-names8` — balanced two-leaf name tree and `/Limits`/`/Dests`/
  catalog `/Names`.
- `m38-escaped-sort` — two names whose escaped spelling (`\377`) sorts by
  decoded byte 255 after `z`.
- `m38-escaped-sort8` — eight names spanning an empty/NUL-derived name,
  `\(`/`\)`, a decoded `\\` backslash, ASCII case and `\377`.
- `m38-name-fanout` — 38 names, seven leaves, two internal levels and
  root `/Limits`; escaped `(` sorts before `N01` and `\377` after `N36`.
- `m38-dest-crosspage` — scan-time duplicate detection across pages.
- `m38-links` — forward and backward local num/name GoTo, raw URI user
  action with attrs, remote file/page `/NewWindow`, remote named
  `/nonewwindow`, forward page action and exact object ids.
- `m38-missing` — missing numeric, named and forward-page references,
  source warning order and fixed `/Fit` objects.
- `m38-spanned` — multiline and cross-page running links, segment
  rectangles, fixed missing named destination.
- `m38-suppress` — duplicate warnings suppressed, same PDF semantics.
- `m38-annots` — reserve/use object numbers, raw binary text/name bytes,
  copies scheduling new objects, annotation leader suppression, page 2.
- `m38-link-nesting` — wrong nesting-level warning and emitted annotation.
- `m38-leader-links` — 30 leader replicas with one link object per replica,
  exact ids, page `/Annots` order, action bytes and the final shared
  `/Rect`; no rectangle is excluded.
- `m38-leader-geometry` — the minimal two-replica/two-page leader repro;
  both objects carry the final shared `[11.955 78.705 21.918 97.634]`.
- `m38-leader-shared` — multi-replica horizontal and vertical leaders, a
  running link inside leaders, copied/boxed links, a transformed link and
  transformed leader replicas under `\pdfsave`/`\pdfsetmatrix`, and a
  normal link after the leaders.
- `m38-running-rects` — running annotation width/height/depth, a running
  link rectangle, and a running FitR destination with margins.
- `m38-matrix-dests` — all destination fit variants under the reviewed
  CTM, including margin application.
- `m38-link-text` — real `cmr10` text, colour literal, `\pdfsave`/
  `\pdfsetmatrix` transformed link/annotation/destination geometry, URI
  action and a named FitH destination; compared through MediaBox, streams,
  144 dpi raster, font/CMap gates and PyMuPDF link/annotation semantics.
- Format gates dump and reload annotation/link/destination whatsits,
  query reset, persistent mark objects and loaded shipping; an object-table
  unit test pins identifiers, `defined`/`annot`, name-list reset and
  scheduled-on-load.
- An inline meaning probe prints all six primitive names exactly; negative
  inline cases pin fatal vertical-mode links, endlink underflow,
  stack overflow, invalid annotation object number, invalid destination
  id/type and the explicit structure-destination boundary.

`normalized_objects` compares the complete conventional object maps
(ids, page `/Annots`, actions, destinations, name trees and binary bytes)
for every marker fixture; pdfTeX's Info dictionary is the only excluded
object because this slice still emits none.

## Real format/package evidence

A fresh genuine schema-23 `pdflatex.lfmt` was built exactly as fmtutil
does with `KEEP=1 LRS_VM=$PWD/target/release/lrs-vm
scripts/vm-latex-fmt.sh none`:

- work dir `/tmp/lrs-vm-latex-fmt.GIoAGx`; `ours/pdflatex.lfmt`
  11,319,439 bytes, header `LRSFMT01` schema 23;
- pdfTeX 4.71 s, lrs-vm 8.22 s, both exit 0.  Normalized logs differ first
  at line 1399 in the known dump-statistics/filename tail (ours 1439,
  oracle 1457), not in loaded content.

The retained real schema-22 file
`/tmp/lrs-vm-latex-fmt.7TeHRs/ours/pdflatex.lfmt` is rejected with
`has format version 22, expected 23`.  Loading the schema-23 format
preserves the 5,617-entry glyph map (5,404 Numeric, 213 RawHex,
953 `tfm:` keys) and resets object runtime.  The ignored
`actual_real_format_map_and_primitives` and
`real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime` gates
pass.  With that format, the retained real `zref-savepos` two-pass article
and `graphicx` article still match their pinned PDF/font gates, and the
`xcolor` article matches with its matching oracle (MediaBox, streams,
144 dpi raster, fonts/CMaps).

A real `hyperref` article is **not** claimed.  `hpdftex.def` first stops at
undefined `\pdfcatalog` in `\PDF@SetupDoc` on `\begin{document}` and then
at undefined `\pdfinfo`; those metadata/catalog primitives and outlines
are the exact next blockers.  No stub/no-op was added.  Re-running with
those definitions absent also produces undefined references, so the
package path is not silently accepted.

## Explicit boundaries

- `\pdfdest struct` and action `struct` destinations are a visible
  first-slice fatal boundary; regular numeric/named destinations, forward
  references and missing references are implemented.
- `thread` actions, `\pdfthread`, `\pdfstartthread`, `\pdfendthread`,
  bead construction and the `/Threads` catalog are a visible first-slice
  fatal boundary.
- Annotations have no generated appearance streams, border/colour defaults
  or optional-content handling; only the source raw dictionary data is
  emitted.
- Forms/XObjects, images, general specials, object streams, runtime map
  additions, `\pdfrunninglink off/on` and the remaining backend primitives
  are later layers.  Metadata/catalog/outlines are implemented separately in
  `M3-METADATA.md` (schema 24).
