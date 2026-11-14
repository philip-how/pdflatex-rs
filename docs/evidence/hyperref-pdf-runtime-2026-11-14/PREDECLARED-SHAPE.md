# Predeclared accepted pre-first-shipout PDF runtime shape

Declared before the generic primitive fixture was run, from the measured
row-3 owners (2026-11-14, actual UTC after `20:31:36Z`).  This is a diagnostic
shape, not a production profile, capsule family, format change or public
support claim.  The implementation of the shape is the test-only
`capture_pdf_runtime` function in `diagnostic.patch`; every field outside it
returns a named refusal instead of being dropped.

## Accepted

- `PdfDocument` is `Some` and has **no committed pages** (`pages`,
  `pages_objects`, `current_pages`, `pages_created_for` empty) and **no PDF
  font resources** (`fonts`, `font_index` empty).  Its configured shell and
  the two freeze flags are captured.
- `ObjectStore` slots may be `Raw`, `Other`, or a reserved `Page` slot whose
  runtime body/`used`/`scheduled`/`rejected`/object-stream fields are all
  default.  A reserved page object is not a committed page; its persistent
  kind/identity is in `FormatState`.
- `ObjectStore` runtime is captured: stream level/enable/compression, named
  destinations, active object-stream container and member order, completed
  streams, write log, and per-slot body/`used`/`scheduled`/`rejected`/object
  stream membership.
- `PdfMetadata.catalog_toks` (as owned token references) and
  `PdfMetadata.catalog_openaction` only.
- `pdf_last_link` and the frozen `ImageConfig` (`major`, `minor`, `gamma`,
  `image_gamma`, `hicolor`, `apply_gamma`, `copy_fonts`).
- Pending PDF whatsits already represented by `FormatState`: `StartLink`,
  `Annot`, `Dest`, `EndLink`.  `StartLink`/`Annot` geometry must still equal
  `dimensions(width, height, depth)`; that is checked, not assumed.

## Explicit refusals (never silently discarded)

- Object slots of `Font`, `Form`, `XImage`, `Dest`, `Thread` or `Outline`
  kind; any non-default runtime on a reserved `Page` slot.
- Non-empty named-destination table or completed object streams; any
  out-of-subset write-log record is captured rather than refused, but pages
  and fonts behind it are refused by the document/font checks.
- `pdf_info`, `pdf_names`, `pdf_trailer`, `pdf_trailer_id`, outline entries,
  first/last/parent outline.
- `pdf_last_annot`, `pdf_last_x_pos`, `pdf_last_y_pos`, `pdf_retval`, last
  image page/depth counters, `warn_pdfpagebox = false`, transparent page
  group/written flag, page group value, shipping flag, current page height,
  aborted flag.
- Live color, graphics, regex or mark stores.
- Live PDF font cache, font attributes, font code bindings, font expansion
  or VF runtime.
- Live image table/bytes, imported-PDF cache, active form recursion or
  pending page object list, leader traversal.
- Any other PDF whatsit variant (`Literal`, `ColorStack`, `SetMatrix`,
  `Save`, `Restore`, `SavePos`, `RefObj`, `RefXform`, `RefXimage`, `Other`).
- `StartLink`/`Annot` geometry that no longer equals its scan-time
  dimensions (the format DTO reconstructs dimensions, so a mutated geometry
  is not representable).

## Fixed comparison rules

- Frozen environment: `env -i` with only `HOME`, `PATH`, `TMPDIR`,
  `SOURCE_DATE_EPOCH=1763000000`, `FORCE_SOURCE_DATE=1`.
- Native baseline, full roundtrip and State-only contrast run from the same
  absolute directory path, sequentially, with outputs removed between runs,
  so the log's path text is comparable.
- Full roundtrip must match the uninterrupted native run byte-for-byte for
  log, PDF and the single main aux.
- State-only contrast must have `pdf_doc = None`, no active stream, no
  catalog/openaction, `last_link = 0`, no image config, and must be recorded
  red if it differs.
- `RUST_MIN_STACK=64 MiB` is fixed for the helper process: the 8.1 MB
  combined snapshot overflowed the default test-thread stack during bincode
  decode/restore.  This is an environment requirement for the in-process
  test, not a runtime owner.
- No independent-process, fresh-Vm or fresh-Host resume claim.  No
  after-shipout, partial-PDF, filesystem-transaction or `.out` claim.
