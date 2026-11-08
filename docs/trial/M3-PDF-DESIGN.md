# M3 PDF backend: design and `lrs-pdf` reuse audit

Status: **WIP outline**, no implementation. This document is the design
input for the manager's Sol-high review before any M3 backend code is
assigned. It does not modify `PLAN.md`, engine source, tests, or the active
M2e pagebuilder branch.

Branch: `t3/2cc3058c`, based on the reviewed `dd6597e` tree
(`PASSING=265`, format schema 10). Only this document is intended to be
committed.

## 1. Scope and non-goals

- Native Rust shipout/PDF writer for `lrs-vm`; no `pdftex` subprocess in
  production.
- Lossless consumption of TeX boxes and whatsits, with explicit ownership.
- Audit what in `crates/lrs-pdf` can be reused, what needs isolation, and
  what is tied to the old `lrs-layout` document model/calibration/float
  positioning.
- First reviewable slice: rules, basic Type1 glyphs, h/vboxes, and
  line-broken text with genuine PDF output. Everything else gets an
  explicit later layer.

## 2. Verified findings (source + live probes)

The findings below are facts checked in the tree or with the pinned pdfTeX
binary.  Recommendations are in sections 3-11, not here.

| # | Verified finding | Evidence |
|---|---|---|
| F1 | `lrs-pdf`'s public writer is not a VM backend: `write_pdf` takes `&LayoutResult`, `&FontBook`, `&ImageStore`, and `lrs-pdf` depends on `lrs-layout` and `lrs-tex`. | `crates/lrs-pdf/src/lib.rs:5-8`, `.../writer.rs:109-127` |
| F2 | The old writer is float-positioned: it imports `to_bp` and converts page/media/text positions through `f64`. | `writer.rs:6`, `:270-277`, `:1648-1687`, `:1744` |
| F3 | The old writer contains per-document/per-font calibration and substitution, so it must not be reused as policy: hard-coded Nimbus/LM vertical metrics, a `zero_lm_roman10_descriptor` option, name-inferred font names/faces, and bare-article anchor offsets. | `writer.rs:38-39`, `:728-744`, `:881-887`, `:2358-2406`, `:2830-2884`, `:2886-2915` |
| F4 | `lrs-pdf`'s Type1 support is a self-contained PFB/AFM/CharStrings parser, but its encoding vocabulary is only hard-coded T1/OT1 tables. It does not parse `pdftex.map`, `.enc` files, `/StandardEncoding`, or a font's own `/Encoding` for naming policy. | `type1.rs:9-266`, `:275-308`, `:459-488`, `:493-572` |
| F5 | The Type1 subsetter rewrites a `/Encoding 256 array` from T1 names and re-encrypts a reconstructed `/CharStrings` dictionary. The byte mechanics are reusable after isolation, but the encoding/name policy is not pdfTeX's map/encoding policy. | `type1.rs:459-488`, `:493-572`, `:607-660` |
| F6 | `subset.rs` is a TrueType-only subsetter (Identity-H, `glyf`/`loca`); it has no role in the pinned Type1/pdfTeX target. | `subset.rs:1-184` |
| F7 | Image decoding is not in `lrs-pdf`: it is in `lrs-layout/src/image.rs` (PNG/JPEG/PDF import) and the writer expects already-decoded `ImageData`. PNG alpha becomes an SMask; JPEG DCT is passed through only when untrimmed. The PDF-import path uses `lopdf` and contains a `65781.598 sp/bp` calibration constant for `\pdfrefximage` sizes. | `lrs-pdf/src/writer.rs:1496-1602`; `lrs-layout/src/image.rs:413-454`, `:499-545`, `:586-632` |
| F8 | The object writer is a private `ObjectStore` with reserve/add/set and a conventional `xref`/`trailer`; no `/ID`, no object streams, and stream compression is fixed to `flate2::Compression::fast` with an "uncompressed if smaller" rule. | `writer.rs:1605-1619`, `:2782-2811`, `:3106-3158` |
| F9 | Colour, links and annotations are old-layout-specific: colours are packed `u32` RGB emitted as `rg`; links are only URI `/Link` annotations with a hard-coded cyan border; there is no colour stack, CMYK, named destination policy, or general annotation model. Form support only imports a page from a `lopdf` document. | `writer.rs:208-217`, `:1140-1221`, `:1747-1754`, `:2030-2044` |
| F10 | `pdfstate.rs` is **not** PDF page/object state: it is pdfTeX's PRNG (`random_seed`, lagged Fibonacci) and timer state. It is serialized, but there is no page/object/resource/font state in it. | `crates/lrs-vm/src/pdfstate.rs:210-359`; `snapshot.rs:94` |
| F11 | The existing deferred-file hook `out_what` handles only `Open`/`Write`/`Close`; its `_ => {}` arm silently ignores `Special`, `Language` and `Pdf` whatsits. | `crates/lrs-vm/src/io.rs:246-266` |
| F12 | `Whatsit::Pdf` is only a placeholder (`Literal` token list, `Destination`, catch-all `Other`); the backend primitives `\pdfliteral`, `\special`, `\shipout`, `\pdfdest`, `\pdfstartlink`, `\pdfxform`, `\pdfobj` are missing. | `crates/lrs-vm/src/nodes.rs:334-363`; `docs/trial/PRIMITIVES.md:363-493`, `:517`, `:529` |
| F13 | The stable node/font API is sufficient for a read-only shipout boundary: `NodeId` is a typed handle; `NodeArena::get/link` expose read access; `NodeArena::flush_node_list` recursively frees boxes, ligature diagnostic lists, discretionaries, leaders, noads, choices, adjustments and insertions. `BoxNode`/`FontInfo` are plain typed data. | `crates/lrs-vm/src/nodes.rs:72-82`, `:486-553`, `:808-811`, `:872-923`, `:986-1109`; `fonts.rs:91-208` |
| F14 | Running rule dimensions are represented by `NULL_FLAG`; `hpack`/`vpack` do not resolve them and deliberately let a child rule's running height/depth/width contribute zero to the parent box dimensions. The shipout pass must resolve running dimensions from the enclosing box, or must reject a box where they cannot be resolved. | `nodes.rs:16`, `:1805-1823`, `:1969-1977`, `:2465-2489`; live `\setbox0=\hbox{\vrule width 1pt}\showbox0` prints `\rule(*+*)x1.0` with box `0.0+0.0` |
| F15 | The M2e pagebuilder candidate (read-only: `origin/t3/dbbf88eb` at `75fe849`, schema 12, 286 gates) packs the page into box 255 in `fire_up`, runs the real `\output` routine, and explicitly leaves `\shipout` and default output to M3. It documents that a real shipout must reset `\deadcycles`; its tests manually set `\global\deadcycles=0` because no shipout exists. | `origin/t3/dbbf88eb:docs/trial/M2-PAGES.md`, "Default shipout / PDF boundary" and "Ownership and lifetime" |
| F16 | `\pdfglyphtounicode` is missing although `latex.ltx` executes it during format build; it is the current unstubbed format blocker after M2e's mark classes. The mapping is a global, non-group-local table and survives a format dump/reload. | `docs/trial/PRIMITIVES.md:180`, `:597`; M2-PAGES.md above; probes below |
| F17 | The mapping value is a sequence of Unicode scalar values written as whitespace-separated hex tokens. Each value is emitted as UTF-16 code units: `1F600` becomes `D83D DE00`; `0041 00` becomes `004100`; a duplicate definition replaces the earlier one; an empty definition gives pdfTeX's "no GlyphToUnicode entry has been inserted yet" warning and no usable entry. | probes `gtu*.tex` below |
| F18 | `\pdfgentounicode` defaults to 0 in raw pdfTeX, but the LaTeX kernel sets it to 1 and loads `glyphtounicode.tex` (5,505 calls) plus `glyphtounicode-cmex.tex` (132 calls). The resulting ToUnicode CMap is encoding-wide (all code slots with a known mapping), not merely used glyphs. | `latex.ltx:22488-22526`; `kpsewhich glyphtounicode.tex`; probes `gtu7.tex`/`gtu8.tex` |
| F19 | pdfTeX's raw defaults in a normal run are `pdfoutput=1`, A4 media, `pdfminorversion=7`, `pdfobjcompresslevel=2`, `pdfcompresslevel=9`, `pdfdecimaldigits=3`; these are set by `pdftexconfig.tex`, which `pdflatex.ini` inputs. `lrs-vm` currently sets only a subset of pdfTeX defaults (for example `pdfcompresslevel=9`, `pdfdecimaldigits=3`, `pdfminorversion=4`) in `eqtb.rs`; page width/height, `pdfoutput` and `pdfobjcompresslevel` must come from executed config or explicit M3 defaults. | `pdftexconfig.tex:1-18`; `crates/lrs-vm/src/eqtb.rs:1573-1596`; probe `pdftex` normal vs `-ini` |
| F20 | `lrs-pdf` font resource names are old-pipeline names (`F{old FontId+1}`); pdfTeX's content stream uses its own `/F...` names (observed `/F1`, `/F51`, `/F4`). Font resource names are part of the normalized content-stream target, so a new writer must allocate names by a ported pdfTeX rule, not inherit old IDs. | `writer.rs:688`, `:925`; probes `s2-glyphs.pdf`, `fonts.pdf` |

### Probe evidence used above

All probes are in the untracked scratch directory
`/tmp/opencode/m3probes`; no repository source was changed.  The pinned
binary is:

```
pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)
```

`\pdfglyphtounicode` probes (normal pdftex, not LaTeX):

```
\pdfgentounicode=0                       -> no /ToUnicode object
\pdfglyphtounicode{A}{1F600}             -> <41> <D83DDE00>
\pdfglyphtounicode{A}{0066 0066}         -> <41> <00660066>
\pdfglyphtounicode{A}{0041 00}           -> <41> <004100>
\pdfglyphtounicode{A}{ZZZZ}              -> warning; no map entry
\pdfglyphtounicode{A}{110000}            -> "value out of range [0,10FFFF]"; no usable entry
\pdfglyphtounicode{A}{0041} (twice)      -> last definition wins
```

The empty definition produced:

```
pdfTeX warning: pdftex: no GlyphToUnicode entry has been inserted yet!
```

Format persistence was checked by dumping a small plain-based format after
`\pdfglyphtounicode{A}{1F600}` and `\pdfgentounicode=1`, then reloading it
with `pdftex -fmt=mapdump2 mapuse2.tex`: the generated CMap still contained
`<41> <D83DDE00>`.  The real LaTeX kernel path is
`latex.ltx:22488-22526`, which loads both glyph-list files and sets
`\pdfgentounicode=1`.

Glyph/encoding probes:

```
\font\tenrm=cmr10      -> /BaseFont ...+CMR10, no /Encoding, no /ToUnicode at default
                         /FirstChar 65 /LastChar 105 /Widths [all codes in range]
\font\tentt=ecrm1000   -> /Encoding << /Differences [65 /A 73 /I 86 /V 102 /f 105 /i] >>
                         map line: ecrm1000 SFRM1000 " T1Encoding ReEncodeFont "
                                   <cm-super-t1.enc <sfrm1000.pfb
```

The full ToUnicode for `cmr10` (`\pdfgentounicode=1`, with maps loaded)
contains code 0x41 -> U+0041 and ligature slots 0x0B..0x0F -> `ff`, `fi`,
`fl`, `ffi`, `ffl`; for `ecrm1000` it contains 95 code slots from the
`cm-super-t1.enc` encoding (for example 0x20 -> U+2423 and 0xDF ->
U+0053 U+0053).  This is encoding-wide output, not a used-glyph subset.

Rule/coordinate probe (`s1-rules.tex`, 200pt x 100pt media, origin 10pt/20pt):

```
MediaBox: [0 0 199.253 99.626]
q
1 0 0 1 9.963 76.712 cm
0 0 29.888 2.989 re f
Q
...
```

A rule's PDF position is the origin plus the TeX position; the page top is
`pdfpageheight - (pdfvorigin + voffset)`.  The top rule's top edge is exactly
20pt below the page top; the observed y values are `99.626 - 22.914 =
76.712` style differences on a 0.001bp raster.  `pdfpagewidth=200pt`
becomes `199.253`, so `sp -> bp` uses the TeX 72.27/72 factor, not 1bp per
TeX pt.  With `\hoffset=10pt` and `\pdfhorigin=10pt`, the rule centre was
20.423bp = 20pt converted plus half the 1pt width; `\voffset` behaves the
same way vertically.

## 3. Reuse matrix for `crates/lrs-pdf`

**Decision: do not make `lrs-vm` depend on `lrs-pdf`.**  Its public API and
data types are the old document model.  A new `lrs-vm::pdf` module (or an
isolated GPL-compatible helper module) owns shipout.  Low-level code may be
copied/adapted only after isolation and revalidation.

| `lrs-pdf` component | Classification | Decision |
|---|---|---|
| `type1::pfb_parts`, eexec/CharStrings parsing | reusable after small isolation | Keep the byte-level PFB split and `type1_crypt`/CharStrings parser.  Make it encoding-agnostic.  Recheck the re-encrypted private section against `writet1.c`. |
| `type1::Type1Font::subset` | reusable after small isolation | Reuse the glyph-name subset mechanics only after replacing T1/OT1 policy with `pdftex.map` + actual `/Encoding`/`.enc` names.  Revalidate length/`lenIV`/`/Subrs` handling against pdfTeX. |
| AFM parser (`type1::Afm`) | reusable after small isolation | Descriptor-only helper.  Never use AFM advances for placement or `/Widths`; TFM `FontInfo` widths are authoritative. |
| Type1 encoding, `/Differences`, glyph names, subset tags | incompatible as-is | Hard-coded T1/OT1 and FNV tags.  New map/enc parser and pdfTeX-compatible naming required. |
| `subset.rs` TrueType subsetter | not applicable | Pinned target is Type1; do not use in M3.1/M3.2. |
| Image PNG/JPEG decoding (in `lrs-layout`) | reusable after small isolation | Extract the generic decoder, remove the `65781.598` calibration and old `ImageData`; add explicit CMYK/indexed/16-bit behaviour.  Do not use the old PDF-page importer. |
| Image XObject writer | incompatible as-is | It is bound to `ImageStore`, old trim/DPI rules, and `lopdf` page import.  New `PdfImage` resource type. |
| Flate compression helper | reusable after small isolation | Keep `flate2`; make compression level a parameter, support `pdfcompresslevel`, and do not silently fall back to uncompressed if pdfTeX would compress. |
| Object store / xref / trailer | reusable after small isolation | Reuse the reserve/add/set shape, but add typed `PdfObjId`, `/ID`, info dict, deterministic order and version/compression config.  Conventional xref is acceptable at first; object streams later. |
| `divide_scaled` and milli-bp formatting | reusable after small isolation | Move to an integer-only utility; inputs must be scaled points, not `f64` points.  Do not reuse `to_bp` float paths. |
| Text/TJ emission and `Group`/`TextStream` | incompatible as-is | Bound to `FontBook`, `t1_codes`, `pdf_advance`, old glyph IDs and `f64` positions.  Re-port pdfTeX's `pdf_delta_h`/TJ logic against `FontInfo` and integer sp. |
| Colour (`u32` RGB), URI links, annotations | incompatible as-is | New colour-stack, destination and annotation model.  Only PDF syntax helpers (`pdf_name`, escaping, number formatting) are candidates. |
| PDF page import/forms (`import_pdf_page`) | incompatible as-is | `lopdf` + old layout resources; new Form XObject API later. |
| Outlines, page labels, destination anchors, `write_info` | incompatible as-is | Old layout/heading model and per-paper offsets; new PDF metadata/outline model later. |
| Font descriptors and hard-coded metrics | incompatible as-is | Calibration/font substitution prohibited by PLAN:43-52.  Use TFM + Type1/AFM + map; error rather than substitute. |
| `write_pdf`/`write_pdf_cached` | incompatible as-is | Do not call; do not route VM boxes through `LayoutResult`. |

## 4. Proposed module/API contract

TBD.

## 5. Coordinate and rounding boundary

TBD.

## 6. Traversal, ownership, and error paths

TBD.

## 7. Pagebuilder/output/dead-cycle boundary

TBD.

## 8. Fonts, encodings, and ToUnicode

TBD.

## 9. Resources, output mode, metadata, reproducibility, later features

TBD.

## 10. First implementation milestone and ordering

TBD.

## 11. Smoke sources and oracle commands

TBD.

## 12. Open questions for M2e/manager

TBD.

## 13. Evidence and available tools

TBD.
