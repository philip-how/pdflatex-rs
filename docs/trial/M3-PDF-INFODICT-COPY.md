# M3 imported-PDF Info dictionary copy fidelity

Status: fixed on `t3/pdf-import-copy-fidelity` (code/test head `dedce92`),
branched from trial `56676c3`.  The change makes the PDF reader select the
object-stream revision named by the merged cross-reference table.
It adds no date-key branch, no replacement string/value hack and no new PDF
parser.  The actual DenseNet pilot case now passes the strict gate, stream
target and every-pass auxiliary comparison.

## First divergence

The source figure is unmodified:

```
pilot-sources/1608.06993/figures/denseNet.pdf
SHA256 fc2bf5d4a4e238674da6e996f8e28cddc3bc17333e779f7e9bf4d254cf8c2b8a
```

The reference, prepared and candidate trees all contained that identical file
hash before the failing pilot run.  The source is a linearized PDF 1.5 with
incremental updates.  Its trailer selects object 9 as `/Info`:

- The final xref stream at offset 87180 (`38 0 obj`) has
  `/Index [2 1 9 1 12 1 37 2]`; object 9 is
  `Compressed { container: 37, index: 0 }`.
- Object stream 37 at offset 86898 contains object 9 with
  `/CreationDate (D:20160819212327-04'00')` and
  `/ModDate (D:20160819212342-04'00')`.
- An older xref section at offset 82817 (`5 0 obj`) also mentions object 9,
  as `Compressed { container: 4, index: 0 }`.
- Object stream 4 at offset 82541 contains a stale object 9 whose
  `/ModDate` is the same as its `/CreationDate`
  (`D:20160819212327-04'00'`).

poppler/xpdf fetch the final xref-selected container 37.  Vendored lopdf
0.38.0 instead collected objects from every object stream in ascending
container-number order and kept the first one (`or_insert`), so container 4's
stale object 9 won.  The old candidate's Form `/PTEX.InfoDict` therefore had
`ModDate = CreationDate`; pinned pdfTeX had the real `ModDate`.  The first
divergence is the reader's object-stream selection, before
`pdftoepdf.cc`/`import.rs` copying.  There is no date-specific code on either
side.

Evidence from the old binary and failing pilot:
`.../pilot-run-3/1608.06993/candidate/main.pdf` form `(89, 0)`,
`/PTEX.InfoDict (163, 0)` versus reference form `(90, 0)`.

## Source contract

- `pdftoepdf.cc:write_epdf` gets `doc->getDocInfoNF(&info)`, requires an
  indirect Info object, emits `/PTEX.InfoDict <n> 0 R`, and queues it through
  `addOther`.
- `copyObject` preserves indirect references (`<n> 0 R`) and writes literal
  strings with `(`/`)`/`\` escaping and octal bytes, or a hex string when the
  source string contains a NUL.  `writeRefs` writes each queued source object
  once; `write_epdf` then frees the per-document `InObj` map under the
  reviewed lifetime rules.
- PDF 32000-1:2008 §7.5.7/§7.5.8 makes the xref stream entry authoritative
  for a compressed object: its container number and index select the object.
- Canonical `pdftex.web` SHA256
  `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
  is unchanged.  No calendar/date parsing or conversion occurs.

## Fix

Narrow MIT-licensed vendor patch in `vendor/lopdf/src/reader.rs`,
`load_objects_raw`: each object parsed from an `ObjStm` is tagged with its
container number; after all streams are read, an object is inserted only when
the merged xref table's `Compressed { container, .. }` entry names that same
container.  Objects with no compressed xref entry keep upstream's
add-if-absent behavior.  `vendor/lopdf/LATEX-RS-PATCH.md` records the exact
diff, upstream checksum/license and the earlier f64 precision patch.

`crates/lrs-vm/src/pdf/import.rs` did not need a semantic change: its
`copy_reference`/`write_references` queue already preserves the Info
indirection and its `copy_string` already preserves literal/hex source bytes.

## Tests and evidence

New additive fixture `crates/lrs-vm/tests/pdf/assets/pdf-infodict.pdf`
(1161 bytes, SHA256 `fe1eabb7...`) deliberately mirrors the DenseNet shape:
two object-stream revisions of object 9, with the later xref selecting a
distinct indirect `/ModDate (D:20020202000000Z)` while the stale revision says
`D:20010101000000Z`.  It also carries `/CreationDate` as a direct string,
non-ASCII literal bytes (`Subject` = `caf\351 direct`) and a NUL-containing
hex string (`Keywords` = `<00ff007f40>`).  `scripts/pdf-infodict-fixture.py`
regenerates it without pdfTeX.

- Unit `pdf::import::lifecycle_tests::source_document_selects_the_xref_object_stream_revision`
  proves the reader returns object 9 from container 37, including the
  indirect ModDate and raw bytes.
- Oracle fixture `m311-pdf-infodict` imports that source twice around the
  existing `pdf-text.pdf` (stream/font/CMap control).  Its committed oracle is
  pinned pdfTeX output (`f5d8cf7e...`).  The test compares candidate and
  oracle Info dictionaries semantically, then requires the exact source
  bytes, indirect ModDate, distinct dates and both repeated Forms.
- `pdf_import_info_dictionary_survives_format_reload_and_repeated_inclusion`
  dumps a schema-32 `.lfmt`, reloads it and writes two Forms; both keep the
  selected source bytes after the source-document reset/reload path.
- `released_source_keeps_the_latest_xref_selected_info_dict` exercises the
  ordinary `SourceCache` release/reopen cycle and rechecks the selected
  indirect ModDate after `free_in_obj_list`.
- Existing `pdf_pages_from_compressed_xref_object_streams_are_real_form_xobjects`,
  `pdf_copied_real_precision_matches_pinned_pdftex`, the direct/loaded
  lifetime tests and the full PDF suite still pass unchanged.  Existing
  oracles are byte-exact; no existing golden or normalizer changed.

Commands:

```sh
cargo test -j1 -p lrs-vm --test pdf_shipout pdf_import_info
cargo test -j1 -p lrs-vm --lib source_document_selects_the_xref_object_stream_revision
cargo test -j1 -p lrs-vm -p lrs-kpse
```

Final full-suite log:
`/home/philip/.cache/latex-rs-build-tmp/pdf-infodict-full-test-final2.log`
(SHA256 `87503722...`): **497 passed, 0 failed, 17 ignored**; the 338 gated
traces and format-reload equivalence pass.  Legacy pipelines
(`lrs-layout lrs-pdf lrs-tex lrs-engine lrs-cli`) also pass 46/0.
Retained evidence:
`/home/philip/Developer/latex-rs-artifacts/pdf-infodict-2026-11-13/`
(logs, reports, both DenseNet PDFs, minimal repro and fixture).  Release
candidate binary
`/home/philip/.cache/latex-rs-build-tmp/pdf-infodict-target/release/lrs-vm`
SHA256 `76fd59affe5dec18b4ab9b869dedb52084391b18dee8f3604c866353cc09a01a`.
Schema-32 format reused unchanged (11,326,128 bytes, SHA256
`32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`);
no format rebuild or version bump.

## Actual DenseNet status

Replayed through the current report-local `run_pilot.py`/`pilot.json`
unmodified source schedule, with only the candidate binary path/hash updated
in a temporary copy.  Raw report:
`/home/philip/.cache/latex-rs-build-tmp/pdf-infodict-densenet-1794521186/report.json`.

- Case `1608.06993`, unmodified pinned source tree, 3 reference passes and 3
  candidate passes, 9/9 pages.
- Gate **pass**, normalized stream target **pass**, auxiliary compare **pass
  on every pass** (0 differences), no engine errors.
- All 9 page rasters exact at 144 dpi; glyph counts match on every page
  (`3090, 5889, 4873, 4401, 3975, 4999, 4903, 5193, 5601`).
- All 10 copied Form `/PTEX.InfoDict` dictionaries (including the DenseNet
  figure and the other imported PDFs) compare exactly with the reference;
  the former page 3/6 ModDate difference is gone.
- Candidate PDF SHA256 `660c7630...`, reference `98c6373f...`; whole-file byte
  identity remains informational only.
- Minimal ordinary repro (`article` + `graphicx`, width 4cm, the paper's own
  figure): `pdf-verify.py` 1/1 page media/stream/raster match, and the copied
  Form InfoDict now shows CreationDate `...27` / ModDate `...42`, exactly the
  reference.

## Limits

- This report validates the DenseNet pilot case and the new generic fixture;
  it is not a fresh 13-case campaign, a 100-document or whole-PDF parity
  claim, or a performance result.
- No source-paper, package, existing-oracle, normalizer, harness, PLAN or
  manager-notes changes; no stubs, calibration, name-based PDF rules or
  production TeX subprocess.
- The vendor patch changes only object-stream selection.  Raw non-UTF8
  dictionary/string bytes, PDF string escaping/type, real-number precision,
  reference generations, source-cache lifetime and global descriptor/program
  sharing remain on their reviewed paths.

## Focused independent review

Scoped HIGH GO for c8e214e: four targeted checks and thirteen independent
replacement/filter controls pass. DenseNet's two historical containers,
merged xref selection, and all ten copied Info graphs were independently
verified. Report: /home/philip/.cache/latex-rs-build-tmp/
inputreader-review-c8e214e/REPORT.md. Inherited free-entry handling is not
fixed or certified here; the correction selects the authoritative container
when the merged xref entry is compressed.
