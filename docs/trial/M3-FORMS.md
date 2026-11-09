# M3.9 reusable Form XObjects (`\pdfxform`, `\pdfrefxform`, queries)

Status: implemented on `t3/pdf-form-xobject-support`, based on reviewed
`origin/tex-engine-trial` `eb1fccb` (`305bfa3` source, schema 24, 308 trace
gates, 140 PDF tests). Serialized schema **25**. This slice adds genuine
reusable PDF Form XObjects: source-exact definition/reference ownership,
page/form-local resources, nested forms, write-once emission and the
previously unreachable form-side colour/graphics state. It is not PDF/bitmap
image import, object streams, threads, structure destinations, general
specials, VF/TTF/PK/subsetting or a full corpus claim.

Source references are the reviewed `.spec/pdftex.web` SHA256
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6` and the
pinned pdfTeX 1.40.29 C `utils.c`; live oracles are pdfTeX
3.141592653-2.6-1.40.29. The cached `pdftex2026.web` is a different file and
was not used.

## Primitives and source contract

- Extension codes are source-exact: `\pdfxform` 11 and `\pdfrefxform` 12
  (`pdftex.web:33774-33775`, implementation `:34410-34451`).
  `\pdflastxform` is `last_item` code 8 (`:9822`) and `\pdfxformname` is
  `convert` code 13 (`:10819`, `:11032`). All four are now genuine; see
  `PRIMITIVES.md`.
- `\pdfxform attr <general text> resources <general text> <register>` scans
  the optional keywords in that order. It increments `pdf_xform_count` and
  creates the `obj_type_xform` object **before** scanning either token list or
  the box register. Optional token lists use `scan_pdf_ext_toks`
  (`scan_toks(false,true)`), so they expand at definition time and are
  rendered with `tokens_to_string` only at the source write point.
- `scan_register_num; fetch_box(p); change_box(null)` takes the box out of the
  register. A void box is the fatal source error
  `pdftex error (ext1): \pdfxform cannot be used with a void box`; no PDF is
  produced. The form object stores width, height, depth, the owned box node
  and the two expanded token lists. `pdf_last_xform` is set only after the box
  is fetched. The source `\pdfxform` has no `reserveobjnum`/`useobjnum` form.
- `\pdfrefxform <int>` validates `obj_type_xform`
  (`pdf_check_obj`; missing/wrong type is the fatal
  `pdftex error (ext1): cannot find referenced object`) and stores the object
  number plus the object's width/height/depth words in a whatsit. Both
  horizontal and vertical lists are legal. `\pdfxformname <int>` prints
  `obj_info`, i.e. the form counter, not the PDF object number.
- `\immediate\pdfxform` scans the form and immediately runs
  `pdf_ship_out(box, false)` (`pdftex.web:36222-36226`). It starts the PDF and
  freezes `fixed_decimal_digits`/magnification, but does not freeze the
  first-page compression setting or increment `total_pages`.
- Form output (`pdf_ship_out(p,false)`, `:19107-19317`) is page-independent:
  no page label, no `total_pages` change, no page media calculation, and no
  page mark lists. A form's stream is the form object itself; a separate
  resources object is allocated first (`pdf_last_resources`). The dictionary
  is source-ordered:
  `/Type /XObject`, `/Subtype /Form`, optional rendered `attr`,
  `/BBox [0 0 width height+depth]` at the fixed bp precision,
  `/FormType 1`, `/Matrix [1 0 0 1 0 0]`, `/Resources N 0 R`, `/Length`,
  optional `/Filter /FlateDecode`, then the stream.
- The form content origin starts at `cur_v := height(box)`, `cur_h := 0`,
  `pdf_origin_v := pdf_xform_height + pdf_xform_depth`. Text still calls
  `pdf_begin_text`, which reads the **enclosing page** `cur_page_height` (zero
  for an immediate form before any page), so the exact compensating `cm`/`Td`
  bytes depend on that global. This is source behaviour, not a page origin.
- Form stream compression reads the live `\pdfcompresslevel` when the form
  stream starts, before traversal. It is not the page-content freeze and not a
  generic “all new streams” freeze. Form dictionaries reuse the document-wide
  fixed decimal-digit setting.
- Resource names are `/Fm<obj_info>` (`<Generate XObject resources>`,
  `:19345-19363`); the indirect reference uses the actual PDF object number.
  Page and form resource lists append in first-reference order and suppress
  duplicates. Nested forms allocate their own resources/content after the
  parent's resources and directly used fonts, then the parent resources
  dictionary is written. The source saves/restores the page resource lists
  (`pdf_font_list`, `pdf_obj_list`, `pdf_xform_list`, `pdf_ximage_list`,
  text/image ProcSets) around recursive form output; this port keeps that
  isolation with page/form-local `PdfResources` unless a font resource is
  globally shared by canonical identity.
- One form dictionary/stream is written once per run (`is_obj_written`).
  Repeated references and leader replicas paint the form at every position
  but keep one page `/XObject` entry. An unused/unreferenced form remains an
  unfilled object number and becomes a free conventional xref entry; it is
  never emitted as an empty body.

## Form-mode colour and graphics state

The previously unreachable form side of `utils.c:1018-1280` is implemented:

- Every colour stack now has independent `page_stack`, `form_stack`,
  `page_current`, `form_current` and `form_init` fields. `page_mode` is set by
  `pdfshipoutbegin(shipping_page)`; `set`/`push`/`pop`/`current` select the
  page or form side. Empty initial/push content is NULL, `set` preserves an
  empty string, and only bytes before the first NUL are saved, matching
  `xstrdup(makecstring(s))`.
- The source's `colorstackpagestart` body is unreachable in the pinned
  implementation: it is called only from `pdfshipoutbegin(true)`, after
  `page_mode` is already true, and immediately returns. Live oracles confirm
  that a form push remains current for later forms and across page starts;
  only a fresh stack begins at `form_init`. This port preserves that exact
  state instead of inventing a reset.
- Page-start replay (`pdf_out_colorstack_startpage`) remains page-only.
  Page and form colour state do not leak into one another; a page after forms
  replays its page-current literal and a later form still sees its form state.
- `pdfshipoutbegin(false)` clears the position stack and sets form mode.
  `\pdfsave`/`\pdfrestore` track cursor positions, warnings and unmatched
  counts in forms, but matrix-depth rewind is page-only. The fatal message is
  `N unmatched \pdfsave after form shipout`.
- `\pdfsetmatrix` in a form returns success **without parsing** in
  `utils.c:pdfsetmatrix`; the rendered tokens and ` 0 0 cm` are emitted, and
  a malformed matrix is not an error. Page mode keeps the reviewed four-double
  parser/fatal path.
- `\pdfsavepos` is legal inside a form and records
  `pdf_xform_height + pdf_xform_depth - cur_v` (not page height).
- `\pdfrefobj`, literals, colour stacks, matrices, rules/glue/text and nested
  `\pdfrefxform` are legal in a form. Annotations, links and destinations are
  source fatals: `annotations cannot be inside an XForm`,
  `link annotations cannot be inside an XForm` and
  `destinations cannot be inside an XForm` (`pdftex.web:36464-36537`,
  `:36704-36722`). They produce no PDF. General unknown specials/PDF whatsits
  remain visible unsupported errors.

## Ownership, persistence and schema 25

`PdfObjectKind::Form` is a first-class `obj_type_xform` slot. The live
`FormDef` stores the source `pdfmem_xform_size` fields: width/height/depth,
`box_node` (the source `obj_xform_box` pointer), expanded `attr` and
`resources`. `ObjectStore` additionally persists `pdf_xform_count` and
`pdf_last_xform`.

`\pdfxform` deliberately does **not** flush the box or leave the register
pointing at it: `fetch_box` reads it, `change_box(null)` voids the register,
and the form table owns the node. `\copy` creates an independent box before
either capture. The node is never treated as a box-register value again.

Source formats dump TeX node memory and `pdf_mem`, including
`obj_xform_box`. Schema 25 persists the form dimensions, owned box `NodeId`,
and token-list ids. No rendered dictionary/stream bytes, `Rc` addresses,
written flags or process pointers are serialized. Dump/load before writing
restores the form, nested resources and control-sequence identities and ships
the exact oracle form stream. **Dump/load after writing** is a proven
source-invalid case: pinned pdfTeX dumped the freed `obj_xform_box` and
segfaulted when the reloaded format referenced the form (exit 139, partial
92-byte PDF). This port keeps the real box as bounded typed recovery, so the
legal format workflow does not crash and rewrites the same stream; this is a
documented source-bug recovery, not an improvement for valid source memory
semantics. `validate_form_boxes` rejects a corrupted DTO with a missing box
node at load, and an impossible internal cycle becomes the typed fatal
`pdfTeX error (ext1): form XObject cycle detected` instead of unbounded Rust
recursion.

Schema 25 rejects every header `0..=24` with
`has format version N, expected 25`. Runtime page/object bytes, written
flags, resource lists, colour/graphics stacks, last-position queries and
form recursion state are reset on load; the persistent form table/numbering
survives.

## Live oracles and tests

`cargo test -p lrs-vm --test pdf_shipout` now runs **157** tests (17 new form
gates) and the library suite **132**. The complete targeted check
`cargo test -j1 -p lrs-vm -p lrs-kpse` is GREEN: 132 lib + 157 PDF + 12
format + 4 glyph-map + 3 driver + 2 trace-suite tests + 13 kpse, 0 failed.
The 308 trace gates and all pre-existing PDF fixtures remain unchanged.

Committed pinned pdfTeX 1.40.29 fixtures under `crates/lrs-vm/tests/pdf/` and
`tests/pdf/oracle/`:

- `m39-forms` — font glyphs and rules inside a form, expanded `attr`
  (`/A 1`) and `resources` (`/B 2`), a nested form with `/C 3`, two pages,
  `/Fm1`/`/Fm2` dedup, shared canonical font resource and exact form streams.
- `m39-forms-nested` — no-font object graph gate for nested forms, page and
  form `/XObject` dictionaries, repeated references, source object numbers,
  and a page destination allocated after form resources.
- `m39-forms-copy` — `\copy` of the source box, two independent form
  definitions, both registers void (and not double-freed), two painted refs.
- `m39-forms-color` — independent page/form stacks, form push/set/current,
  page push/pop, page-start replay on page 2, and form state surviving page
  boundaries; complete object graph equality.
- `m39-forms-graphics` — form `\pdfsavepos`, save/matrix/restore/x-form
  coordinates, and exact rule placement under a form-local CTM; object graph
  equality.
- `m39-forms-immediate` — `\immediate\pdfxform` before the first page,
  allocation order (`/Fm1` resources before page resources), two-page reuse.
- `m39-forms-leaders` — 120 leader replicas painting one form with one
  resource entry.
- `m39-forms-unused` — unused first form is a free xref entry; used second
  form is emitted; complete object graph equality.
- `m39-forms-compress` — immediate/deferred form streams read the live
  `\pdfcompresslevel` at their own write point while page content stays at
  the first-page freeze.
- `m39-forms-digits` — `/BBox` uses the frozen `\pdfdecimaldigits` setting.
- `m39-forms-deferred-tokens` — attr/resources render at the late write
  point after `\escapechar=-1`, preserving `relax` and raw `0xFF` bytes.
- Format gates: dump/load before writing yields the exact
  `m39-forms-nested` object graph and form streams; dump/load after writing
  rewrites the same form stream without a crash or `CLOBBERED`/fatal.
- Negative tests assert exact diagnostics and no PDF: void form box, missing
  or wrong-type `\pdfrefxform`, invalid `\pdfxformname`, annotations/links/
  destinations inside a form, and unmatched form `\pdfsave`. Malformed
  `\pdfsetmatrix` inside a form is accepted and emitted as source bytes.

Each positive fixture is checked by `scripts/pdf-verify.py` (page count,
MediaBox, whitespace-normalized page streams, same-renderer 144 dpi raster)
and, where text is present, `scripts/pdf-fonts.py` (identity/encoding/widths/
ToUnicode). Fontless fixtures additionally compare every conventional object
body except the volatile Info dictionary.

## Fresh real format and package evidence

A fresh genuine schema-25 format was built exactly as fmtutil invokes
pdflatex:

```sh
KEEP=1 LRS_VM=target/release/lrs-vm scripts/vm-latex-fmt.sh none
```

- work dir `/tmp/lrs-vm-latex-fmt.PiuHVS`; `ours/pdflatex.lfmt`
  11,324,631 bytes, header `LRSFMT01` schema 25 (`0x19`);
- pdfTeX 4.82 s, lrs-vm 8.22 s, both exit 0; normalized logs differ first at
  line 1399 in the known dump-statistics/filename tail (1439 vs 1457 lines),
  not in loaded content;
- the fresh format loads with the 5,617-entry glyph map (5,404 Numeric, 213
  RawHex, 953 `tfm:` keys), fresh runtime object table, and passes the
  ignored `actual_real_format_map_and_primitives` and
  `real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime` gates.

With that format, the real two-pass hyperref+xcolor+graphicx article exits 0
on both passes with no `!` errors, byte-identical pass-2 `.aux`/`.toc`, and
matching PDF streams/raster/CMaps (`/tmp/opencode/m39f-forms-article`). The
real graphicx article gate also passes.

A genuine package now reaches the form path: a real `tikz` article with
`\shade[left color=red,right color=blue] ... rectangle` uses PGF's
`pgfsys-pdftex.def` `\immediate\pdfxform resources {...}` shading form and
`/Fm1 Do`. Both pinned pdfLaTeX and lrs-vm exit 0 with no errors; MediaBox,
page streams, 144 dpi raster, fonts/CMaps and the form object
(`/BBox [0 0 100 100]`, `/Matrix [1 0 0 1 0 0]`, Flate stream `/Sh sh`) match
the oracle. Evidence: `/tmp/opencode/m39f-tikz`.

## Boundaries

- No PDF/bitmap image import, image XObjects, SMask/soft masks, transparency
  groups, image ProcSets or `\pdfximage`; PGF shadings are supported only
  because they are pure forms/resources in this probe.
- No appearance streams/borders/optional content for annotations; form
  annotations/links/destinations are source fatals rather than silently
  dropped.
- No object streams/`\pdfobjcompresslevel` parity (conventional xref only),
  threads, structure destinations, general `\special` handling, runtime map
  additions, VF/TTF/PK, subsetting or byte-identical whole files.
- Form resources that name images/unsupported PDF objects are not synthesized;
  unsupported operations remain visible errors.
- A form box is retained for the whole job/snapshot as the documented
  recovery for the source's post-write freed pointer; it is not reparsed as a
  TeX box register and mutations are not supported.
