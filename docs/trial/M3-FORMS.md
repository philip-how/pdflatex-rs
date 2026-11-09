# M3.9 reusable Form XObjects (`\pdfxform`, `\pdfrefxform`, queries)

Status: implemented on `t3/pdf-form-xobject-support` (reviewed `5e0bd8f` plus
the zero-ID guard `70a626e`), merged on the isolated lifecycle-correction
checkout from the latest `origin/tex-engine-trial` docs commit `9c2a283`.
Serialized schema **25 is retained unchanged**. This slice adds genuine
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

## Huge-box rejection and rejected-form ownership

`<(\pdfTeX) Ship box |p| out>` invokes the same size test for pages and forms
(`pdftex.web:19153`, definition `:15058-15078`): `height > max_dimen`,
`depth > max_dimen`, `height+depth+v_offset > max_dimen`, or
`width+h_offset > max_dimen`. The port shares one predicate and one diagnostic
routine between `ship_out_inner` and `write_form_contents`; there is no
divergent form rule. The check runs at the source point, after the optional
completed-box tracing dump but **before** `pdf_last_resources`, the form
dictionary/stream, resource allocation, traversal or any deferred I/O.

On rejection the source prints `Huge page cannot be shipped out` with the
18-feet help, and with `\tracingoutput <= 0` also `The following box has been
deleted:` and the box dump. It then takes the common postlude (`dead_cycles=0`,
terminal update, box flush). A form rejection is recoverable: it is not a
`pdf_error`, the PDF file is not removed, and a later valid page must still
ship. `\immediate\pdfxform` has no page label/`]`; deferred rejection inside a
page/form keeps the containing output alive.

The form object/counter/`pdf_last_xform` slot survives exactly as source
state, so `\pdfxformname` and later allocation numbers are unchanged; the
unwritten object stays a free conventional xref entry. The rejected form
itself allocates no resources object/stream. If an enclosing page already
collected the reference during traversal, its source `/Fm` resource entry and
`Do` remain (the deferred oracle matches this), but they point at the same free
form object the source would leave behind. The owned
`obj_xform_box` is consumed and `flush_node_list` runs exactly once, and the
typed `FormDef` is retired (`ObjectStore::reject_form`) so no stale definition
can point at freed/reused arena memory. A later `\pdfrefxform` to that slot is
the typed fatal `pdfTeX error (ext1): cannot find referenced object` rather
than a source use-after-free, panic or silently wrong box. A queued internal
reference observes the rejected state and is skipped without a second flush,
so a page containing the rejected form still completes. `\copy`-independent
form boxes are unaffected.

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
written flags or process pointers are serialized. The DTO layout is unchanged
by this lifecycle correction: a rejected form is represented by a Form slot
with its source counter and **no** definition; runtime load reconstructs the
typed rejected state from that shape. Dump/load before writing restores the
form, nested resources and control-sequence identities and ships the exact
oracle form stream. A rejected/reloaded form keeps its counter and free xref
slot, while `\pdfrefxform` to it is fatal and no stale box is touched.
**Dump/load after writing** is a proven source-invalid case: pinned pdfTeX
dumped the freed `obj_xform_box` and segfaulted when the reloaded format
referenced the form (exit 139, partial 92-byte PDF). This port keeps the real
box as bounded typed recovery, so the legal format workflow does not crash and
rewrites the same stream; this is a documented source-bug recovery, not an
improvement for valid source memory semantics. Dumping after a huge rejection
similarly records the bounded rejected state instead of the source's dangling
pointer. Any persisted `\pdfrefxform` to that retired slot fails load typed
rather than crossing the format boundary.

Load-time `validate_form_graph` checks the whole restored live arena, not just
form roots: every Form slot keeps a positive source counter; every defined
form owns a unique live `HList`/`VList` box; every persisted `\pdfrefxform`
whatsit (including references in registered boxes, arbitrary live nodes and
form-owned child lists) names a live, defined, correctly-typed Form; and the
form-ownership graph is acyclic. Zero/out-of-range/wrong-kind IDs, missing
definitions/boxes, shared form boxes and corrupt identity cycles become typed
`bad format data ...` load errors with no host panic or recursion. The scan is
outside shipout and does not inspect raw object/resource token payloads, so
legitimate unwritten/reserved resources, token aliases, copies and unwritten
form definitions remain accepted. The runtime cycle guard at shipout remains
the typed fatal `pdfTeX error (ext1): form XObject cycle detected`.

Schema 25 rejects every header `0..=24` with
`has format version N, expected 25`. Runtime page/object bytes, written
flags, resource lists, colour/graphics stacks, last-position queries and
form recursion state are reset on load; the persistent form table/numbering
survives. The retained schema-25 real format still loads through the new
validation; no schema-26 rebuild was needed because no DTO layout changed.

## Live oracles and tests

`cargo test -p lrs-vm --test pdf_shipout` now runs **164** tests (24 form
gates) and the library suite **135**. The complete targeted check
`cargo test -j1 -p lrs-vm -p lrs-kpse` is GREEN: 135 lib + 164 PDF + 13
format + 4 glyph-map + 3 driver + 2 trace-suite tests + 13 kpse, 0 failed.
The 308 trace gates and all pre-existing PDF fixtures remain unchanged. The
added gates cover the shared huge-form predicate and all four axes at
max/just-below/above, immediate and deferred output, tracing on/off, deferred
writes inside a rejected owned box, copy independence, rejected-state
dump/load at schema 25, exact source queries/free xref entries, and typed
fatal re-reference. A process-level format test builds two genuine dumps whose
only early difference is one persisted RefXform ID (1 vs 2), patches it to
zero, and asserts a clean typed load failure with no PDF or host panic;
object-store DTO tests additionally cover zero/out-of-range/wrong-kind,
missing-definition, shared-box and cycle graphs.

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
- `m39-forms-huge` — `\immediate\pdfxform` with a below-max page box but
  `width+\hoffset > max_dimen`: exact huge diagnostic/help/deleted box,
  `\pdflastxform`/`\pdfxformname` retained, no form stream/resources, object 1
  a free xref entry, later page MediaBox/stream/raster match pinned pdfTeX
  (which exits 1 while still writing that page).
- `m39-forms-huge-trace` — traced rejection suppresses the duplicate
  deleted-box dump and deferred open/write/close inside the flushed box never
  executes; later page ships.
- `m39-forms-huge-deferred` — the rejected form is queued from a page whose
  page box itself is not huge; containing and later pages both survive.
- `m39-forms-huge-copy` — rejecting the first form does not flush the
  independent `\copy` box; the second form still paints from the later page.
- `m39-forms-compress` — immediate/deferred form streams read the live
  `\pdfcompresslevel` at their own write point while page content stays at
  the first-page freeze.
- `m39-forms-digits` — `/BBox` uses the frozen `\pdfdecimaldigits` setting.
- `m39-forms-deferred-tokens` — attr/resources render at the late write
  point after `\escapechar=-1`, preserving `relax` and raw `0xFF` bytes.
- Format gates: dump/load before writing yields the exact
  `m39-forms-nested` object graph and form streams; dump/load after writing
  rewrites the same form stream without a crash or `CLOBBERED`/fatal; dump/load
  after a huge rejection restores the counter/query/free slot with no stale
  box and the later page still ships.
- Negative tests assert exact diagnostics and no PDF: void form box, missing
  or wrong-type `\pdfrefxform`, invalid `\pdfxformname`, annotations/links/
  destinations inside a form, and unmatched form `\pdfsave`. Malformed
  `\pdfsetmatrix` inside a form is accepted and emitted as source bytes.
- The malformed-format process gate builds genuine schema-25 dumps with
  RefXform IDs 1 and 2, patches both differing refs at the first differing
  offset to zero, and requires a clean typed load error, no PDF, and no host
  panic. DTO tests cover zero/out-of-range/wrong-kind/missing-definition/
  shared-box/cycle graphs.

Each positive fixture is checked by `scripts/pdf-verify.py` (page count,
MediaBox, whitespace-normalized page streams, same-renderer 144 dpi raster)
and, where text is present, `scripts/pdf-fonts.py` (identity/encoding/widths/
ToUnicode). Fontless fixtures additionally compare every conventional object
body except the volatile Info dictionary. Live final-head evidence is in
`/tmp/opencode/forms-fix-final/`: the three huge-form ours/oracle runs (source
exit 1, candidate exit 0, equal conventional object graphs, free xref `[1]`,
matching MediaBox/streams/raster), `corrupt1/` (typed load failure, no PDF),
`full-tests.log`, both real-format gate logs, and the genuine TikZ
shading/form run against the retained schema-25 format (`tikz/`, PDF and font
gates pass).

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
  `real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime` gates;
- the *retained* schema-25 format above was re-run after adding
  `validate_form_graph` (no fresh rebuild, no schema bump): both ignored gates
  pass again, proving the new validation accepts a genuine format.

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

- Native PNG/JPEG Image XObjects and `\pdfximage` are implemented in
  `M3-IMAGES.md` (schema 26).  PDF/bitmap page import, JBIG2, PDF page-box
  selection, external renderers and general soft masks remain later layers;
  PGF shadings are supported only because they are pure forms/resources in
  this probe.
- No appearance streams/borders/optional content for annotations; form
  annotations/links/destinations are source fatals rather than silently
  dropped.
- No object streams/`\pdfobjcompresslevel` parity (conventional xref only),
  threads, structure destinations, general `\special` handling, runtime map
  additions, VF/TTF/PK, subsetting or byte-identical whole files.
- Form resources that name images/unsupported PDF objects are not synthesized;
  unsupported operations remain visible errors.
- A successfully written form box is retained for the whole job/snapshot as
  the documented recovery for the source's post-write freed pointer; it is not
  reparsed as a TeX box register and mutations are not supported. A
  huge-rejected form is the opposite case: its box is flushed and its
  definition retired, so re-reference or a persisted reference to that slot is
  a typed fatal/load error, not valid source semantics.
