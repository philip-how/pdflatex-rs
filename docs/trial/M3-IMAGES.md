# M3.10 native PNG/JPEG Image XObjects

Status: implemented on `t3/cli-recovered-error-status` as isolated
commits on top of reviewed `7c1a924` (the CLI recovered-error status fix,
then this image slice).  Serialized schema **26**.  This is the first native
image slice: real `\pdfximage`/`\pdfrefximage` and the actual source image
query family, PNG/JPEG Image XObjects, page/form resources, alpha SMasks and
write-once object lifetime.  It is not PDF-page import, JBIG2, object
streams, external renderers, general specials or the rest of the M3 profile.

Source references are the authoritative `.spec/pdftex.web` SHA256
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`,
and the pinned live pdfTeX 1.40.29 C sources `writeimg.c`, `writepng.c`,
`writejpg.c` and `image.h` from the same release.  The cached
`pdftex2026.web` is a different file and was not used.  This slice does not
reuse the old `lrs-layout` image policy, `LayoutResult` writer, calibration
constants or external-renderer fallback.

## CLI status checkpoint (separate first commit)

Pinned pdfTeX maps `history >= error_message_issued` to a non-zero process
status.  `Vm::exit_failure()` now exposes that contract and the CLI uses it.
A recovered TeX error (huge page/form, mismatched math, undefined control
sequence, color-stack recovery, `\showthe`, ...) exits **1** but still runs
the normal cleanup and writes the valid later PDF.  Warnings and a spotless
history exit 0; fatal PDF errors still exit 1 and discard the file.  The
PDF tests use explicit `run_recovered` assertions for intentional recoveries;
`run_ok`/`run_clean` remain strict positive gates.

## Primitives and source contract

- Extension codes (`pdftex.web:33776-33777`): `\pdfximage` 13 and
  `\pdfrefximage` 14, immediately after the form codes 11/12.
- `last_item` codes (`:9823-9829`): `\pdflastximage` 9,
  `\pdflastximagepages` 10 and `\pdflastximagecolordepth` 15.
  `\pdfximagebbox` is convert code 25 in the source's convert numbering
  (`:10838`; this port's base is 7, hence internal code 32).  All are genuine;
  see `PRIMITIVES.md`.
- `\pdfximage` scans in this order: `<rule spec>` (`width`, `height`,
  `depth` in any order), expanded `attr <general text>`, one of
  `named <general text>` or `page <int>`, `colorspace <int>`, a PDF page-box
  keyword (`mediabox`/`cropbox`/`bleedbox`/`trimbox`/`artbox`), then the
  expanded file-name text.  `attr` is rendered as bytes only at image-object
  write time.  The file name is kept as exact bytes; it is never decoded
  through UTF-8.
- `scan_image` increments `pdf_ximage_count`, allocates the
  `obj_type_ximage` object before reading, appends the source `image_array`
  entry, calls `read_image`, then `scale_image`.  `\pdflastximage` is set
  only after a successful read/scale.  A failed read is the source
  `pdftex_fail` and produces no PDF.
- `scale_image` is ported exactly: resolution >65535 is reset to zero with
  `too large image resolution ignored`; zero/too-small resolutions use
  `\pdfimageresolution` (default 72) or the 72dpi fallback; anisotropic
  x/y resolutions and explicit `width`/`height`/`depth` combinations use
  `ext_xn_over_d` (`one_hundred_inch`/`one_bp`) with source rounding and
  inferred aspect ratio.  Sources with explicit dimensions predate the
  image dpi; the exact `SIZE=...` oracle lines are in `m310-res`.
- `\pdfrefximage <int>` validates `obj_type_ximage` and stores the object
  number plus the scanned width/height/depth in the whatsit.  Horizontal
  and vertical lists are legal and use the source cursor advances;
  `hpack`/`vpack`/line breaking see the source `pdf_width` words.
- `\pdfximagebbox` on a raster image prints `0.0pt` for parameters 1..4,
  exactly like the source (`is_pdf_image` false).  Invalid object/parameter
  is the source fatal.

## PNG profile (`writepng.c`)

- Header/type detection is source-exact: PNG signature wins over extension;
  otherwise `.png`; short headers fail `reading image file failed`; unknown
  types fail `unknown type of image`.
- `read_png_info` metadata: width/height, pHYs converted with
  `round(0.0254 * pixels_per_meter)` only when the pHYs unit is metres,
  colour class/ProcSet flags, and the png bit depth used by
  `\pdflastximagecolordepth`.  Explicit alpha channels allocate the shared
  `transparent_page_group` object when the PDF version is >= 1.4.
- Gray/RGB non-interlaced images with no transformations and no gAMA (or
  gAMA=1.0) use the source **PNG copy** path: the IDAT bytes are copied
  verbatim with `/Filter/FlateDecode` and
  `/DecodeParms<</Colors .../Columns .../BitsPerComponent .../Predictor 10>>`.
  The log prints ` (PNG copy)`.
- Other PNGs are decoded and re-encoded as raw unfiltered rows, matching
  `write_png`:
  - gray, RGB, palette (indexed `/DeviceRGB` palette object), and
    gray/RGB alpha; 1/2/4/8/16-bit where the source supports them;
  - Adam7 interlace is deinterlaced to source row order;
  - `tRNS` converts palette/gray/RGB to an alpha path; explicit alpha
    splits the SMask bytes (`png_set_strip_16` high-byte behaviour);
  - below PDF 1.5 `fixedimagehicolor` is forced to zero, so 16-bit images
    are stripped to high bytes exactly as the pinned engine does;
  - `\pdfimageapplygamma=1` is a **visible unsupported boundary** in this
    slice; the default 0 and gAMA copy/non-copy behaviour is implemented;
  - alpha/SMask streams set the shared transparency page group and page
    `/Group`; the group object is written once.
- Palette objects and SMasks are real indirect objects with valid refs and
  exact source allocation points.  They are never empty placeholders.

## JPEG profile (`writejpg.c`)

- `\xFF\xD8` header and `.jpg`/`.jpeg` fallback; the file is parsed for
  SOF0/1/2/3 (progressive DCT allowed above PDF 1.2), bits per component,
  width/height and component count.  Unsupported differential/lossless SOFs
  fail `unsupported type of compression`; component counts other than
  1/3/4 fail with the source colour-space diagnostic.
- JFIF APP0 reads units (ppi or px/cm truncated `*2.54`) and mirrors a
  single zero axis; Exif APP1 reads TIFF x/y resolution and unit tags.
- The **entire JPEG file is preserved byte-for-byte** as `/DCTDecode`
  payload.  There is no re-encoding.  Gray/RGB use `/DeviceGray`/
  `/DeviceRGB`; CMYK uses `/DeviceCMYK` plus
  `/Decode [1 0 1 0 1 0 1 0]`; an explicit `colorspace` reference replaces
  the generated colour space exactly as the source does.

## Placement, resources and ownership

- `out_image` emits the source `q`/scale/translate `/Im<obj_info> Do`/`Q`
  block.  Raster scale factors use `ext_xn_over_d(width, 10^6, 100bp)` and
  `pdf_print_real(...,4)`; positions use the frozen page decimal digits.
- Page and form resource dictionaries append `/Im<count> <object> 0 R` in
  first-reference order and deduplicate by object.  ProcSet flags are
  accumulated per page/form (`/ImageB`, `/ImageC`, `/ImageI`) from the
  source image colour classes.
- Pending images are written after raw objects and before pending forms,
  exactly at `<Write out pending images>`; nested forms get their own
  page/form-local image lists.  Image objects are written once.  Repeated
  page references, copied boxes, leader replicas and forms paint the same
  object without re-emitting it.
- A form that owns an image keeps that image out of the page-level
  `/XObject` list; a page that references both a form and its image keeps
  both entries.  This is proven by `m310-images-forms` (copied box,
  leaders, `\pdfsetmatrix`, color stack, two pages, nested form resources).
  The Page `/Group` value is captured at traversal time, before form output;
  an alpha image used only inside a form does not leak a group into the
  enclosing page (`m310-alpha-form`).
- Runtime file bytes are dropped after the image object is written, like
  `delete_image`; the source metadata/queries remain.  The shared
  transparent page group is a real object in the persistent object table.

## Persistence and schema 26

- `State.pdf_images` is the persistent source `image_array`:
  exact resolved filename bytes, kind, colour class, width/height,
  x/y resolution, pages, `colorspace_ref` and `group_ref`; the table also
  keeps `pdf_ximage_count` and `pdf_last_ximage`.  Runtime decoded pixels
  and file handles are deliberately absent (`dumpimagemeta` does not dump
  them).
- `PdfObjectKind::XImage` slots persist the image-table index, scanned
  width/height/depth and expanded attr `TokenRef`.  `PdfWhatsit::RefXimage`
  persists the object number and scanned dimensions.  No rendered
  dictionary/stream bytes or `Rc`/process pointers are serialized.
- Load runs the source `undumpimagemeta` equivalent: every file is located
  and reopened, metadata is refreshed from the current file, and missing
  or type-changed files are typed `bad format data ...` failures before any
  page can use them.  This is the observable source reopen behaviour
  (`m310-image-changed`).
- `validate_image_graph` checks every XImage slot's positive source
  counter, live image-table index and every `\pdfrefximage` in the whole
  restored arena.  Corrupt persisted references fail load, never panic.
- Dump/load **before writing** ships the exact oracle object graph.  Dump
  **after writing** is valid for images (unlike form boxes): the source
  dumps metadata and undump reopens the files, so the reloaded run rewrites
  the same objects; `m310-dump` pins both cases, including an alpha image's
  shared page group.
- Schema 26 rejects every header `0..=25` with
  `has format version N, expected 26`.  The DTOs are exhaustive across
  image kinds and ximage/reference forms.

## Unsupported first-slice boundaries (visible)

- PDF page import is **not implemented**.  A `%PDF-` header or `.pdf`
  extension fails visibly with `PDF page import is not implemented in this
  image-only slice`; no external renderer, `lopdf` page import or fake image
  handle is used.  This is the next blocker, not a silent fallback.
- JBIG2 image inclusion is a visible boundary (its magic/extension is
  recognised and rejected).
- `\pdfimageapplygamma=1` is a visible boundary for PNG.  `\pdfimagegamma`
  without apply-gamma does not alter pixels, matching the default source
  path; the default `\pdfimagehicolor`/`\pdfimageresolution` knobs are
  implemented.
- Palette+tRNS below PDF 1.4, PDF page boxes/named-page selection for
  raster files and PDF-specific `\pdfximagebbox` origins are later/fallback
  cases; raster pageboxes are parsed but have no effect, source-compatible.
- Object streams/`\pdfobjcompresslevel` parity, threads, structure
  destinations, general `\special`, VF/TTF/PK/subsetting, runtime map
  changes and broad M3/corpus acceptance remain later layers.

## Oracles and tests

`cargo test -p lrs-vm --test pdf_shipout` now runs **178** tests; the
library suite is **139** and the complete targeted check
`cargo test -j1 -p lrs-vm -p lrs-kpse` is GREEN.  Committed pinned pdfTeX
1.40.29 fixtures under `crates/lrs-vm/tests/pdf/` and `tests/pdf/oracle/`:

- `m310-png` — exact object graph/streams/raster for gray/RGB/palette/
  tRNS/alpha/1-bit/16-bit/interlaced PNGs, 2-bit packed palette, pHYs
  copy paths, `/SMask`, page `/Group` and ImageB/C/I ProcSets.  The test
  additionally asserts the actual decoded RGB/interlaced/palette/SMask
  pixel bytes (not just a raster comparison).
- `m310-res` — exact `\showbox` sizes for default 72dpi, pHYs 72dpi,
  anisotropic 72x144dpi, JPEG natural/JFIF-144dpi/Exif-96dpi, `px` unit via
  `\pdfpxdimen`, explicit width,
  height+depth, width+depth and all three; `\pdfimageresolution`; an
  expanded `attr` (`/Interpolate true`).
- `m310-hicolor`/`m310-hicolor-off` — PDF 1.5 16-bit PNG keeps
  `/BitsPerComponent 16` and the PNG-copy predictor with the default
  `\pdfimagehicolor=1`, while the explicit 0 strips to high bytes.
- `m310-vlist` — a direct image whatsit in a vertical list uses the source
  height+depth cursor advance and paints the same object.
- `m310-alpha-form` — a form-only transparent image does not leak its
  page group into the enclosing page, while a direct alpha reference sets
  it, matching the source page-object write point.
- `m310-trns` — grayscale 1-bit and RGB `tRNS` conversion to source
  SMask paths, including libpng full-range sub-byte gray expansion.
- `m310-jpeg` — gray/RGB/CMYK/JFIF-resolution/Exif-resolution/progressive JPEG, exact
  `/DCTDecode` bytes for every asset, CMYK Decode array, graph/raster.
- `m310-images-forms` — copied image box, leader repeats, page/form
  resource isolation, nested form-with-image resources, `\pdfsetmatrix`,
  color stack and two pages.
- `m310-colorspace` — raster `page`/`cropbox` grammar and an explicit
  colour-space object reference written through `\pdfrefobj`.
- `m310-dump` — source image table schema-26 dump/load before and after
  writing, alpha page group, exact object graph.
- Negative tests: missing/corrupt/truncated files, PDF/JBIG2 boundaries,
  invalid `\pdfximagebbox`, invalid `\pdfrefximage`, DVI mode and
  apply-gamma; all are typed and leave no PDF.
- `image_format_load_reopens_a_changed_file` replaces a dumped PNG and
  proves load uses the new palette/pixels while keeping the dumped TeX
  box dimensions.

The independent `scripts/pdf-verify.py` checks page count, every MediaBox,
decompressed page/form streams and the same-renderer 144dpi RGB raster;
`scripts/pdf-fonts.py` covers font identity/encoding/widths/ToUnicode for
the package article.  `scripts/pdf-image-fixtures.py` mechanically generates
all PNG/JPEG bytes (no downloaded/AI image).  `scripts/pdf-oracle.sh`
regenerates oracles with pinned pdfTeX only; tests never invoke it.

## Fresh real format and graphicx evidence

A fresh genuine schema-26 format was built exactly as fmtutil invokes
pdflatex:

```sh
KEEP=1 LRS_VM=$PWD/target/release/lrs-vm scripts/vm-latex-fmt.sh none
```

- work dir `/tmp/lrs-vm-latex-fmt.8znikW`; `ours/pdflatex.lfmt`
  11,325,003 bytes, header `LRSFMT01` schema 26;
- pdfTeX 4.72 s, lrs-vm 8.42 s, both exit 0; normalized logs differ first
  at the known dump-statistics/filename tail (1,439 vs 1,457 lines), not in
  loaded content;
- the ignored `actual_real_format_map_and_primitives` and
  `real_pdflatex_format_preserves_glyph_map_and_resets_object_runtime`
  gates pass: 5,617 glyph-map entries (5,404 Numeric, 213 RawHex, 953
  `tfm:` keys), fresh runtime image/object tables.

With that format, a real `article` using `graphicx`, `xcolor` and `hyperref`
includes PNG and JPEG files with `width`, `height`, `angle`, `trim` and
`clip`; both passes exit 0 with no `!` errors, the pass-2 `.aux` is
byte-identical to pinned pdfLaTeX, and page MediaBox, streams, 144dpi raster
and fonts/CMaps match the oracle (`/tmp/opencode/gx`; committed ignored gate
`real_pdflatex_graphicx_images_article_matches_gates`).

## Next blocker

PDF/bitmap page import: a bounded PDF object/stream parser, page-tree and
box selection, imported page resources/fonts/transparency groups, and
encryption handling.  Until that exists, `page=`, `named` and PDF page-box
selection remain parse-only grammar for raster files and any `%PDF-` input
fails visibly.  There is no claim of full `graphicx` image parity beyond the
genuinely supported PNG/JPEG features above.

## Focused review correction

Initial image detection follows a recognized header before the filename
extension. The suffix is only a fallback. Saved-format reload separately
validates the stored image kind; header-priority does not disable changed-file
validation. The live `m310-header-detection` oracle paints a PNG named .jpg and
a JPEG named .png. The PDF-import boundary test uses a tracked rules PDF,
not an ignored local asset. Ordinary rendering/CLI review evidence is under
/tmp/image-review-09b5; malformed/adversarial validation was outside that review.
