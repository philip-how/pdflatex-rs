# M3.2: Type 1 fonts, glyph painting and ToUnicode

Status: **implemented**; current integration schema is **31** (this document's
original schema-27 note is historical; later font layout additions were
serialized).  This covers genuine `pdftex.map` resolution, PFB embedding,
TFM-width text, `/Encoding /Differences`, per-font ToUnicode, source-correct
Type 1 subsetting, runtime `\pdfmapfile`/`\pdfmapline`, and—in the separate
VF slice documented in `M3-VIRTUAL-FONTS.md`—virtual-font packet execution.
It is **not** a full pdfTeX font profile: TrueType/OpenType, PK,
PFA/synthetic Type 1 and transformed entries remain explicit boundaries.
The subsetting contract and byte-level evidence are in
`M3-TYPE1-SUBSET.md`.

## API and runtime split

- `crates/lrs-vm/src/pdf/font.rs`
  - `FontCache::face(FontId, &FontInfo) -> Result<Rc<FontFace>, FontError>`:
    reads the pending default `pdftex.map` through `Host::find_file_bytes` /
    `lrs-kpse::Format::Map`, selects the entry by the **exact TFM name**,
    marks it `in_use` (`fmlookup`), resolves the PFB through
    `Format::Type1`, parses the program's builtin encoding or the map's
    `.enc` through `Format::Enc`, and caches the face.  The TFM entry is
    pinned to that VM font id; a later map mutation cannot rewrite an
    already-used face.  Runtime only; rebuilt after format load.
    Map arguments and PFB/`.enc` fields are source byte strings: lookup uses
    the exact bytes, including a byte-preserving `.map` suffix search, and
    never goes through a lossy `String` view that could collide two raw
    names.  On Unix, a non-UTF-8 name that is not found byte-exactly in the
    local path fails rather than falling through to kpathsea casefold;
    ordinary relative/absolute raw-byte paths work.  The non-Unix fallback
    remains String-based.
  - `FontMap`/`FontCache::map_operation`: runtime `tfm_tree`/`ps_tree`
    port from `mapfile.c`, with `+`/`=`/`-` and bare default-map-blocking
    semantics.  The database is process runtime state, not format state:
    `\pdfmapfile` and `\pdfmapline` are not dumped, matching the manual's
    "not dumped" table.  Any database edit clears the imported-replacement
    face cache, so a fresh PDF inclusion performs `lookup_fontmap` again.
  - Shared emitted objects use explicit source-identity keys rather than the
    PostScript name: `FontProgramKey` is the exact `<fontfile` map token
    bytes (`ff_tree`/`comp_ff_entry`), and `FontDescriptorKey` adds
    slant/extend (`fd_tree`/`comp_fd_entry`). A descriptor/program may
    therefore be shared by an embedded-PDF replacement and a native TFM face
    that select the same map file, while two distinct files with the same
    `/FontName` stay isolated.  Two raw tokens that only render identically
    under UTF-8 replacement are distinct keys and never share a program.
    Native font dictionaries remain keyed by exact TFM name (`fo_tree`);
    imported replacement dictionaries stay per source font reference and
    keep source Widths/Encoding/ToUnicode.
  - PDF replacement selection ports `ps_tree`: the first map line per
    `(ps_name, slant, extend)` with an included Type 1 font file owns the
    link; duplicate TFM lines do not add a PostScript link; the selected
    program file is checked at lookup and a missing first program makes the
    source font copy instead of falling through to a later same-name alias.
  - `parse_font_map`, `parse_enc_file`, `parse_builtin_encoding`: map lines,
    `.enc` array and `dup <code> /name put` forms, Type 1
    `[ /name ... ]` and `dup` encodings, `StandardEncoding`.
  - `glyph_unicode(name, tfm_name, map)`: the exact `set_glyph_unicode`
    lookup order (strip after `.`, recursive `_` components, font-qualified
    `tfm:<tfm>/<glyph>`, exact global, `uniXXXX`, `uXXXX`; lowercase hex is
    accepted only by these algorithmic fallbacks, as in `tounicode.c`).
  - `DescriptorState`, `mark_native_used`, `register_imported` and
    `write_shared_font_objects`: runtime `fd_tree` glyph union over native
    faces, imported `/CharSet` names or `all_glyphs`, and final program/tag/
    `/CharSet` emission.  `pdf/type1subset.rs` ports `writet1.c`'s
    `t1_subset_ascii_part`, `t1_read_subrs`, `t1_subset_charstrings`,
    `cs_mark`, `t1_flush_cs`, the eexec re-encryption and
    `utils.c:make_subset_tag`; see `M3-TYPE1-SUBSET.md`.
  - `write_tounicode`: encoding-wide CMap at document finalization,
    `TeX-<tfm>-<enc-without-.enc>-0` / `-builtin-0`, codespace `<00> <FF>`,
    deterministic bfrange then bfchar, chunks of at most 100, `utf16be_str`
    surrogate pairs.
- `pdf/mod.rs`: `PdfFont` resources are reserved at first use and filled at
  `finish`.  `/F<canonical>` is the first VM font number whose exact TFM name
  introduced the resource; later sizes share the same object and page
  resource.  Fonts are not renumbered after format load.
- `pdf/content.rs`: integer-sp `BT`/`ET`, `/F<n> <size> Tf`, `Td`, TJ
  adjustments and octal escaping, ported from `pdftex.web`'s
  `pdf_begin_string`/`pdf_set_text_pos`/`adv_char_width`/`pdf_print_char`
  with no floating-point positions.  Glyphs advance by `FontInfo` widths.
- `pdf/shipout.rs`: chars and ligatures paint their own `character`; a
  ligature's diagnostic `list` is never traversed.  Char/ligature calls use
  the current integer-sp cursor, so kerns, spaces, shifts, nested boxes and
  rules remain in source order.  Missing map/face/encoding/unsupported
  formats are fatal `MissingFontFace` errors and write no page.

## Source contract

- Map selection is exact TFM name; there is no T1/OT1 table, AFM advance,
  name inference or fallback face.  `ReEncodeFont` requires its `.enc`;
  bare `<foo.pfb` uses the program's `/Encoding` or `/StandardEncoding`.
  `SlantFont`/`ExtendFont`/non-embedded/non-Type1 entries are parsed into
  the source database but fail visibly when their TFM is selected; unrelated
  transformed or TTF lines in the full map are harmless.
- Runtime map operations follow `mapfile.c`:
  - a bare (no `+`/`=`/`-`) `\pdfmapfile`/`\pdfmapline` (including an
    empty argument) cancels the pending default `pdftex.map` read;
  - a modified call first flushes the pending default map, then applies
    `+` (duplicate TFM ignored with a warning), `=` (replace an unused TFM
    and PostScript link) or `-` (delete unused links);
  - a map entry already returned by `fmlookup` or used by an imported font
    replacement is pinned: `=`/`-` warn `has been used, replace/delete not
    allowed` and leave it unchanged;
  - duplicate warnings are suppressed only by
    `\pdfsuppresswarningdupmap>0`, and map-file warnings carry
    `(file <name>)`; a missing runtime map file is a warning, not a fatal
    error;
  - line syntax follows `fm_scan_line`: comment first bytes `*#;%`, field
    stops at space/`<`/`"`, quoted `SlantFont`/`ExtendFont` values, `<`,
    `<<`, `<[`, split `< <file`, last font-file token wins, and
    `first.map` is resolved through `Format::Map` (current dir first).
- `/Widths` is `divide_scaled(FontInfo::char_width(code), font_size, 4)`
  printed as thousandths of an em with one decimal digit; FirstChar/LastChar
  are the used-code range within `bc..=ec`.  `/Differences` uses the actual
  encoding names for the codes used by the document (matching pdfTeX's
  encoding optimisation); ToUnicode remains encoding-wide, as required.
- Map embedding policy is source `mapfile.c`: `<file` includes and subsets,
  while `<<file`/`<[file` embeds the whole program.  Default pinned CM/EC map
  entries use `<`, so glyphs are subsetted from the union of every painted
  code across pages, sizes, forms, leaders and native/imported references;
  `writet1.c` closure follows `callsubr` and `seac` dependencies, keeps Subrs
  through the highest used index and re-encrypts the private part.
  `/CharSet` is emitted for subsetted Type 1 fonts unless
  `\pdfomitcharset` is nonzero, and the six-letter `TAG+` is the pinned
  MD5-derived `make_subset_tag`.  `<<` keeps the original PFB clear+encrypted
  bytes with no tag, no `/CharSet` and no CharStrings rewrite.  Descriptor
  FontName/FontBBox/ItalicAngle come from the Type 1 program; a native-created
  descriptor keeps the pdfTeX TFM fallback metrics, while an import-created
  descriptor keeps the source StemV/program-metric path.  AFM data is not used
  for placement.  Full details: `M3-TYPE1-SUBSET.md`.
- ToUnicode is generated at `finish`, so `\pdfglyphtounicode` assignments
  after page emission are reflected.  A present `Undefined` value blocks
  every fallback for that name.  `\pdfgentounicode=0` suppresses CMaps.  A
  NULL map (no valid entry ever inserted) warns once with
  `no GlyphToUnicode entry has been inserted yet!` and emits no CMaps; the
  unreachable non-null-empty tree case is documented in
  `M3-GLYPHTOUNICODE.md` and would emit empty per-font CMaps.  Duplicate
  font-map warning suppression never suppresses this writer warning.

## Live oracle evidence

Regenerate fixtures with `bash scripts/pdf-oracle.sh` and compare with
`python3 scripts/pdf-verify.py ours.pdf oracle.pdf` plus
`python3 scripts/pdf-fonts.py ours.pdf oracle.pdf` (font identity without
subset tag, FirstChar/LastChar, Widths, Differences and CMap text).  All
fixtures below match pinned pdfTeX 1.40.29 at page count/media, normalized
decompressed streams, 144 dpi raster, and the semantic font gate.

- `s2-glyphs` — **two pages**, cmr10 builtin (no `/Encoding`) and ecrm1000
  `T1Encoding`/`cm-super-t1.enc` (`/Differences`); `/F1`/`/F2`, 9.9626 Tf,
  exact TJ bytes.
- `s2-gtu` — font-qualified `tfm:cmr10/V`, raw `0066 0069`, numeric,
  `Undefined` blocking, builtin and `.enc` CMaps; exact pdfTeX CMap bytes.
- `s2-gtu-surrogate` — a font-qualified value `1F600` is emitted as the
  UTF-16BE surrogate pair `D83DDE00` (live).
- `s2-gtu-zero` — `\pdfgentounicode=0` writes no `/ToUnicode`.
- `s2-gtu-null` — gentounicode on with a NULL map warns exactly once,
  omits CMaps; page still matches.
- `s2-late-map` — map entry added after shipout appears in the final CMap.
- `m312-font-subset` — cmr10 and EC `ecrm1000` at two sizes, a Form, a
  leader and a late-page glyph: both programs, tags and `/CharSet` bytes are
  byte-identical to pinned pdfTeX (`M3-TYPE1-SUBSET.md`).
- `m312-font-math` — cmmi10/cmsy10 programs and `/CharSet` bytes match.
- `m312-font-wholeembed` — `<<cmr10.pfb` keeps the full 35,187-byte program
  with no tag or `/CharSet`; `m312-font-omitcharset` keeps the real subset
  tag/program but omits `/CharSet`; `m312-font-importwhole` proves an imported
  source without `/CharSet` marks all CharStrings while still applying the
  map's subset tag/encoding policy.
- `s2-multisz` — cmr10 at 10pt and 11pt share the canonical `/F1` object.
- `s2-ligature` — `ffi`/`fi` ligatures, italic correction, kerns, an inline
  rule and text after a rule paint at exact positions; the diagnostic list is
  not painted.
- `m313-map-lines` — three pages: blocks the default map, deletes and
  replaces an unused entry, pins `cmr10` at first use (two
  `has been used, replace/delete not allowed` warnings), suppresses one
  duplicate warning, and warns for a missing runtime map file.  Programs,
  `/CharSet`, descriptors, Widths, CMaps, streams and 144 dpi rasters match
  pinned pdfTeX; page 3 at 11pt reuses the pinned CMR10 program.
- `m313-map-block` — a bare empty `\pdfmapline{}` suppresses the default map
  before first use; `cmr10` therefore selects the custom `cmbx10.pfb`
  program (CMBX10) rather than the default CMR10 entry.
- `m313-map-file` — genuine local `first.map`/`second.map` lookup through
  kpathsea, macro-expanded and aliased `\pdfmapfile` arguments,
  `\immediate`, first-duplicate-line retention with the file-qualified
  warning, and `=second.map` replacement before first use.
- `m313-map-import` / `m313-map-import-replace` — genuine embedded-PDF
  CMR10 replacement is pinned after first use (later replacement warns), or
  uses the replaced unused entry when the mutation happens first; programs
  and descriptors are byte-identical to pdfTeX.
- Missing map entry, missing encoding file, missing PFB `.ttf` and
  transformed-map fixtures are live negative tests: each fails visibly and
  writes no PDF.
- Format-loaded glyph shipout: a synthetic schema-17 format carrying
  `\font\tenrm=cmr10`, glyph entries and an aliased shipout produces the same
  page streams, fonts and CMap as the direct run.
- Real format: retained schema-17 `pdflatex.lfmt` loads with **5,617**
  entries (5,404 Numeric, 213 RawHex, 0 Undefined, 953 `tfm:` keys); a
  document loaded with `-fmt` paints cmr10 as `/F32` (the persisted real
  font number) and emits a genuine cmr10 CMap from that table.

## Real article smoke (manual, retained format)

With the retained schema-17 `pdflatex.lfmt` from the integration measurement:

```sh
cp pdflatex.lfmt /tmp/opencode/m3realfmt/
cd /tmp/opencode/m3realfmt
# \documentclass{article}\begin{document}Hello world.\end{document}
lrs-vm -fmt=./pdflatex.lfmt -interaction=nonstopmode article.tex
pdflatex -interaction=nonstopmode article.tex   # oracle copy elsewhere
python3 scripts/pdf-verify.py .../article.pdf .../article-oracle.pdf
python3 scripts/pdf-fonts.py  .../article.pdf .../article-oracle.pdf
```

Both gates pass: one page, MediaBox `595.276 x 841.89`, `CMR10` as
`/F32` (the persisted real font number), normalized stream
`BT /F32 9.9626 Tf 148.712 707.125 Td [(Hello)-333(w)27(orld.)]TJ ...`,
same 144 dpi raster, and the real-format ToUnicode CMap.

After the §1257 `\unskip`/`\unkern`/`\unpenalty` implementation (see
`M3-TEXT.md`), a freshly rebuilt genuine `pdflatex.lfmt` defines
`\tex_unskip:D` (`cmd 25`, `Int(10)`).  The same article now exits 0 with no
errors and still passes the PDF and font gates; the retained older format
is not reused because it predates the new primitive meanings.  No full
article/PDF parity is claimed beyond this smoke.

Formats built before `t3/runtime-font-map-updates` do not define
`\pdfmapfile`/`\pdfmapline`, so they cannot exercise runtime maps.  The
final gate rebuilt the real schema-27 format at the feature head
(`11,325,103` bytes, dump-statistics tail difference only) and compiled a
genuine article whose first line is
`\pdfmapline{=cmr10 CMBX10 <cmbx10.pfb}`.  Page count/media, normalized
streams, 144 dpi raster, font identity/Widths/Encoding/ToUnicode and the
byte-identical CMBX10/CMTI10 programs match pinned pdfLaTeX.


## Focused corrections (2026-11-09)

Four HIGH-review findings were fixed before the M3.3 work, each with a live
pinned-pdfTeX fixture in `tests/pdf/`:

- `font-cmap-sentinel`: `gtab` has 257 slots with the `UNI_UNDEF` sentinel,
  so a Numeric entry in encoding slot 255 (ecrm1000 `germandbls` = `00FF`)
  cannot read past the array.
- `font-cmap-range`: range grouping compares each current code with its
  successor and validates that code's last UTF-16BE byte, exactly as
  `tounicode.c`; A/B/C/D = `00FD/00FE/00FF/0100` yields `<41>-<42>` plus
  bfchar `<43>`/`<44>`.
- `font-same-baseline`: the content builder tracks the internal font+size
  identity separately from the shared canonical `/F` resource, so cmr10
  10pt -> 20pt -> 10pt emits all three `/F1 ... Tf` size switches.
- `font-small-width`: `/Widths` divides by `pdf_use_font`'s quantized
  `scaled_out` size, not the raw TFM size; cmr10 at 0.1pt matches the
  oracle's `750.2` first width without a float fudge.

All four compare page media, decompressed streams and 144 dpi rasters, and
the font fixtures compare identity/Widths/Differences/CMap bytes.

## Shared identity correction (2026-11-10)

An ordinary-PDF re-review found two valid-input wrong-glyph cases in the
shared font caches. Both are fixed and pinned with live pdfTeX oracles in
`tests/pdf_shipout.rs`:

- Duplicate PostScript map names selected from `entries.values()` in
  HashMap order. `FontMap::replacement_entry` now reads the source-populated
  first-link `ps_tree` index; duplicate TFM lines add no PostScript link, a
  missing first program copies the source font, and reversing the map order
  reverses the selected program. `m311-pdf-fontdup` runs six ordinary
  processes with stable object numbers and the real cmr10.pfb program;
  `m311-pdf-fontdup2` covers order reversal and `m311-pdf-fontmiss` covers
  the unavailable-first-program copy control.
- Descriptor/program objects were keyed only by the actual PostScript name,
  so a native `cmbx10` face whose program carried `/FontName /CMR10` reused
  the imported CMR10 descriptor/program and painted regular outlines.
  `fd_tree`/`ff_tree` keys now use the exact map font file (plus
  slant/extend), so `m311-pdf-fontname` / `m311-pdf-fontnameswap` keep distinct
  same-name descriptors/FontFiles in both native/import orders with the bold
  raster intact. `m311-pdf-fontmulti` proves two source documents legitimately
  share one cmr10.pfb descriptor/program while keeping their own Widths,
  Encoding and ToUnicode; `m311-fontfileshare` keeps native TFM dictionaries
  and Widths separate while sharing one descriptor/program.

The caches remain runtime-only; schema 27 and its persistent font IDs are
unchanged.

## Runtime map updates and cache timing (2026-11-11)

`FontMap` now keeps the source `fm_entry` link state rather than an immutable
first-occurrence table.  `\pdfmapfile` and `\pdfmapline` scan one expanded
`scan_pdf_ext_toks` argument, apply `process_map_item`'s leading `+`/`=`/`-`
mode, and route map files through `Host::find_file(..., Format::Map)`.  Bare
calls (including `{}`) cancel the pending default read; modified calls first
read `pdftex.map` if it is still pending.  `fm_scan_line` details are ported:
comment bytes, field delimiters, quoted slant/extend numbers, `<`, `<<`, `<[`,
split `< <file`, `.enc` detection, last font-file token, `check_fm_entry`
warnings, and `avl_do_entry`'s asymmetric TFM/PostScript links.
`\pdfsuppresswarningdupmap` gates only the duplicate-TFM warning; used-entry
and missing-file warnings always print and use the source `(file ...)`
qualifier.  `\immediate` is harmless because `do_immediate` backs a non-file
extension up for normal execution.

Cache lifetime is source-correct.  `fmlookup` pins the exact TFM entry to the
VM font id, so later `=`/`-` calls warn and cannot alter a used face; a new
font record still performs a fresh lookup.  Imported Type 1 replacement uses
the same pinned PostScript entry and the shared `fd_tree`/`ff_tree` program
keys, so the first replacement is stable and distinct same-name files stay
separate.  A replacement selection probe is not a pin: if the mapped program
is unavailable, the source font is copied and the entry stays mutable, so a
later valid `=` or `-` behaves like pinned pdfTeX
(`missing-replacement` review repro and `m313-map-import-missing`).  Only a
successfully loaded replacement pins the entry.  The map database is
runtime-only and is not dumped (`pdfmapfile` is "not dumped" in the manual's
parameter table); schema 27 and persistent font IDs are unchanged.

Byte-preserving map evidence (2026-11-12): `m313-map-bytefile` loads a
`caf\xe9` argument through the byte-exact `.map` suffix search;
`m313-map-byteprogram` resolves `caf\xe9.pfb` and `caf\xe9.enc`, and its
program/CMap bytes match pinned pdfTeX; `m313-map-bytecollision` proves a
missing `caf\xff` name does not select the distinct `caf\xe9` map even though
both render as `caf\u{FFFD}`; a live two-alias collision control
(`caf\xe9.pfb`/`caf\xff.pfb` with different genuine programs) passes the
raster and semantic font gates.  The retained reviewer byte-mapfile,
byte-program and missing-replacement repros now match their pinned oracle
PDFs.  Full `cargo test -j1 -p lrs-vm -p lrs-kpse`: 417 passed/0 failed/
10 ignored (158 lib, 223 PDF, 308 trace gates).


## Scope boundaries / debts

- Subsetting is genuine for PFB `<` entries; `<<` whole embedding is real
  policy.  PFA (hex eexec) and synthetic Type 1 fonts still fail visibly, and
  whole-embedding bytes keep the full PFB concatenation rather than pdfTeX's
  re-encrypted private part (permitted full-embedding difference, no fake
  tag).  Native-created descriptor metrics still use the TFM fallback while
  pdfTeX overrides them from program keys; placement/gates do not use them.
  The measured 55-page PDF is 168,619 B vs pdfTeX 154,372 B (was 204,613 B
  with full embedding); residual size is object/stream overhead.
- Descriptor-only values are close but not byte-identical (e.g. StemV uses
  the TFM period-width fallback; pdfTeX may read another value from the
  font).  The gate does not use descriptor metrics for placement.
- Runtime map operations and VF execution are implemented; TTF/PK,
  synthetic, transformed and non-embedded fonts are explicit errors when
  selected, not silently approximated.  Virtual fonts are parsed and their
  packets executed through the native Type 1 map/subset path (including
  nested VFs and expanded local fonts); see
  [`M3-VIRTUAL-FONTS.md`](M3-VIRTUAL-FONTS.md).  PFA hex-eexec still fails
  visibly.  Raw-byte map,
  PFB and `.enc` names are exact for ordinary local/relative/absolute Unix
  paths; non-UTF-8 names that would need the kpathsea search path are not
  decoded lossily into it (they fail clearly instead of selecting a
  replacement character collision).  Casefold remains available only for
  valid UTF-8 names.  TFM and PostScript link keys still use the VM/PDF
  `String` names, the inherited boundary for `\font` identifiers and PDF
  `/BaseFont`; program/descriptor sharing and all file lookups no longer
  depend on that string view.
- A missing runtime map file is a warning; the font lookup then fails
  visibly with the engine's existing `MissingFontFace` diagnostic rather
  than pdfTeX's exact `Font ... not found` wording (same process status).
  Full pdfTeX font-protocol parity (TTF/PK and expansion/protrusion
  output) is not claimed; VF packet execution is implemented and gated by
  `M3-VIRTUAL-FONTS.md`;
  leaders/forms/content gates exercised by `m312-font-subset` pass.

### Runtime-map resolver-order correction

The focused correction review confirmed the original byte-name and imported
pinning findings fixed, but identified a shared Host regression: local suffix
probing preceded configured kpathsea paths. ASCII/UTF-8 names now delegate to
the existing `Host::find_file` order; only non-UTF-8 names use the byte-local
fallback. This restores configured `TEXFONTMAPS`/`TEXINPUTS` precedence without
losing local byte-name identity. Two process-level regression tests cover map
selection (ASCII and UTF-8) and the existing `pdfobj file` caller.

The retained review cases under `/tmp/lrs-map-recheck/` now select the same
CMR10 map and SEARCH object payload as pdfTeX. Both map PDFs pass media,
normalized streams, 144 dpi rasters and font/CMap gates. Logs:
`/tmp/lrs-map-order-tests.log`, `/tmp/lrs-map-order-live.log`.

Final resolver-order correction source passed `cargo test -j1 -p lrs-vm
-p lrs-kpse`: 419 passed, 0 failed, 10 ignored; 225 PDF tests and 308 gated
traces plus format reload remain green. Full log:
`/tmp/lrs-map-order-full.log`.
