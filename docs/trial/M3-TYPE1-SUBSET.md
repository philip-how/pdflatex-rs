# M3 Type 1 subsetting contract and evidence

Status: implemented on `t3/subset-type1-fonts` on top of the reviewed
schema-27 PDF/import/font work.  This is runtime-only: the `.lfmt` layout is
unchanged and schema stays **27**.

## Source policy

Map embedding flags are parsed in `mapfile.c:526-546`:

- `<file` sets `F_INCLUDED | F_SUBSETTED`.
- `<<file` and `<[file` set `F_INCLUDED` only (whole program).  A map line
  with no `<` is a non-embedded font and remains an explicit error.
- `ReEncodeFont` and `.enc` names select the PDF font dictionary encoding;
  they do not change the program policy.

The pinned default `pdftex.map` uses `<` for the tested CM/EC entries, so
ordinary documents now subset.  `copyfonts=1` PDF import is unchanged: the
source program is copied verbatim and never consults the replacement map.

## Used-glyph collection and closure

- Native fonts: every painted char/ligature marks `(canonical font, code)`.
  At document finalization, codes are mapped through the effective encoding
  (map `.enc` or the program's builtin encoding) into the shared descriptor
  glyph set, porting `mark_reenc_glyphs`/`mark_chars` and the alias marking in
  pdfTeX's `<Output fonts definition>` loop.  This is a union over every page,
  font size, Form XObject and leader that paints the face.
- Shared identity follows `fd_tree`: descriptor/program/name objects are keyed
  by the exact map font-file token plus slant/extend
  (`comp_fd_entry`).  Distinct TFM names mapping to one file share one
  descriptor, one program and one `/CharSet`; two files with the same
  `/FontName` stay separate.
- Imported PDF replacements use `epdf_create_fontdescriptor` semantics:
  if the source descriptor has `/CharSet`, its names are marked
  (`epdf_mark_glyphs`); otherwise `embed_whole_font` sets `all_glyphs`.
  Native and imported references accumulate into the same descriptor state in
  either use order.  A native font can create the descriptor first and a later
  import only adds an indirect `/BaseFont` name object, or the importer can
  create both and native fonts add their names later.
- Closure ports `cs_mark` from `writet1.c`:
  - decrypted CharStrings are decoded with the `lenIV` prefix;
  - `callsubr` recursively marks Subrs (used Subrs are re-parsed, as the
    source keeps its operand stack in sync);
  - `callothersubr`/`pop` preserve `OtherSubrs[3]`'s hint argument so later
    operands are interpreted correctly;
  - `seac` marks the base and accent glyphs from StandardEncoding and adds
    both names to `/CharSet` (the encoding rewrite still uses only the
    top-level used-name set, because `make_subset_tag` runs before `cs_mark`).
- `.notdef` is always marked.  A missing requested glyph warns
  ``glyph `name' undefined`` and is skipped, as in the source.

## Program rewriting

`subset_program` in `crates/lrs-vm/src/pdf/type1subset.rs` ports the
`writet1.c` pipeline:

- Every line goes through `append_char_to_buf`'s normalization
  (`ptexmac.h:86`): tabs become spaces, leading spaces and blank lines are
  dropped, space runs collapse, one trailing space before a newline is
  removed.
- Clear part (`t1_subset_ascii_part`): `/UniqueID` lines are dropped,
  `/FontName` receives the six-letter tag, and `/Encoding` is replaced by
  `/Encoding StandardEncoding def` for StandardEncoding programs or by a
  256-array + `dup <builtin-code> /<name> put` list in sorted used-name order.
  If no used name occurs in the builtin encoding the source's
  `dup 0 /.notdef put` line is emitted.
- eexec part: `/Subrs` and `/CharStrings` dict sizes are rewritten;
  `t1_flush_cs` emits used CharStrings in file order and Subrs `0..=subr_max`
  on their original indices, replacing unused Subrs with an encrypted
  `lenIV`-zero + `return` string under the font's RD/ND or `-|`/`|-` token
  pair.  A Subr without a final `return` gets one appended with the source
  warning.  The rest of the Private dictionary and the trailer through
  `mark currentfile closefile` are re-encrypted with seed 55665 and four
  zero pad bytes; trailing PFB clear data is dropped (`fixedcontent=false`).
- `/Length1` is the rewritten clear length, `/Length2` the re-encrypted length
  and `/Length3` is 0.

## Tag, dictionary, descriptor

- `make_subset_tag` (`utils.c:107`) is ported exactly: MD5 over the sorted
  top-level glyph names each followed by one space, the program FontName, and
  a little-endian collision counter.  Tags are per document/process and
  collisions advance the counter.  The obvious `ABCDEF+` tag is never
  synthesized.
- `/BaseFont`, descriptor `/FontName` and an imported font's indirect name
  object all use `TAG+Name`.
- Subsetted Type 1 descriptors emit `/CharSet (/A/B/...)` sorted by byte
  order, including seac components, unless `\pdfomitcharset` is nonzero
  (checked at finalization, like `getpdfomitcharset()`).
- `<<`/`<[` whole embedding writes the clear+encrypted PFB concatenation with
  its original `/Length1/2/3`, keeps the program `/Encoding`, and emits no
  tag and no `/CharSet`.  pdfTeX re-encrypts whole programs and drops the
  trailing 512-zero clear segment; that permitted full-embedding byte
  difference remains, but no tag is attached to the unchanged program.

## Live evidence

Fixtures added under `crates/lrs-vm/tests/pdf/` with committed pinned-pdfTeX
1.40.29 oracles:

- `m312-font-subset` — cmr10 plus EC `ecrm1000` at 10/20 pt, a Form XObject,
  a leader box and `\char224` first painted on page 3.  Both extracted
  programs are byte-identical to the oracle:
  - cmr10: 10,101 bytes, sha256 prefix `6c05f66b4139`;
  - sfrm1000: 9,941 bytes, sha256 prefix `39e924bfc0f2`.
  Descriptor `/CharSet` bytes and tags also match.
- `m312-font-wholeembed` — `<<cmr10.pfb` embeds 35,187 program bytes, no tag,
  no `/CharSet`, and matches the oracle content stream/raster.
- `m312-font-math` — cmmi10 at 10 pt and cmsy10 at 7 pt: both subset
  programs and `/CharSet` lists are byte-identical to the oracle, covering a
  non-CM Roman/math Type 1 pair.
- `m312-font-omitcharset` — `\pdfomitcharset=1` keeps the real 9,981-byte
  subset (`DHGDVJ+CMR10`) but omits `/CharSet`.
- `m312-font-importwhole` — an imported PDF whose source font has no
  `/CharSet` selects `embed_whole_font`: the replacement marks all
  CharStrings (32,243 bytes, tag `YHUNPG+CMR10`), still applies the map's `<`
  policy, and emits the source's empty `/CharSet ()`.  Program, tag and
  descriptor match the oracle byte for byte.
- Existing import tests now compare program bytes to their oracles rather than
  the former full-font lengths: first-source-link selection yields 10,056
  bytes (`FTIQWV+CMR10`), reverse order 10,526 bytes (`APEFCO`/tagged face),
  and the two-source union yields 14,263 bytes (`RLJSGF+CMR10`).

Measured real-format output (retained schema-27
`/tmp/lrs-vm-latex-fmt.9BYfst/ours/pdflatex.lfmt`, debug binary, same source):

| case | lrs-vm | pdfTeX 1.40.29 | before subsetting |
|---|---:|---:|---:|
| `Hello world.` article | 13,211 B | 12,685 B | full program |
| 55-page long article | 168,619 B | 154,372 B | 204,613 B |

Both PDFs pass `scripts/pdf-verify.py` (page count, media, normalized content
streams, 144 dpi rasters on all pages).  The hello cmr10 program is
byte-identical to the oracle: 10,842 bytes, tag `KJJYRX+CMR10`, sha256 prefix
`1b998e7bb556`.  The long article's two programs are also byte-identical
(`KTJYBK+CMR10` 17,492 B and `IIYXAD+CMBX12` 10,088 B), so the remaining
9.2% file-size gap is object/stream overhead, not font-program policy.

Verification: `cargo test -j1 -p lrs-vm` — 149 unit tests, 211 PDF tests, all
green; the 308-case trace gate and schema-27 format reload are in the same run.
Focused unit vectors cover the pinned tag formula, Subr closure, unused-Subr
replacement and seac `/CharSet` closure on a synthetic encrypted Type 1
program.

## Remaining boundaries

- Descriptor metric values keep the TFM fallback for a native-created
  descriptor and the source `/StemV` path for an import-created descriptor.
  pdfTeX overrides them from program keys (`t1_scan_keys`); the semantic font
  gate does not use descriptor metrics for placement.  Program bytes,
  `/Widths`, `/Encoding`, `/ToUnicode`, `/CharSet` and placement match.
- PFA subsetting (hex eexec) is not implemented and fails visibly; pinned CM/EC
  fonts are PFB.  Synthetic Type 1 fonts (`dup/Subrs` layouts) remain
  unsupported and fail visibly rather than being rewritten incorrectly.
- VF packet execution now feeds this subsetter through its local physical
  fonts (`M3-VIRTUAL-FONTS.md`); TTF/PK, synthesized fonts,
  slant/extend and non-embedded fonts remain explicit boundaries.
- No byte-identical whole-PDF claim: object numbers, xref streams and
  compression still legitimately differ.

## Reviewed Subrs index correction

The focused review found that the initial parser used file order for Subrs.
`cs_store` instead stores each definition at its explicit `dup` index in the
array declared by `/Subrs N array`. The corrected parser retains those indices,
keeps uninitialized slots invalid and uses the same indices for marking and
emission. Regression tests cover reversed definitions and sparse arrays.
The live reordered-CMR10 reproduction is retained under
`/tmp/type1-scoped-review/reordered/`; the corrected binary exits 0 like pdfTeX. Reordered and original controls
all emit the same subset program SHA256
`6e63d0b337dfbe63ecbdcc431e10d2008cbef0f40095209cc9232a2f436780c1`.
Media, normalized streams, 144 dpi rasters and font/CMap gates match.
Five focused subset tests pass, including reordered definitions and sparse
array indices. Logs: `/tmp/type1-subr-index-{unit,live,full}.log`.

Final corrected-source check: `cargo test -j1 -p lrs-vm -p lrs-kpse`
passed 398 tests, 0 failed, 10 ignored (151 library, 211 PDF, 308 gated
traces via the trace runner plus format reload). No second full audit was
run; the manager corrected the single scoped review finding and reproduced
its live oracle proof.
