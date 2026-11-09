# M3.11 native PDF-page inclusion (`\pdfximage`)

Status: implemented on `t3/native-pdf-page-inclusion` on the isolated
checkout base `origin/tex-engine-trial` `97e9da9` (reviewed source `fe45ab1`).
Serialized schema **27**. This is ordinary unencrypted PDF-page import: a
real PDF object/stream parser, page-tree/box/rotation selection, and the
selected page emitted as a genuine Form XObject with copied resources,
content streams, font programs, nested XObjects and transparency. It is not
output object streams, PDF font replacement, JBIG2, external rendering,
general `\special` handling or a full corpus claim.

Authoritative source: `.spec/pdftex.web` SHA256
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
(`scan_image`, `scale_image`, `out_image`, `pdf_write_image`) plus the pinned
pdfTeX 1.40.29 `pdftoepdf.cc`, `writeimg.c` and `image.h`. The cached
`pdftex2026.web` is a different file and was not used. Live oracles are
pdfTeX 3.141592653-2.6-1.40.29 / TinyTeX 2026.

## Parsing contract

- Pure-Rust `lopdf` 0.38 supplies the PDF object lexer and xref reader:
  conventional xref tables, xref streams, hybrid `/Prev` chains, compressed
  object streams and indirect references. This is a suitable library under
  the task's parser allowance, not the old `lrs-layout` import/placement
  policy. `pdf::import::SourceDocument` owns page selection and copying.
- Page numbers use the real `/Pages` tree. `/MediaBox`, `/CropBox`,
  `/BleedBox`, `/TrimBox`, `/ArtBox`, `/Resources` and `/Rotate` are inherited
  up the page tree; Crop defaults to Media, and Bleed/Trim/Art default to
  Crop. Descending boxes are normalized like `read_pdf_info` (origin is the
  lower coordinate, width/height positive).
- Named selection resolves catalog `/Dests` and `/Names << /Dests ... >>`
  name trees; a missing name is `PDF inclusion: invalid destination <name>`
  and a resolved non-page is `destination is not a page`.
- `\pdfpagebox`/`mediabox`/`cropbox`/`bleedbox`/`trimbox`/`artbox` use source
  codes 1..5; 0 falls back to `\pdfpagebox`, then Crop. The obsolete
  `\pdfoptionalwaysusepdfpagebox`, `\pdfforcepagebox` and
  `\pdfoptionpdfinclusionerrorlevel` produce the source
  `pdfTeX warning (PDF inclusion)` once and then take effect.
- `\pdfinclusionerrorlevel`: positive version mismatch is fatal, zero warns
  through `pdftex_warn` with the file name, negative is silent. Page
  selection happens after the version check.
- Pinned poppler ignores `/UserUnit` for `getMediaBox`/`getCropBox`; this port
  records it but does not scale the page box, matching live pdfTeX.
- File detection is header first (`%PDF-1.`, PNG, JPEG, JBIG2), extension
  only as fallback, exactly like `checktypebyheader`/`checktypebyextension`.
  Encryption that needs a non-empty user password or an unsupported security
  handler fails as `xpdf: reading PDF image failed`; no placeholder page is
  created. Malformed input is typed and fatal.

`read_pdf_info` values are rounded with `bp2int(p) = round(p*65781.76)` into
sp. `\pdflastximagepages` reports the source page count,
`\pdflastximagecolordepth` is `0` for PDF pages, and `\pdfximagebbox` reports
`orig_x`, `orig_y`, `orig_x+width`, `orig_y+height` in scaled points (never
the raster zero fallback). `\pdflastximage` is set only after a successful
read/scale. Raster pagebox keywords remain scanned no-ops, as before.

## Form XObject emission

`write_epdf` is ported at the byte-shape level. The object dictionary order is
`/Type /XObject`, `/Subtype /Form`, `/FormType 1`, PTEX metadata, optional
`/Matrix`, `/BBox`, copied page keys (`LastModified`, `Metadata`, `PieceInfo`,
`SeparationInfo`), `/Group`, `/Resources`, `/Length`, filters and stream.

- `/BBox` and `/Matrix` use the source `%.8f` + `stripzeros` formatting. The
  90/180/270 matrices use the source center-of-page formulas; `/Rotate` is
  otherwise not copied. `out_image` uses the swapped natural dimensions for
  90/270 and applies `epdf_orig_x/orig_y` offsets; PDF placement uses six
  printed decimal digits.
- `/PTEX.FileName` is the exact resolved filename bytes with
  `convertStringToPDFString` escaping. `/PTEX.PageNumber` is the selected
  page. `/PTEX.InfoDict` copies the source trailer Info dict as a real
  indirect object. `\pdfsuppressptexinfo` masks 2/4/8 remove the three keys;
  `\pdfptexuseunderscore` (or PDF >= 2) selects `PTEX_` names.
- Page resources are copied with the source namespace and order. `/Font`
  entries are indirect copied font dictionaries (or direct dicts); `/ProcSet`
  names are copied verbatim; other resource values must resolve to a
  dictionary, otherwise the source warning is emitted and the entry ignored.
  Font programs, descriptors, encodings, widths and ToUnicode CMaps are the
  original source objects, not new native TFM metrics.
- A page `/Group` becomes one separate page-group object and the Form and Page
  refer to it. A later included PDF with a group on the same page copies its
  group inline and emits the source multiple-page-group warning unless
  `\pdfsuppresswarningpagegroup` is set.
- A single `/Contents` stream is copied byte-for-byte with `/Length`,
  `/Filter` and `/DecodeParms`; `/F` external streams are fatal. An array or
  missing contents is decoded, concatenated with the source newline rule and
  re-compressed under the live `\pdfcompresslevel`. Nested Form/Image
  XObjects, ExtGState, colour spaces, SMasks/transparency groups and CMap
  streams are copied through the same indirect-object graph.
- The source-object -> destination-object map is keyed by `(object number,
  generation)`, writes objects once and is shared across inclusions of the
  same file while that document remains open (`epdf_delete` only releases
  when its occurrence count is negative). Catalog/document-level data is not
  copied wholesale; only the page dictionary subset above and reachable
  resources are imported.

## Profile boundaries (explicit)

- `\pdfinclusioncopyfonts=0` in pdfTeX may replace an embedded Type1/Type1C
  font through `pdftex.map`, `epdf_write_enc` and a new font descriptor. This
  slice does **not** implement that replacement: every font is copied with
  its original source program/encoding/CMap, which preserves glyphs,
  positions, widths and rendering. `\pdfinclusioncopyfonts=1` (verbatim copy)
  is exactly the implemented path. With the default 0 the engine reports this
  as a one-time `PDF inclusion: font replacement is not implemented; copying
  source font program` warning; both values take the documented source-program
  copy path, and no silent TFM substitution occurs.
- Encrypted PDFs that require a password are not supported; empty-user-password
  handling is whatever the pinned `lopdf` security handler can decode and is
  not claimed as a password profile.
- Output object streams are still not implemented (conventional xref only),
  so output object numbers for compressed-input tests can differ from the
  pinned pdfTeX's object-stream numbering. Page media, decoded page/form
  streams, resources, fonts/CMaps and the 144 dpi raster remain the gate.
- JBIG2 and external-renderer/rasterised PDF pages remain unsupported.
  Annotations inside source pages, threads, structure destinations and
  general `\special` are not imported.

## Persistence and schema 27

`ImageEntry` now persists the source PDF `page_box` and `selected_page`
(`dumpimagemeta` fields), plus rotation and `orig_x`/`orig_y` as bounded typed
recovery (pinned pdfTeX does not dump `img_rotate`; its post-load value is
otherwise indeterminate). The source-open PDF document, its copied-object
identity map, decoded/copied bodies and file handles are runtime-only.
`undumpimagemeta` reopens each file, re-selects the stored page/box using the
current major/minor/error-level parameters and refreshes width/height/pages/
origins; version warnings are emitted with the source file prefix, and
`\pdfinclusionerrorlevel=1` makes reload fail typed. `img_group_ref` is
restored from the dumped value, including a positive page-group object number
after writing. Schema 27 rejects every header `0..=26` with
`has format version N, expected 27`; the DTOs remain exhaustive.

## Evidence

Committed pinned pdfTeX fixtures and oracles (`crates/lrs-vm/tests/pdf/`):

- `m311-pdf-basic` — two independently selected pages of a pdflatex-generated
  PDF with compressed input xref/object streams and embedded Type1
  fonts/ToUnicode; asserts real Form objects, exact BBoxes, page painting,
  copied font programs/CMaps, extracted page text and identical ToUnicode
  against the oracle.
- `m311-pdf-inherited` — inherited MediaBox/CropBox/Resources/Rotate from the
  Pages node, negative-origin boxes, page Group/ExtGState transparency, a
  nested Form XObject, page-2 `/Rotate 270` + `/UserUnit 2`, named-destination
  selection, explicit width and a Contents array. BBoxes, page/form streams,
  raster and the copied group/resource objects match the pinned oracle; the
  oracle's CMR10 font-replacement object graph differs because that font also
  appears in the named-destination fixture (see the copy-font boundary).
- `m311-pdf-reuse` — the same source page referenced repeatedly, `\copy`, a
  shared form object and a second independently copied inclusion; resource
  and font-object sharing matches the source.
- `m311-pdf-group-alpha` — an alpha PNG and a PDF page group on the same
  page exercise the source page-group allocation/reset order.
- `m311-pdf-res` — source-exact natural size and explicit width/height/depth
  combinations for rotated and unrotated PDF pages.
- `m311-pdf-rotations` — a shared negative-origin MediaBox with source
  rotations 0/90/180/270, exact matrices and four page forms.
- `m311-pdf-in-form` — an included page inside a reusable `\pdfxform`, painted
  directly and through leaders; form-local resources/group state stay
  isolated and the form paints repeatedly.
- `m311-pdf-dump` + schema-27 process test — dump before writing, reload, and
  ship the persisted PDF image; page streams/raster and object graph equal the
  direct oracle, while `\pdflastximagepages`/colordepth start at zero like the
  C globals that pdfTeX does not dump.
- Negative gates: missing file, nonexistent page, invalid named destination,
  encrypted PDF, corrupt PDF, version errorlevel 0/-1/1, PTEX suppression,
  underscore names and obsolete pagebox warnings; all are typed, assert the
  source diagnostic, and leave no PDF.
- `scripts/pdf-page-fixtures.py` mechanically writes `pdf-inherited.pdf`.
  `pdf-text.pdf`/`pdf-named.pdf` are one-time pinned-pdfLaTeX test fixtures
  (their `.tex` sources are committed); `pdf-encrypted.pdf`/`pdf-corrupt.pdf`
  are inert negative assets. No fixture script runs in production or tests.

## Live evidence (2026-11-09)

- `cargo test -j1 -p lrs-vm -p lrs-kpse` at this slice is GREEN: 139 library,
  190 `pdf_shipout` gates (including the 11 new PDF-page gates + schema-27
  process gate), 13 format, 4 glyph-map, 2 trace-suite tests and 13 kpse
  tests; the 308 trace gates are unchanged.
- Fresh genuine format built exactly as fmtutil invokes pdflatex:
  `/tmp/lrs-vm-latex-fmt.nnyvOR/ours/pdflatex.lfmt`, 11,325,003 bytes,
  header `LRSFMT01` schema 27 (`0x1b`); pdfTeX 4.72 s, lrs-vm 8.62 s, both
  exit 0. It loads the 5,617-entry glyph map and resets runtime object/image
  tables (`actual_real_format_map_and_primitives` and
  `real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime` pass).
- Real `graphicx`+`xcolor`+`hyperref` article including PDF pages with
  `page=2`, `trim`/`clip`/`angle=90`, explicit width/height, a native PNG and
  JPEG, and `\colorbox`: both engines exit 0 with no `!` errors, the pass-2
  `.aux` SHA256 is identical
  (`09272726b6bcd93175bf0c45298a936362d70ab34e0bd87798585dcd7b0363fe`),
  and `scripts/pdf-verify.py` reports matching page count, MediaBox,
  normalized page streams and 144 dpi raster. The ignored
  `real_pdflatex_graphicx_pdf_pages_article_matches_gates` test passes against
  that oracle. Evidence: `/tmp/opencode/pdfarticle/`.

`pdf-fonts.py` remains the native-font gate; it cannot compare source-replaced
included font dictionaries because pdfTeX writes `/BaseFont`/`/Encoding` as
indirect replacement objects while this slice copies the source font
dictionary. The PDF-page tests instead compare extracted page text, copied
ToUnicode CMap streams and the 144 dpi raster against the pinned oracle.
