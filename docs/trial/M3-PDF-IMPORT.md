# M3.11 native PDF-page inclusion (`\pdfximage`)

Status: implemented on `t3/pdf-import-font-replacement` on the isolated
checkout base `origin/tex-engine-trial` `2a98d43`, merged with the reviewed
page-inclusion feature `fcc7403` (base `97e9da9`, reviewed source `fe45ab1`).
Serialized schema **27** is unchanged.  The 2026-11-11 runtime source-document
lifetime correction adds the exact `PdfDocument` occurrence/`InObj` release
boundary below; it changes no output feature and needs no format rebuild.
This is ordinary unencrypted PDF-page
import: a real PDF object/stream parser, page-tree/effective-box/rotation
selection, lossless Contents decoding, and the selected page emitted as a
genuine Form XObject with copied resources, content streams, font programs,
nested XObjects and transparency. Default `\pdfinclusioncopyfonts=0` also
performs genuine embedded Type 1/Type 1C map replacement through
`pdftex.map`; `\pdfinclusioncopyfonts=1` copies the source program. It is not
output object streams, JBIG2, external rendering, general `\special`
handling or a full corpus claim.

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
- Page numbers use the real `/Pages` tree. Poppler `PageAttrs` semantics are
  ported for boxes: MediaBox and CropBox inherit up the tree, an invalid or
  all-zero local box leaves the inherited value in effect, and an absent
  MediaBox defaults to US Letter. The page's CropBox extents are clamped to
  MediaBox before selection; Bleed/Trim/Art are *not* inherited, each starts
  from the effective CropBox and a valid local box replaces it; finally
  `clipBoxes()` clamps every box to MediaBox. Descending boxes are swapped by
  `readBox`, so the selected origin is the lower coordinate and width/height
  stay positive. `/Resources` and `/Rotate` inherit; `PageAttrs` normalizes
  rotation modulo 360 (negative and >360 values included), and the
  normalized value drives both dimensions and the inclusion `/Matrix`.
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
  entries use `copyFont`: with the default policy an eligible indirect
  embedded Type 1 or Type 1C font is replaced (see the font policy below);
  every other entry is a copied font dictionary (or direct dict) with the
  original source program/descriptor/encoding/widths/CMap. `/ProcSet` names
  are copied verbatim; other resource values must resolve to a dictionary,
  otherwise the source warning is emitted and the entry ignored.
- A page `/Group` becomes one separate page-group object and the Form and Page
  refer to it. A later included PDF with a group on the same page copies its
  group inline and emits the source multiple-page-group warning unless
  `\pdfsuppresswarningpagegroup` is set.
- A single `/Contents` stream is copied byte-for-byte with `/Length`,
  `/Filter` and `/DecodeParms`; `/F` external streams are fatal. An array is
  decoded through the complete `/Filter` chain with per-filter `/DecodeParms`,
  concatenated with the source newline rule and re-compressed under the live
  `\pdfcompresslevel`. Decoders cover Flate, LZW, ASCII85, ASCIIHex and
  RunLength. ASCIIHex follows the source xpdf stream semantics (ASCII
  whitespace ignored, optional `>` terminator, odd final nibble padded with
  zero); RunLength uses literal/repeat runs and 0x80 EOD. An unfiltered stream
  is copied as content bytes; a present but undecodable/unsupported filter is
  a typed error, never permission to emit encoded bytes as unfiltered
  operators. Nested Form/Image XObjects, ExtGState, colour spaces,
  SMasks/transparency groups and CMap streams are copied through the same
  indirect-object graph.
- The source-object -> destination-object map is keyed by `(object number,
  generation)`, writes each destination object once per map lifetime, and is
  keyed by the exact resolved filename. Its lifetime is the source
  `PdfDocument`/`InObj` occurrence contract, described below; it is not a
  per-image cache and it is not retained for the whole job. Catalog/document-
  level data is not copied wholesale; only the page dictionary subset above
  and reachable resources are imported.

## Source document lifetime and copied-object reset

One runtime record per exact source filename (`find_add_document`,
`pdftoepdf.cc:186-226`) holds the parsed PDFDoc, the `InObj` map (source
object -> destination object), the pending queue, written flags,
`occurences`, and the release stat.  The state is runtime-only and keyed by
the same resolved name bytes `img_name` stores.

- Each `\pdfximage`/`read_pdf_info` and each `undumpimagemeta` row is one
  `find_add_document` read.  A new record starts at `occurences = 0`; every
  later read of the same name increments it.  `write_epdf` decrements once
  for each source Form actually written (the ximage object is written at most
  once).  `delete_image` runs after that write.
- In INI mode (`iniversion`, i.e. a format build or an `-ini` run without a
  loaded format) `deleteimage` returns before `epdf_delete`.  No source map is
  released, so all inclusions of a file keep one dictionary/Widths/Encoding/
  ToUnicode/Info identity and direct INI output shares it exactly.  This is
  why the reset-open and reset-released controls legitimately share.
- In a normal non-INI run, `epdf_delete` runs after each written Form.  When
  `occurences` becomes negative it calls `free_in_obj_list`: the copied
  dictionary, Widths, Encoding, ToUnicode, Info/group/other reachable objects
  are forgotten, while the parsed PDFDoc may be retained as the single
  `releasedDocument` for reuse.  Releasing another document deletes the
  previous released record.
- A released record is reused by `find_add_document` only when `stat` device/
  inode/mtime/size are unchanged; otherwise the old record is deleted and the
  file is reopened.  Reuse clears the released pointer and starts from the
  already-empty map.
- All entries read before the last outstanding write share the map.  A normal
  single-read/write/read/write sequence releases between the two writes, so
  the later inclusion allocates a fresh dictionary/Widths/Encoding/ToUnicode/
  Info graph.  Multiple entries declared before their writes (reset-open)
  share the same map and therefore the same resource identities.
- After a normal format load, `undumpimagemeta` reopens every dumped PDF image
  row, and each row is one read.  Counts are rebuilt from those source rows,
  never guessed from the image-table length, an output object count or a
  whatsits refcount.  The first write of a one-row source therefore releases
  its map immediately; a second inclusion after that starts a fresh map.
  This is the reset-minimal boundary that the ordinary loaded test pins.
- `FontProgramKey`/`FontDescriptorKey` caches (`ff_tree`/`fd_tree`) and the
  lazy `/BaseFont` name object are global and are never cleared by this
  reset.  A replacement font's descriptor/FontFile stay shared across source
  cycles (and with a native TFM face selecting the same program file), while
  each new source cycle gets its own font dictionary, Widths, Encoding and
  ToUnicode.  Native TFM font dictionaries remain `fo_tree`-scoped.
- The source persistent fields (filename, selected page, page-box code, group
  reference, counters such as `pdf_ximage_count`/`pdflastximage`) remain in
  the schema-27 image table.  Parsed handles, occurrence/release state, file
  stats, maps, queues and written flags are not dumped and are rebuilt at
  load as described.  No serialized layout or meaning changed.

## Embedded-font replacement policy

`fixed_inclusion_copy_font` is frozen from `\pdfinclusioncopyfonts` at the
source `check_pdfversion` point: the first PDF output object or the first
`read_pdf_info`, whichever happens first. Later changes do not affect that
run. The fixed value is a C global in pdfTeX and is not dumped; after a
format load the first PDF operation freezes the restored integer parameter
again. The schema-27 dump/load gate exercises exactly that recheck.

With value 0 (default), `copyFont` replaces a font only when all source
conditions hold: indirect font dictionary, `/Subtype /Type1`, `/BaseFont`
name, indirect `/FontDescriptor` dictionary with a `/FontFile` stream or a
`/FontFile3` stream whose `/Subtype` is `/Type1C`, and a map hit for the
BaseFont through `lookup_fontmap` (six-letter subset tag skipped). A map
entry whose program file is unavailable is not a hit and the source font is
copied. Everything else is copied verbatim; there is no substitution based
on a TFM name, glyph stream rewrite or warning-only fallback.

Replacement selection ports `mapfile.c`'s `ps_tree`, not the TFM index or a
HashMap iteration: the first map line per `(ps_name, slant, extend)` that
has an included Type 1 font file owns the PostScript link. A duplicate TFM
line returns from `avl_do_entry` before the PostScript link, so it cannot
introduce an alias; a duplicate PostScript link is ignored. `lookup_fontmap`
then checks the actual program file. If the first link's file is missing,
the source has no valid entry (later same-slant aliases are not in
`ps_tree`) and the embedded font is copied; there is no fallback to a later
available alias. Accepted entries have zero slant/extend because transformed
map lines remain an explicit unsupported profile; those flags are still part
of the typed identity keys so an unsupported transformation can never be
silently treated as an untransformed face.

A hit allocates a replacement font dictionary, `/Encoding` and descriptor
using the actual map program (PFB/PFA Type 1). The dictionary keeps the
source `/Widths`, `/ToUnicode`, `FirstChar`/`LastChar` and every other
non-replaced key, while `/BaseFont`, `/FontDescriptor` and `/Encoding` are
rewritten exactly like `copyFontDict`. The descriptor uses the source
`/StemV` only as fallback and takes FontBBox/metrics from the map program
(`fix_fontmetrics` supplies the source FontBBox fallback); `/Encoding` is
`epdf_write_enc`'s `/Differences` built from the source `Gfx8BitFont` code
to glyph-name mapping. Source base encoding priority is the font dictionary
`BaseEncoding`, then the embedded Type 1 program encoding or the Type 1C CFF
built-in encoding (with StandardEncoding gap fill), then StandardEncoding,
followed by `/Differences`. Type 1C is replaced by the map's Type 1 program,
as source `REPLACE_TYPE1C`. The local fixture map is ordinary `pdftex.map`
configuration; no package is patched and no `\pdfmapline` is required.

The replacement loader does not resolve the map entry's native `.enc` token.
Pinned `lookup_fontmap`/`epdf_create_fontdescriptor` validate the program
only; the imported encoding comes from the source font and the program's
builtin `/Encoding` is used for subsetting. A missing native `.enc` therefore
must not break an imported replacement, while a native TFM face using the
same map entry must still fail visibly. See
`docs/trial/M3-IMPORTED-FONT-ENCODING.md` for the source contract and gates.


This port full-embeds the map program (no subset tag, `/CharSet` or
re-encrypted CharStrings). That is the permitted full-embedding difference:
the selected face, source glyph names, source widths, ToUnicode and rendered
glyphs are the source contract, and the bold CMR10 -> CMBX10 fixture matches
page/form streams, extracted text, font identity/encoding/widths/CMap and the
144 dpi raster. With `\pdfinclusioncopyfonts=1`, or when no map hit applies,
the original source program/descriptor/encoding/CMap objects are copied and
shared exactly by the source reference identity.

Replacement object identity is shared per source font reference (the `InObj`
map), so repeated selections, pages and imports reference one font
dictionary/encoding. Descriptor, font-file and `/BaseFont` name objects use
explicit typed keys derived from the actual source map identity in the
runtime `FontCache`, matching the source global trees:

- `FontProgramKey` is the exact `<fontfile` token (`fm->ff_name`), matching
  `ff_tree`/`comp_ff_entry`. It is not the PostScript name, a canonical path
  or a program hash: two map aliases that spell the same file differently are
  distinct source programs, while repeated use of the same token shares the
  program object.
- `FontDescriptorKey` is that program key plus slant/extend, matching
  `fd_tree`/`comp_fd_entry`. Different files that carry the same
  `/FontName` therefore keep separate descriptors and FontFile objects; a
  native TFM font and an imported replacement that select the same map file
  legitimately share one descriptor/program. The indirect `/BaseFont` name
  object is the descriptor's lazy `fn_objnum` and is filled on first import
  use even if a native writer created the descriptor first.
- Native font dictionaries remain `fo_tree`-scoped by TFM name, independent
  of descriptor/program sharing. Imported replacement dictionaries remain
  per source font reference and keep their source `/Widths`, `/Encoding` and
  `/ToUnicode` even when their descriptor is shared. The caches are rebuilt
  after a format load and are never dumped; no schema/DTO layout changes.

The committed gates prove the source separation and sharing: first-link
duplicate selection and its reversed-order control, an unavailable first
program that copies the source font, same-file imported/native descriptor
and program sharing, distinct same-`FontName` programs in both
native/import orders, two source documents sharing one replacement program
while keeping their own Widths/Encoding/CMap, and two native TFM
dictionaries sharing a descriptor/program without sharing Widths. All
compare the pinned pdfTeX oracle at page/form stream, font identity,
encoding/Widths/CMap and 144 dpi raster level.

## Profile boundaries (explicit)

- Replacement is Type 1 and Type 1C only, matching `copyFont`; TrueType,
  CID-keyed CFF, transformed/no-embed map entries and non-Type1 formats are
  copied or rejected by the existing font-map parser, never silently
  substituted. Full program embedding is used instead of subsetting.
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

## Persistence and schema 28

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
after writing. Schema 28 rejects every header `0..=27` with
`has format version N, expected 28`; the DTOs remain exhaustive.  Schema 28
adds the serialized special-whatsit `late` flag; a typed `Special` node can
exist through the Rust API even when an old CLI format never defined
`\special`, and `#[serde(default)]` is not a bincode layout migration.

The runtime `PdfDocument` records, parsed documents/bodies, `InObj` maps,
pending queues, written flags, `occurences`, release stats, descriptor/
program/name caches and map-file state are runtime-only. `fixed_inclusion_copy_font`
is not persisted: like the C global, it is recomputed when the reloaded
engine first checks `pdfversion`, from the restored integer parameter. The
dumped image record keeps the source file name, selected page and page-box
code; the file is reopened at load and replacement is resolved at the next
write.  `ImageStore::from_table` registers exactly one read per dumped PDF
row (the `undumpimagemeta` `read_pdf_info` calls), so `SourceCache` starts
with the source occurrence counts and empty maps, not a guessed count from
the image table.  The combined special/regex candidate changes the
serialized layout (special `late`) and bumps the format to schema 28, so a
fresh genuine format is required; the retained schema-27 format is rejected
with the clean expected-28 diagnostic.  The replacement gate builds a
format after `\pdfximage` with the fixed value 0, changes the parameter to 1
before `\dump`, reloads, and proves the reloaded write copies the source face
while `LAST=1/P=0/D=0`; its page/raster matches the direct `copyfonts=1`
oracle.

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
  raster and the copied group/resource objects match the pinned oracle; only
  conventional-xref object numbers differ from the oracle's compressed
  object-stream numbering, while font identity, encoding, CMap and glyphs
  follow the replacement policy below.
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
- `m311-pdf-filters` — a two-page mechanically generated source: page 1 has
  a Contents array with separate ASCIIHex, RunLength and
  `/ASCII85Decode /FlateDecode` (array DecodeParms) streams; page 2 has a
  single ASCIIHex stream copied with its source `/Filter`. Exact decoded Form
  bytes, page/Form raster and the absence of leaked hex bytes are gated.
- `m311-pdf-boxes` — MediaBox/CropBox intersection and clamping, descending
  normalization, local Trim/Art boxes clipped to MediaBox, and default
  Trim/Art=Bleed=Crop; exact BBoxes and raster are gated.
- `m311-pdf-negrot` — source `/Rotate -90`, `630` and `270` all produce the
  normalized 270 inclusion matrix `[0 1 -1 0 80 0]`; the direct oracle also
  confirms dimensions swap.
- `m311-pdf-fontlocal` — `pdf-fontsource.pdf` embeds CMR10 with the installed
  default map; unchanged `m311-pdf-fontlocal.d/pdftex.map` maps source
  `CMR10` to `CMBX10`/`cmbx10.pfb`. The gate checks extracted text/CMap,
  actual `/Encoding /Differences`, descriptor/program identity CMBX10, source
  widths and the 144 dpi bold-glyph raster.
- `m311-pdf-fontcopy` — the `\pdfinclusioncopyfonts=1` control with the same
  local map; CMR10 program/descriptor/encoding are copied and no CMBX10
  substitution appears. `pdf_font_replacement_policy_is_rechecked_after_schema27_load`
  builds a format at fixed 0, changes to 1 before `\dump`, reloads, and
  matches this direct copy oracle.
- `m311-pdf-fontnative` — a replaced imported CMBX10 font and a native
  `cmbx10` TFM font in one document reference the same descriptor and
  FontFile object, mirroring the source `fd_tree`/`ff_tree`, with matching
  text/raster.
- `m311-pdf-fontdup` — an ordinary duplicate PostScript map name
  (`cmr10 CMR10 <cmr10.pfb`, `other CMR10 <cmbx10.pfb>`). Six process runs
  must all select the first source program, keep stable descriptor/FontFile/
  Widths object numbers, and match the oracle raster; the old unordered-map
  code alternated faces.
- `m311-pdf-fontdup2` — the same map with the two lines reversed: the first
  source link is now CMBX10, proving selection follows file order rather than
  a sorted or fixed preference.
- `m311-pdf-fontmiss` — the first PostScript link's program file is missing
  and the later same-name alias exists. Pinned `lookup_fontmap` has no valid
  entry, so the subset-tagged source program/descriptor is copied; selecting
  the later alias is a regression.
- `m311-pdf-fontname` / `m311-pdf-fontnameswap` — imported CMR10 replaced by
  `cmr10.pfb` plus native `cmbx10` mapped to `boldalias.pfb` (a real cmbx10
  program whose clear `/FontName` is changed to `/CMR10`). The two faces keep
  distinct descriptors and FontFile objects with the same PostScript name,
  in both imported-then-native and native-then-imported order; actual
  program lengths, BBoxes, source encoding/Widths and the 144 dpi raster are
  asserted.
- `m311-pdf-fontmulti` — two independent source documents both embedding
  CMR10 plus a native boldalias face. Both imported fonts share the
  cmr10.pfb descriptor/program, but keep their own source Widths, Encoding
  and (for `pdf-text.pdf`) ToUnicode CMap; the native same-name face remains
  separate.
- `m311-fontfileshare` — native `cmr10` and `cmbx10` TFM names both map to
  `cmbx10.pfb`: they keep distinct font dictionaries and Widths arrays but
  share one descriptor and FontFile object, separating `fo_tree` dictionary
  identity from `fd_tree`/`ff_tree` identity.
- `m311-pdf-lifetime` — the source-document lifetime control: two source
  files (`pdf-fontsource.pdf`, two pages of `pdf-text.pdf`), a native
  `cmbx10` face, and a boxed/loading companion test.  The direct INI fixture
  proves every pdf-text Form shares one dictionary/Widths/Encoding/CMap
  while descriptor/FontFile are shared with the native face.  The ordinary
  loaded test build/dumps the boxed fontsource image, ships it, then includes
  pdf-text page 1 and page 2 with the reset-minimal sequence.  It requires
  the old page-1 Form to keep its dictionary and the later page-2 Form to
  allocate a fresh dictionary/Widths/Encoding/ToUnicode, while all
  descriptors/programs (including native) stay shared.  `pdf-verify.py` and
  `pdf-fonts.py` still compare the loaded output with the direct oracle, so
  page boxes/streams/raster/CMap semantics cannot hide the structural reset.
  Unit tests `pdf::import::lifecycle_tests` pin the cache transitions for
  open sharing, INI never-release, release at zero, released reuse and
  changed-file reopen.
- `m311-pdf-fontcff` / `m311-pdf-fontcffcopy` — an ordinary Type 1C source
  (raw CFF from a TeX Live OTF). The mapped case proves CFF charset/encoding
  names are extracted and the local map replaces the program with CMBX10;
  the `CffFixtureFace` BaseFont is absent from the map, so the unmapped case
  copies the Type1C program and raster without substitution.
- Negative gates: missing file, nonexistent page, invalid named destination,
  encrypted PDF, corrupt PDF, version errorlevel 0/-1/1, PTEX suppression,
  underscore names and obsolete pagebox warnings; all are typed, assert the
  source diagnostic, and leave no PDF.
- `scripts/pdf-page-fixtures.py` mechanically writes `pdf-inherited.pdf`,
  `pdf-rotations.pdf`, `pdf-filters.pdf`, `pdf-boxes.pdf` and
  `pdf-negrot.pdf`. `pdf-text.pdf`/`pdf-named.pdf`/`pdf-fontsource.pdf` are
  one-time pinned-pdfLaTeX test fixtures (their `.tex` sources are committed);
  `pdf-fontsource-cff.pdf`/`pdf-fontsource-cffcopy.pdf` are one-time pinned
  CFF test documents; `pdf-encrypted.pdf`/`pdf-corrupt.pdf` are inert negative
  assets. No fixture script runs in production or tests.

## Live evidence (2026-11-11)

- Source lifetime/reset correction at this HEAD: the retained ordinary
  `reset-minimal` reproducer (dumped boxed `pdf-fontsource.pdf`, reload, ship
  it, include `pdf-text.pdf` page 1 beside it, then page 2 beside the already
  included page 1) now matches the pinned pdfTeX graph.  Oracle page fonts
  are `(9,d7,p30,W10,E8)`; `(9,d7,p30,W10,E8)` plus
  `(18,d7,p30,W19,E17,CMap20)`; `(18,...,W19,E17,CMap20)` plus
  `(27,d7,p30,W28,E26,CMap29)`.  Candidate uses destination numbers
  `(12,d9,p7,W11,E10)`, `(12...)` plus `(21,d9,p7,W19,E18,CMap20)`,
  `(21...)` plus `(30,d9,p7,W28,E27,CMap29)`.  The partition (shared old
  Form, fresh later Form, shared descriptor/program) is identical; all runs
  exit 0 with no `!` errors and `pdf-verify.py`/`pdf-fonts.py` pass.
  Reproducer and logs: `/tmp/pdf-rereview-8628/reset-minimal/`.
- The direct INI controls `reset-open`, `reset-released` and `reset-three`
  still share one source dictionary/Widths/Encoding/CMap in both engines
  (INI `deleteimage` never releases).  The loaded and direct roundtrip
  repros match their respective oracle partitions: loaded allocates a fresh
  page-2 pdf-text dictionary, direct INI keeps the shared identity.
- Full local suite at this HEAD: `cargo test -j1 -p lrs-vm -p lrs-kpse`
  GREEN with 143 library tests (two new lifecycle-cache unit tests), 206
  `pdf_shipout` gates (the three new lifetime tests), 13 format, 4 glyph-map,
  4 driver, 2 trace-suite tests, 12 kpse library tests and 1 kpse oracle
  test.  Log: `/tmp/opencode/lifecycle-full-tests.log`.
- The retained genuine schema-27 format
  `/tmp/lrs-vm-latex-fmt.9BYfst/ours/pdflatex.lfmt` still loads with its
  5,617-entry glyph map and resets runtime object/image/font caches;
  `actual_real_format_map_and_primitives`,
  `real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime` and
  `real_pdflatex_graphicx_pdf_pages_article_matches_gates` pass at this HEAD
  with `/tmp/opencode/pdfarticle/oracle.pdf`.  No format rebuild was needed
  because the lifetime state is runtime-only.  Log:
  `/tmp/opencode/lifecycle-realfmt.log`.

## Live evidence (2026-11-10)

- `cargo test -j1 -p lrs-vm -p lrs-kpse` at this slice is GREEN: 141 library,
  203 `pdf_shipout` gates (the reviewed page-inclusion suite plus the filter,
  effective-box, negative-rotation, Type1/Type1C replacement, copyfonts,
  duplicate-map, same-name/different-program, multi-document and native
  dictionary/descriptor sharing gates), 13 format, 4 glyph-map, 2 trace-suite
  tests, 12 kpse library tests and 1 kpse oracle test; the 308 trace gates are
  unchanged. Log: `/tmp/opencode/fix-fontcache-final-tests.log`; the focused
  PDF suite is `/tmp/opencode/pdf-shipout-new.log`.
- The shared-identity correction was rechecked against the retained ordinary
  repros: six `mapdup` process runs and the `sharing` same-`FontName` case
  match their pinned pdfTeX oracles on page/form streams, font
  identity/Widths/Encoding/CMap and 144 dpi raster. The four earlier
  filter/box/rotation/replacement proofs still match. Evidence:
  `/tmp/opencode/fix-fontcache-evidence/`.
- Fresh genuine format built exactly as fmtutil invokes pdflatex:
  `/tmp/lrs-vm-latex-fmt.9BYfst/ours/pdflatex.lfmt`, 11,325,003 bytes
  (SHA256 `0ed47e3515ce53ae777051a7ae01743cbf3f2465d586921ff0efc99804a56d4f`),
  header `LRSFMT01` schema 27 (`0x1b`); pdfTeX 4.71 s, lrs-vm 8.32 s, both
  exit 0. It still loads the 5,617-entry glyph map and resets runtime
  object/image/font caches (`actual_real_format_map_and_primitives` and
  `real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime` pass);
  the runtime identity keys required no persistent layout change or rebuild.
- Real `graphicx`+`xcolor`+`hyperref` article including PDF pages with
  `page=2`, `trim`/`clip`/`angle=90`, explicit width/height, a native PNG and
  JPEG, and `\colorbox`: both engines exit 0 with no `!` errors, the pass-2
  `.aux` SHA256 is identical
  (`09272726b6bcd93175bf0c45298a936362d70ab34e0bd87798585dcd7b0363fe`),
  and `scripts/pdf-verify.py` reports matching page count, MediaBox,
  normalized page streams and 144 dpi raster. The ignored
  `real_pdflatex_graphicx_pdf_pages_article_matches_gates` test passes at
  this HEAD against `/tmp/opencode/pdfarticle/oracle.pdf`. Evidence:
  `/tmp/opencode/pdfarticle/`.

`pdf-fonts.py` remains the semantic font gate. For copied fonts it compares
the source identity/widths/encoding/CMap; for replaced fonts it compares the
map-selected BaseFont (subset tag stripped), source FirstChar/LastChar/Widths,
the `epdf_write_enc` Differences and the copied ToUnicode CMap. The
replacement tests additionally assert the descriptor/program face and the
actual 144 dpi glyph raster, so equal extracted text alone is not accepted.
