# M3 PDF object streams and xref streams (2026-11-13)

Status: implemented on `t3/pdf-object-stream-output` from merged trial
`8053562`, with the latest trial merged before handoff.  This closes the
declared `\pdfobjcompresslevel` deviation: a
positive fixed level with PDF >= 1.5 now writes genuine `/ObjStm` containers
and an `/XRef` stream, with source object numbers and source allocation points.
The serialized format schema remains **32**; all new writer state is runtime
state.  This is not a general PDF/A, xref-repair or adversarial-input claim.

Canonical source: `.spec/pdftex.web` SHA-256
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`.
C helpers were read from the same TeX Live source: `writefont.c`,
`writeenc.c`, `writepng.c`, `tounicode.c`, `pdftoepdf.cc`.

## Source contract

- `check_pdfversion` (`pdftex.web:15463-15535`) clamps
  `\pdfobjcompresslevel` to 0..3 and freezes it.  A positive value with a
  fixed PDF version below 1.5 emits
  `pdfTeX warning (Object streams): \pdfobjcompresslevel > 0 requires PDF-1.5 or greater. Object streams disabled now.`
  and falls back to level 0.  Level 0 keeps the conventional xref path.
- `pdf_os_prepare_obj` (`:16881-16902`) allocates a container with
  `pdf_new_objnum` on the first eligible write and *then* hides it from
  `obj_ptr` (`decr(obj_ptr)`).  The container is therefore a real system
  object: it consumes an object number, appears in `sys_obj_ptr`, and shifts
  every later `\pdflastobj`, `\pdflastxform` and PGF `/pgfsmask<number>`.
  `obj_os_idx`/`obj_offset` record the zero-based index and container number.
- `pdf_os_write_objstream` (`:16975-17022`) writes
  `/Type /ObjStm`, `/N`, `/First`, an object-id/offset table in groups of ten,
  and the buffered bodies.  The stream uses `/Filter /FlateDecode` when the
  live `\pdfcompresslevel` is positive; at level 0 it contains the source
  `% <n> 0 obj` debugging lines.
- `pdf_end_obj` (`:16917-16930`) flushes at `pdf_os_max_objs = 100`
  (`:15353`).  The final buffered stream is flushed before the xref stream
  object is allocated.
- `<Output the cross-reference stream dictionary@>` (`:20427-20473`) writes
  `/Type /XRef`, `/Index [0 Size]`, `/Size`, `/W [1 width 1]`, `/Root`,
  `/Info`, optional trailer tokens and `/ID`.  Entry type 0 is free (next
  free object, field 3 `255`), type 1 is a standalone byte offset, type 2 is
  `(container object, index)`.  The offset width is chosen from the xref
  stream's own `pdf_offset` (2..5 bytes).  `startxref` is that offset.
- `<Output the trailer@>` (`:20475-20498`) is inside the xref stream when
  `pdf_os_enable` is true; no conventional `xref`/`trailer` pair is emitted.

## Eligibility classes (source call sites)

Compression requires `fixed_pdf_objcompresslevel >= level`:

| level | objects |
|---:|---|
| 1 | raw non-stream objects (`pdf_write_obj`), Page dictionaries, page/form resources, annotations/links/destinations, Pages-tree nodes, catalog, names/outlines, font dictionaries, FontDescriptors, indirect font names, Widths arrays, Encodings, outline action/title objects |
| 2 | non-stream objects copied from an included PDF (`pdftoepdf.cc` `writeRefs`), copied/replacement font dictionaries, imported PDF page group dictionaries, native PNG page group dictionaries |
| 3 | the Info dictionary (`pdf_print_info` "keep Info readable unless explicitly forced") |
| 0 (never) | page/form content streams, font program streams, CMap streams, image/SMask/palette streams, raw stream objects, xref stream, ObjStm containers, imported PDF stream objects |

The level is recorded per write; there is no "compress everything" default.
Unwritten reserved objects remain free entries.  A raw object referenced by
`\pdfrefobj` is written at the source pending-object point; an unwritten
reserved raw object stays a free entry even if another object references its
number.

## Typed runtime design

`pdf/object.rs` keeps the source split:

- `ObjectEntry.os: Option<ObjStreamMembership>` is `obj_os_idx`/`obj_offset`.
- `ObjectStore.active_stream` is `pdf_os_cur_objnum` plus the ordered member
  list. `completed_streams` records closed containers.
- `write_log` records source output order (standalone object or completed
  ObjStm).  Bodies live in slots; a container body is rendered at final
  serialization, after a Page object begun before its body has arrived.
- `begin_object` ports `pdf_begin_obj` for deferred page/form bodies; `put`
  is the standalone stream path and `put_level` selects compression.
- `configure_object_streams` freezes `fixed_pdf_objcompresslevel` and
  `pdf_os_enable`.  `stream_compress_level` supplies the live source setting. Each member
  captures its debug-prefix policy when begun; each completed container
  captures compression when flushed. Later assignments cannot rewrite either.

Source write order is preserved: immediate raw objects at definition;
Page content begins at page start; the Page object begins before the Parent
Pages object; pending raw objects, images and forms follow; annotations,
links and destinations follow; the resources dictionary is last.  Document
finalization writes font descriptors/programs/encodings/dictionaries, the
Pages tree, outlines, name tree, catalog, Info, then flushes the last ObjStm
and writes the xref stream.  This order is what makes container-induced
object numbers match pinned pdfTeX.

`PdfConfig` carries the frozen `objcompress_level`; `\pdfcompresslevel`
continues to control stream bodies (raw streams read it live at their write
point, as before).

## Format snapshot

Schema 32 is unchanged.  pdfTeX dumps `obj_ptr`, `sys_obj_ptr` and
`obj_tab` fields `int0/int1/int3/int4`, but not `obj_offset` (`int2`) or the
C `pdf_os_*` buffer.  The port therefore:

- persists every object slot, including already allocated container slots,
  and `next_id` continues after `sys_obj_ptr`;
- does not persist membership, write log, active/closed buffers, rendered
  bytes or the xref; a reload starts an empty buffer at the next output;
- leaves a dumped/unflushed container as an unwritten/free slot, matching
  `undump` setting `obj_offset := -1`;
- keeps raw objects' expanded tokens for dump, not rendered bodies.

Unit tests cover container numbering, the 100-object flush, level 2 vs 3
boundaries, and dump/reload with a container slot present.  No schema 33 or
migration is needed because no new persistent meaning exists.

## Oracles and fixtures

- `tests/pdf/objcompress.tex` (`\pdfminorversion=7`,
  `\pdfobjcompresslevel=2`): one page, xref/ObjStm graph compared through
  pikepdf; object numbers, container identity, `/N`, `/First`, xref entry
  types and resolved object graph match the pinned oracle.
- `tests/pdf/m317-objstm.tex`: reserved/free object, immediate and deferred
  raw objects, an undefined reference, an immediate raw stream, a Form
  XObject and page resources.  `IDS=1,2,3,5`, `FORM=6`; the full resolved
  graph and xref types match.
- `tests/pdf/m318-objstm-level3.tex`: level 3 moves Info into the final
  ObjStm (`/N 10`), compared with the pinned oracle.
- `tests/pdf/m321-objstm-level1.tex`: level 1 keeps Info standalone while
  the same page/raw/form graph is compressed; xref types and ObjStm header
  match the pinned oracle.
- `tests/pdf/m319-objcompress-version-warning.tex`: PDF 1.4 + level 2 emits
  the source warning and writes the conventional xref.
- `tests/pdf/m320-objstm-font.tex`: real cmr10 page.  Widths and
  FontDescriptor are compressed, FontFile stays standalone, and the ObjStm
  member/offset header matches the pinned oracle; `pdf-fonts.py` passes.
- `tests/pdf/m322-objstm-images.tex`: 16-bit PNG and alpha SMask streams are
  standalone at level 2, and the page transparency group dictionary follows
  the source level-2 path; graph/rasters match the pinned oracle.
- `tests/pdf/m316-pgf-mask-lifecycle.tex` (level 0) still passes unaltered.
  The old
  `conventional_xref_is_used_even_when_object_streams_are_requested`
  boundary assertion was deliberately replaced by genuine ObjStm/XRef
  acceptance; the old assertion certified the declared deviation.
- `tests/beamer/pgf-transparency-title-default.tex` with its committed PDF
  and aux is the default-compression two-page control (query IDs
  22/23/34/35/67, mask names 23/35/67).  The level-0 fixture remains a
  separate control.

Final local verification at this head:
`cargo test -j1 -p lrs-vm -p lrs-kpse` = 507 passed, 0 failed, 19 ignored;
log `/home/philip/.cache/latex-rs-build-tmp/objstm-full-final6-2026-11-12.log`.
The existing schema-32 format
`/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`
(SHA-256 `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`)
loads unchanged for the real-format tests; no format rebuild was needed.

## Beamer and controls

The unmodified default CTAN Beamer conference-talk source (31 pages) was
replayed on the existing stage-1 pilot with the new engine and the fresh
schema-32 format:

- status `passed`, 31 pages, gate **true**, target **true**, visual exact,
  structure exact, all 31/31 target pages token-identical, every-pass aux
  true (2 passes, zero differences);
- reference SHA-256 `75b3ad6f181941f51caae88227cc603a1c57d0c3ae5678ba64ca48461bfa571b`
  (unchanged pinned reference);
- candidate SHA-256 `4279a018c218be8c7873ee0f832e9af742fc9758bb7df2436f238100ac50b8f7`;
- evidence `/home/philip/.cache/latex-rs-build-tmp/objstm-beamer-order-2026-11-12/`.

The release binary (`target/release/lrs-vm`, SHA-256
`df25914fd5e76a6b1d3686f05ef7f327df2491d6d49ec7bff434fa7789e61b86`)
reproduced the same 31-page pass and candidate SHA-256; evidence
`/home/philip/.cache/latex-rs-build-tmp/objstm-release-head-2026-11-12/` and `/home/philip/.cache/latex-rs-build-tmp/objstm-release-head-controls-2026-11-12/`.

The 2-page real Beamer fixture with `\pdfobjcompresslevel=0` remains the
compression-neutral lifecycle control; it is not the default pilot
acceptance.  Its separate default-compression variant
(`pgf-transparency-title-default.tex`, PDF 1.7, level 2) is a committed
oracle test: query IDs `22/23/34/35/67`, mask names `/pgfsmask23`,
`/pgfsmask35`, `/pgfsmask67`, fonts, rasters and aux match pinned pdfTeX.

Default-compression controls on existing unmodified sources:

- `attention` (original 13 control): 15 pages, gate true, target true,
  every-pass aux, 15/15 target pages identical.
- `1511.06434` (DCGAN): 16 pages, gate true, target true, every-pass aux,
  16/16 target pages identical.
- `1608.06993` (DenseNet/ResNet): 9 pages, gate true, target true, every-pass
  aux, 9/9 target pages identical (after merging the latest trial's
  separate InfoDict-copy fix).

Evidence `/home/philip/.cache/latex-rs-build-tmp/objstm-release-head-2026-11-12/` and `/home/philip/.cache/latex-rs-build-tmp/objstm-release-head-controls-2026-11-12/`.

## Limits

- Flate bytes and therefore `/Length`, file offsets, xref offset bytes and
  total size may differ from pdfTeX's zlib build; object numbers,
  container membership/index, `/N`, `/First`, xref entry types, content
  streams after decompression and rasters are the acceptance subjects.
- No malformed/adversarial PDF certification, xref repair, encryption or
  full-Beamer parity beyond the measured pilot is claimed.
- The DenseNet/InfoDict import track is separate; its copied objects now use
  source levels 2/0 but are not re-certified here.

## Focused review correction: live compression timing

Independent HIGH review of `25ae926` found one P2: final serialization used
one compression setting for earlier members and already-flushed containers.
The source reads `pdf_compress_level` for each member's debug prefix
(WEB 16904–16915), for the container at its flush (16917–17022 and
15567–15579), and for the final xref stream (20457). The correction stores
member prefix and container compression independently, refreshes the live
setting at immediate/deferred writes and shipouts, and refreshes it before
missing-destination recovery and final objects. The first page's frozen
compression setting no longer overrides these values.

Seven new `m323-objstm-*` fixtures cover 0→9 and 9→0, mixed members,
100-member flush, post-page/final-only changes, group restoration and a
missing destination emitted during finalization. Pinned pdfTeX oracles
check filters, container IDs, counts, First/member offsets, debug prefixes,
and strict page/content/raster gates. All seven are red on the
reviewed baseline and green on the repaired binary. Six require exact table
offsets; the missing-destination case compares member identity, prefix and
filter timing because existing link-dictionary whitespace changes derived
offsets, without changing the rendered page or object membership. No schema, old oracle,
normalizer or compression-byte equivalence policy changed.

Final correction source/test head `cdad5a5`: **508 passed, 0 failed,
19 ignored** across the full VM/kpse suite, including trace/reload gates.
Both real-format Beamer gates (default object streams and level 0) pass
explicitly: 2/2. The retained schema-32 format is unchanged. Logs:
`/home/philip/.cache/latex-rs-build-tmp/objstm-compression-fix-full-verified.log`
and `objstm-compression-fix-beamer.log` in the same directory. No source
changed after this full run. Earlier intermediate runs are retained; one
new test initially over-required byte offsets across existing link-dictionary
whitespace, then was corrected as described above. No old gate changed.
The parent resolved the review's single small finding locally with source
proof and permanent regressions; no duplicate engineering/review delegate.
Review: `/home/philip/.cache/latex-rs-build-tmp/objstm-codex-review-25ae926/REPORT.md`.
Correction evidence: `/home/philip/.cache/latex-rs-build-tmp/objstm-compression-fix/`.
