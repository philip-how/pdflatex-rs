# M3.11 imported-font replacement and native map encodings

Status: implemented on `t3/fix-imported-font-encoding`, based on the
virtual-font candidate `34042c7`.  This is a runtime loader-policy correction;
serialized schema **31** and every persistent DTO are unchanged.  It repairs
the real Adam paper (`1412.6980v9`) import without a substitute face, a
built-in/`.notdef` fallback, a map alias, `\pdfinclusioncopyfonts=1`, or a
production TeX-tool subprocess.

Authoritative pinned sources (`pdfTeX 1.40.29`): `pdftoepdf.cc`
(`copyFont`), `mapfile.c` (`fm_valid_for_font_replacement`,
`lookup_fontmap`), `writefont.c` (`create_fontdictionary`), `writet1.c`
(`t1_subset_ascii_part`) and `epdf.c` (`epdf_create_fontdescriptor`,
`epdf_mark_glyphs`, `embed_whole_font`).  `pdftex.web` at
`a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`
is unchanged.

## Source contract

The two paths share the map-selected program/descriptor but not the encoding
policy:

- A native TFM face goes through `create_fontdictionary` (`writefont.c:630`).
  Only when the selected map entry is re-encoded does it call
  `get_fe_entry(fm->encname)`.  A missing `.enc` is therefore a real native
  failure, and the `.enc` vector participates in `/Differences`,
  subset glyph marking and the CMap name.
- An imported embedded Type 1/Type 1C face goes through
  `lookup_fontmap` (`mapfile.c:704`) and
  `epdf_create_fontdescriptor` (`epdf.c`).  `lookup_fontmap` validates only
  that the selected program file exists (`fm_valid_for_font_replacement`,
  `mapfile.c:684`); it does not open `fm->encname`.  `epdf.c` registers the
  descriptor and glyph set and never calls `get_fe_entry`.
- `copyFont` (`pdftoepdf.cc:467-482`) then writes the imported dictionary's
  own `/Widths`, `/Encoding` and `/ToUnicode`; `addEncoding(gfont)` derives
  the replacement `/Encoding` from the source font.  For a subsetted
  replacement program, `writet1.c:1336` reads the Type 1 program's builtin
  `/Encoding`, not the map `.enc`.  The map `.enc` is an unrelated native
  re-encoding in this path.
- Descriptor/program identity stays the source `fd_tree`/`ff_tree` identity:
  the exact `<fontfile` bytes plus slant/extend.  A native TFM face and an
  imported replacement selecting the same program legitimately share the
  descriptor/FontFile object while keeping their own font dictionaries,
  Widths, Encoding and CMap.

## Root cause and repair

`FontCache::replacement_face` passed the map entry to the single native
`load_face` helper.  That helper resolved `entry.encoding_file` through
kpathsea for every face, so importing `0_adam_main.pdf` selected the first
`NimbusRomNo9L-Regu` PostScript link (`ptmr8g`, `groff.enc`,
`utmr8a.pfb`) and failed even though the pinned importer never reads
`groff.enc`.  `groff.enc` is absent from the host image; the source import
still succeeds.

The loader now takes a typed policy:

- `FaceLoadPolicy::Native` keeps the existing map-`.enc` lookup, cached
  `enc_file`, native `/Differences`/CMap behavior, and the visible
  `encoding file not found: ...` failure.
- `FaceLoadPolicy::EmbeddedReplacement` parses the real Type 1 program and
  its builtin encoding but does not resolve `entry.encoding_file`; it records
  no map `enc_file`.  The imported source encoding remains the separate
  `sourcefont` extraction used by `copyFont`, and `subsetCharSet` marking is
  still `epdf_mark_glyphs`/`embed_whole_font` only.

No `.enc` is invented or silently substituted, no `builtinEncoding` or
`.notdef` vector is fabricated, and the first-PostScript-link selection,
loaded-program pinning, runtime map invalidation, program/descriptor sharing
and source-document `InObj` lifetime are unchanged.

## Evidence

Reproducer with `pdf-text.pdf` (CMR10, source `/Widths`, `/CharSet`,
`/ToUnicode`) and a local map whose selected line is

```text
cmr10 CMR10 " T1Encoding ReEncodeFont " <missing-native.enc <cmbx10.pfb
```

pre-fix: candidate exits 1 with
`! pdfTeX error (image): encoding file not found: missing-native.enc.` and
writes no PDF; pinned pdfTeX exits 0 and writes the CMBX10 replacement.
Post-fix: candidate exits 0, and `scripts/pdf-verify.py` plus
`scripts/pdf-fonts.py` match the pinned oracle on media, normalized page/form
streams, 144 dpi raster, replacement identity, source Widths, source Encoding
and source ToUnicode.  The same map entry used by native `cmr10` still exits
1 with `encoding file not found: missing-native.enc` and no PDF;
`\pdfinclusioncopyfonts=1` still copies the source CMR10 face.

Committed gates:

- `m311-pdf-fontbadenc` — the positive imported replacement with the missing
  native `.enc`, plus the native negative and `copyfonts=1` source controls in
  the same Rust test.
- `m311-pdf-fontencimport` / `m311-pdf-fontencnative` — imported and native
  faces share one descriptor/program (same `cmbx10.pfb`) but keep different
  valid encodings, source Widths/Encoding/ToUnicode and native TFM
  Widths/`8a.enc`, in both registration orders.

Actual unmodified Adam (`bench/texbench --candidate vm --suite all --cases
adam`, retained schema-31 format, frozen `SOURCE_DATE_EPOCH`) now exits 0
with no TeX errors, writes 15 pages, and passes gate, target and byte-exact
auxiliary comparison.  All 15 page rasters are exact at 144 dpi
(0 changed pixels), glyph counts match, and font/CMap gates pass.  Evidence:
`/tmp/opencode/imported-font-encoding-final/adam/report.json`,
`/tmp/opencode/imported-font-encoding-final/adam/adam/{candidate,reference}/arxiv.log`.
The earlier corpus-readiness report predates this correction; its Adam
`groff.enc` row is superseded, not a remaining limit.

At this source head the full suite is 474 passed / 0 failed / 12 ignored
(180 `lrs-vm` library, 247 `pdf_shipout`, 24 format, 329 gated traces,
plus the existing kpse, driver and glyph-map tests).  The retained genuine
schema-31 format (11,325,970 bytes, SHA256
`5e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769`)
still loads; no format rebuild or serialized-layout change was needed.
Focused VF controls at the same head still pass: installed Times one-word
output matches the pinned reference on streams/rasters/fonts/CMap/aux,
`m315-times-vf`, `m315-times-forms`, `m315-vf-expansion`,
`m315-encoding-share` and the nested-packet gate, and the actual `gan`
paper passes gate, target and aux.  Log:
`/tmp/opencode/imported-font-encoding-final/full-suite.log`.


## Bounds

- The replacement path remains Type 1/Type 1C only; TrueType, CID CFF,
  transformed maps, no-embed entries, JBIG2 and full output object streams
  keep their documented limits.
- Full program embedding remains the accepted local allowance where
  source pdfTeX would subset; source glyphs/widths/encoding/CMap and the
  selected map program are the contract.
- Native Type 1 builtin-encoding parsing is untouched; the separate
  `HiggsEncoding` variant is not part of this policy and remains a reported
  issue.
- No whole-corpus or whole-paper claim follows from the Adam case.  Other
  corpus blockers (VF-layout differences, `\leftmarginkern`, quoted-word
  hyphenation, etc.) are managed by their own tracks.
