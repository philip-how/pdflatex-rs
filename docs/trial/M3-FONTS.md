# M3.2: Type 1 fonts, glyph painting and ToUnicode

Status: **implemented on the integration candidate** `t3/integrate-leader-glyph-pdf`
merged into `t3/default-page-termination-type1-fonts`; schema stays **17**
(no serialized font layout changed).  This is the approved first Type 1
slice: genuine `pdftex.map` resolution, PFB embedding, TFM-width text,
`/Encoding /Differences`, and per-font ToUnicode.  It is **not** a full
pdfTeX font profile: VF, TrueType/OpenType, PK, expansion/protrusion output,
runtime `\pdfmapfile`/`\pdfmapline`, subsetting and transformed/no-embed map
entries are later explicit boundaries.

## API and runtime split

- `crates/lrs-vm/src/pdf/font.rs`
  - `FontCache::face(FontId, &FontInfo) -> Result<Rc<FontFace>, FontError>`:
    loads the default pinned `pdftex.map` once (via `Host::find_file` /
    `lrs-kpse::Format::Map`), selects the entry by the **exact TFM name**,
    resolves the PFB through `Format::Type1`, parses the program's builtin
    encoding or the map's `.enc` through `Format::Enc`, and caches the face.
    Runtime only; rebuilt after format load.
  - `parse_font_map`, `parse_enc_file`, `parse_builtin_encoding`: map lines,
    `.enc` array and `dup <code> /name put` forms, Type 1
    `[ /name ... ]` and `dup` encodings, `StandardEncoding`.
  - `glyph_unicode(name, tfm_name, map)`: the exact `set_glyph_unicode`
    lookup order (strip after `.`, recursive `_` components, font-qualified
    `tfm:<tfm>/<glyph>`, exact global, `uniXXXX`, `uXXXX`; lowercase hex is
    accepted only by these algorithmic fallbacks, as in `tounicode.c`).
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
  `SlantFont`/`ExtendFont`/`NoEmbed`/`Synthetic`/`Pid`/`Cid`/`UCS`/
  `Imported`/`NoSubset` and non-Type1 formats fail visibly.  Unsupported map
  lines are deferred and only fail if that TFM is selected, so unrelated
  `SlantFont` entries in the full map are harmless.
- `/Widths` is `divide_scaled(FontInfo::char_width(code), font_size, 4)`
  printed as thousandths of an em with one decimal digit; FirstChar/LastChar
  are the used-code range within `bc..=ec`.  `/Differences` uses the actual
  encoding names for the codes used by the document (matching pdfTeX's
  encoding optimisation); ToUnicode remains encoding-wide, as required.
- Full Type 1 program embedding: PFB clear+encrypted bytes, `/Length1`
  clear length, `/Length2` encrypted length, `/Length3 0`.  No subset tag,
  `/CharSet` or re-encrypted CharStrings; these are permitted full-embedding
  differences under design §8.5.  Descriptor FontName/FontBBox/ItalicAngle
  come from the Type 1 program, Ascent/CapHeight/Descent/StemV/XHeight from
  the pdfTeX TFM fallback formulas.  AFM data is not used for placement.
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
- `s2-multisz` — cmr10 at 10pt and 11pt share the canonical `/F1` object.
- `s2-ligature` — `ffi`/`fi` ligatures, italic correction, kerns, an inline
  rule and text after a rule paint at exact positions; the diagnostic list is
  not painted.
- Missing map entry, missing encoding file, missing PFB and `.ttf` map
  formats are live negative tests: each fails visibly and writes no PDF.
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
same 144 dpi raster, and the real-format ToUnicode CMap.  The run also logs
three recoverable `Undefined control sequence` errors for `\tex_unskip:D`
during LaTeX's `para/end` and output-box reinsertion hooks.  Exact next
blocker: `\unskip` is not a registered primitive (`PRIMITIVES.md` status
`missing`), so the expl3 alias is undefined; this is not stubbed or hidden.
No article/PDF parity is claimed beyond this smoke.

## Scope boundaries / debts

- No subsetting: font files are fully embedded and `/BaseFont` has no subset
  tag; `/CharSet` is omitted.  File bytes and size differ from pdfTeX.
- Descriptor-only values are close but not byte-identical (e.g. StemV uses
  the TFM period-width fallback; pdfTeX may read another value from the
  font).  The gate does not use descriptor metrics for placement.
- Only the default `pdftex.map`; runtime `\pdfmapfile`/`\pdfmapline` remain
  later.  VF/TTF/PK, synthetic/transformed fonts and non-embedded fonts are
  explicit errors, not silently approximated.
- No leaders painting, images/forms/links/colour/specials, or full
  pdfTeX font parity is claimed.
