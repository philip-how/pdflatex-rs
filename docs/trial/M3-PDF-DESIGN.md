# M3 PDF backend: design and `lrs-pdf` reuse audit

Status: **design complete, no implementation.** This document is the design
input for the manager's Sol-high review before any M3 backend code is
assigned. It does not modify `PLAN.md`, engine source or tests; M2e is
already reviewed and merged into the design base.

Branch: `t3/m3-pdf-design-audit`, based on reviewed main `bcf7d9c`
(source merge `f6eda68`; M2e Sol fixes `a98bd44`; `PASSING=290`, format
schema 12).  The stable M2e page/box-255/output ownership contract is
`docs/trial/M2-PAGES.md`; it is merged main, not an unreviewed candidate.
This task changes only `docs/trial/M3-PDF-DESIGN.md`; the latest main was
merged into the feature branch to keep the design base current.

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
| F10 | `pdfstate.rs` is **not** PDF page/object state: it is pdfTeX's PRNG (`random_seed`, lagged Fibonacci) and timer state. It is serialized, but there is no page/object/resource/font state in it. | `crates/lrs-vm/src/pdfstate.rs:210-359`; `snapshot.rs:104` |
| F11 | The existing deferred-file hook `out_what` handles only `Open`/`Write`/`Close`; its `_ => {}` arm silently ignores `Special`, `Language` and `Pdf` whatsits. | `crates/lrs-vm/src/io.rs:246-266` |
| F12 | `Whatsit::Pdf` is only a placeholder (`Literal` token list, `Destination`, catch-all `Other`); the backend primitives `\pdfliteral`, `\special`, `\shipout`, `\pdfdest`, `\pdfstartlink`, `\pdfxform`, `\pdfobj` are missing. | `crates/lrs-vm/src/nodes.rs:334-363`; `docs/trial/PRIMITIVES.md:363-493`, `:517`, `:529` |
| F13 | The stable node/font API is sufficient for a read-only shipout boundary: `NodeId` is a typed handle; `NodeArena::get/link` expose read access; `NodeArena::flush_node_list` recursively frees boxes, ligature diagnostic lists, discretionaries, leaders, noads, choices, adjustments and insertions. `BoxNode`/`FontInfo` are plain typed data. | `crates/lrs-vm/src/nodes.rs:72-82`, `:486-556`, `:820-823`, `:893-958`, `:1000-1125`; `fonts.rs:93-208` |
| F14 | Running rule dimensions are represented by `NULL_FLAG`; `hpack`/`vpack` do not resolve them and deliberately let a child rule's running height/depth/width contribute zero to the parent box dimensions. The shipout pass must resolve running dimensions from the enclosing box, or must reject a box where they cannot be resolved. | `nodes.rs:16`, `:1829-1846`, `:1983-1993`, `:2493-2518`; live `\setbox0=\hbox{\vrule width 1pt}\showbox0` prints `\rule(*+*)x1.0` with box `0.0+0.0` |
| F15 | The merged M2e pagebuilder (`f6eda68` + `a98bd44`, main `bcf7d9c`, schema 12, 290 gates) packs the page into box 255 in `fire_up`, runs the real `\output` routine, and explicitly leaves `\shipout` and default output to M3. It documents that a real shipout must reset `\deadcycles`; its tests manually set `\global\deadcycles=0` because no shipout exists. | `docs/trial/M2-PAGES.md:121-139`, "Ownership and lifetime" |
| F16 | `\pdfglyphtounicode` is missing although `latex.ltx` executes it during format build; it is the current unstubbed format blocker after M2e's mark classes. The mapping is a global, non-group-local table and survives a format dump/reload. | `docs/trial/PRIMITIVES.md:180`, `:597`; M2-PAGES.md above; probes below |
| F17 | The mapping value is a sequence of Unicode scalar values written as whitespace-separated hex tokens. Each value is emitted as UTF-16 code units: `1F600` becomes `D83D DE00`; `0041 00` becomes `004100`; a duplicate valid definition replaces the earlier one. Empty/malformed input warns and leaves an existing valid mapping unchanged; a syntactically valid value above U+10FFFF warns and leaves no usable mapping (the probe's previous entry disappeared). | probes `gtu*.tex` below |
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
\pdfglyphtounicode{A}{ZZZZ}              -> warning; preserves an existing valid A map
\pdfglyphtounicode{A}{110000}            -> "value out of range [0,10FFFF]"; no usable entry
\pdfglyphtounicode{A}{0041} (twice)      -> last definition wins
\pdfglyphtounicode{A}{0041} then {A}{}   -> warning; <41> <0041> remains
```

An empty definition with no other mapping produced both:

```
pdfTeX warning: pdftex: ToUnicode: invalid parameter(s): `A' => `'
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
`fl`, `ffi`, `ffl`; for `ecrm1000` it contains 94 code slots from the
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

### 4.1 Placement

Put the backend in a new module tree owned by `lrs-vm`, for example:

```text
crates/lrs-vm/src/pdf/
    mod.rs          PdfDocument, PdfConfig, ShipoutRequest/Outcome/Error
    object.rs       PdfObjId, PdfRef, ObjectStore, xref/trailer
    shipout.rs      ShipoutBox/Job, list traversal, page finalization
    content.rs      PdfPageBuilder, integer position writer, rule/glue/leader emission
    page.rs         PageResources, PdfPage, media/attrs
    font/
        mod.rs      FontRegistry, PdfFontFace, FontResource
        map.rs      pdftex.map parser
        enc.rs      .enc, Type1 built-in and StandardEncoding
        type1.rs    PFB/eexec/CharStrings and optional subsetting
        tounicode.rs GlyphToUnicode and ToUnicode CMap generation
    image.rs        later layer
    link.rs         later layer
    form.rs         later layer
    special.rs      later layer, SpecialHandler
```

No `lrs-pdf`, `lrs-tex`, `lrs-layout` or `lrs-engine` dependency.  The
backend may call `lrs-kpse` (already a `lrs-vm` dependency) and `flate2`.
New code in `lrs-vm` is GPL-2.0-or-later.  If low-level `lrs-pdf` code is
copied, preserve its MIT/Apache attribution; MIT/Apache code can be included
in a GPL crate.

### 4.2 Core types

```rust
// page/object identity
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct PdfObjId(u32);          // 1..; 0 means null
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PdfRef(PdfObjId);

pub struct ObjectStore { /* slots: Vec<Option<Vec<u8>>>; next: u32 */ }
impl ObjectStore {
    pub fn reserve(&mut self) -> PdfObjId;
    pub fn put(&mut self, id: PdfObjId, body: Vec<u8>);
    pub fn add(&mut self, body: Vec<u8>) -> PdfObjId;
    pub fn finish(self, catalog: PdfObjId, info: PdfObjId) -> Vec<u8>;
}

// one shipout request; root is consumed, not borrowed
pub struct ShipoutBox(Option<NodeId>);      // private constructor
pub struct ShipoutRequest {
    pub root: ShipoutBox,
    pub source: ShipoutSource,              // Direct | OutputRoutine | DefaultOutput
}

pub struct ShipoutOutcome {
    pub page: PdfObjId,
    pub page_number: i32,                   // for `[n]` log/`\count`
}

pub enum ShipoutError {
    PdfOutputDisabled,
    UnsupportedNode { node: &'static str, at: NodeId },
    UnsupportedWhatsit { node: &'static str, at: NodeId },
    UnsupportedSpecial { at: NodeId, bytes: Vec<u8> },
    MissingFontFace { font: FontId, name: String },
    DimensionOverflow { at: NodeId },
    InvalidPageBox,
    Io(String),
}
```

`ShipoutBox` is constructed only by the `\shipout` scanner after `scan_box`
has transferred ownership.  It has `take()` returning the root once; a
second call is `None`.  `Vm::ship_out` takes `ShipoutRequest` by value and is
the only code that may consume the root.  `NodeId` itself remains a Copy
handle; this wrapper makes ownership mistakes visible at the API boundary,
not in the arena.

### 4.3 Backend state and font snapshot

The backend state is **not** format state and must not be serialized into
`.lfmt`:

```rust
pub struct PdfBackend {
    pub document: PdfDocument,
    pub fonts: FontRegistry,                // loaded from map/PFB on demand
    pub page_attrs: Option<TokenList>,      // copied at shipout
}

pub struct PdfDocument {
    objects: ObjectStore,
    pages: Vec<PdfObjId>,
    catalog: CatalogState,
    info: InfoState,
    destinations: BTreeMap<Vec<u8>, Destination>,
    images: BTreeMap<PdfImageKey, PdfObjId>,
    forms: BTreeMap<PdfFormKey, PdfObjId>,
}

pub struct PdfFontFace {
    pub ps_name: Vec<u8>,                   // pdftex.map / PFB name
    pub program: Arc<Type1Program>,         // exact PFB bytes
    pub afm: Option<Arc<Afm>>,
    pub encoding: Encoding,                 // built-in / .enc / Standard
    pub map: FontMapEntry,                  // map flags and names
}

pub struct FontRegistry {
    // keyed by FontInfo.name/area and face, not by Unicode
    faces: BTreeMap<FontFaceKey, Arc<PdfFontFace>>,
}
impl FontRegistry {
    pub fn prepare(&mut self, vm: &Vm) -> Result<(), ShipoutError>;
    pub fn face_for(&self, font: FontId) -> Option<&PdfFontFace>;
}
```

`FontInfo` remains the authoritative TFM record: `char_width/height/depth/
italic` are already scaled `i32` sp (`crates/lrs-vm/src/fonts.rs:136-208`).
`PdfFontFace` carries only the exact Type1 program and encoding metadata.
The registry is rebuilt from `FontInfo.name/area/size` and `pdftex.map`
after a format load; no PFB blob, `Arc`, or `RefCell` enters the format
snapshot.  The snapshot only needs the `\pdfglyphtounicode` mapping and the
normal eqtb parameters (section 8).

### 4.4 Page builder and resources

```rust
pub struct PdfPageBuilder {
    content: Vec<u8>,                       // PDF content stream bytes
    resources: PageResources,
    annotations: Vec<Annotation>,
    attrs: Option<TokenList>,               // \pdfpageattr
    group: Option<TransparencyGroup>,
}

pub struct PageResources {
    fonts: BTreeMap<FontResourceKey, PdfName>,
    xobjects: BTreeMap<XObjectKey, PdfName>,
    ext_gstates: BTreeMap<ExtGStateKey, PdfName>,
    colorspaces: BTreeMap<ColorSpaceKey, PdfName>,
    patterns: BTreeMap<PatternKey, PdfName>,
    shadings: BTreeMap<ShadingKey, PdfName>,
}

pub struct FontResourceKey {
    pub face: FontFaceKey,                  // ps name + encoding + program
    // size is a `Tf` operand, not a separate font object
}
```

`PageResources::font_name` allocates `/F<n>` deterministically.  The
observed pdfTeX names are the internal font number (`/F1`, `/F4`, `/F20`,
`/F51`) and one PDF font object is shared by the same Type1 face at
different `\font ... at` sizes; the `Tf` size varies in the content stream.
The exact first-use/name rule must be ported and oracle-checked, but it must
not use arbitrary old `FontId`s.  xref object numbering is allowed to
differ; **resource names in content streams are not** for the target
(normalized-content) gate.

`PdfDocument::finish` writes page objects, resource dictionaries, the
catalog, info, xref and trailer.  Font/image/form objects may be finalized
after all pages so used-code unions and widths are complete.  A failed
shipout does not append a page; unreferenced staged objects are harmless
and are not written into the final catalog.

## 5. Coordinate and rounding boundary

### 5.1 Units and representation

- TeX dimensions stay `i32` scaled points (`sp`) for as long as possible.
  Never convert a box position to `f64` and back.
- The only shipout floating-point value is `BoxNode::glue_set: f64`; it is
  used only to compute glue adjustments, exactly where `tex.web` uses
  `glue_ratio` (§625/§634).  It is never stored as a coordinate.
- Internal position type:

```rust
#[derive(Clone, Copy, Debug, Default)]
pub struct SpPoint { pub x: i64, pub y: i64 }  // x right, y down; page top-left origin
```

Use `i64` intermediates and checked arithmetic; a final coordinate must fit
`i32` sp or be reported as `DimensionOverflow`.  Do not wrap.

### 5.2 TeX to PDF mapping

Let:

```text
H  = \pdfpageheight (sp)
W  = \pdfpagewidth  (sp)
XO = \pdfhorigin + \hoffset (sp)
YO = \pdfvorigin + \voffset (sp)
```

A point measured from the page top-left is `(x, y)`.  The PDF user-space
point is:

```text
pdf_x = XO + x
pdf_y = H - (YO + y)          // compute the subtraction in sp, then convert
```

This is important: convert `H - (YO + y)` once, not `H_bp - y_bp`; otherwise
a 0.001bp boundary can shift.  The probe with `pdfpageheight=100pt`,
`pdfvorigin=20pt` and a rule top at 20pt from the page top gave the expected
`99.626 - 22.914 = 76.712`-family values, and the `pdfpageheight=200pt`
paragraph's first baseline matched the same rule.

`sp -> bp` uses TeX's 72.27/72 factor and pdfTeX's `divide_scaled`:

```rust
const SP_PER_BP_SCALED: i64 = 6_578_176; // 65781.76 sp/bp * 100

// Returns milli-bp (1/1000 bp), matching pdf_decimaldigits=3.
pub fn sp_to_millibp(sp: i64, digits: u8) -> Result<i64, ShipoutError>;
```

The implementation should be an integer port of `divide_scaled(s, m, dd)`
with `dd = 5` for coordinates (`s/m * 10^5`; because `m` includes the
factor 100, the result is 1/1000bp) and `round-half-up` exactly as pdfTeX.
The existing `lrs-pdf::divide_scaled` (`writer.rs:557-584`) is a useful
cross-check, but its callers use `f64`; do not copy the callers.  Font
sizes print with four decimals (`9.9626`), positions with
`\pdfdecimaldigits` (default 3), and dimensions with the same bp raster.

### 5.3 Traversal arithmetic

`ShipoutCursor` holds `x`/`y` in sp and the current enclosing box:

```rust
struct ShipoutCursor {
    pos: SpPoint,             // current reference point
    parent: Option<BoxDims>,  // for running rules and leaders
    glue_sign: u8,
    glue_order: u8,
    glue_set: f64,
}
```

- **HList**: iterate child list left-to-right.  A char/ligature advances
  `x` by `FontInfo::char_width(code)`.  A kern advances by its integer
  width.  A glue advances by `width + adjustment`, where adjustment is
  `round(glue_set * stretch)` or `-round(glue_set * shrink)` according to
  `glue_sign/glue_order`.  A child `HList`/`VList`/rule advances by its
  width; `BoxNode.shift` is vertical in an hlist (TeX `\raise`/`\lower`).
- **VList**: iterate top-to-bottom.  Place each box/rule at the current
  top, advance the top by `height + depth`, then apply the item's glue/kern
  in source order.  `BoxNode.shift` is horizontal in a vlist (TeX
  `\moveleft`/`\moveright`).  `\baselineskip` glue is already in the list;
  shipout must not add interline glue again.
- **Rules**: resolve `NULL_FLAG` from the enclosing box: a running width
  uses the parent width; running height/depth use the parent height/depth.
  A missing/negative parent makes the rule an explicit error, not a silent
  zero.  Emit pdfTeX's thin-rule optimization rather than always a filled
  rectangle; until that is ported, the gate oracle is the 144dpi raster,
  and normalized-stream equality for thin rules is a later target item.
- **Shift/depth**: apply `shift` with TeX's sign; a box's baseline is
  `top + height`, and its depth extends below.  For `\vtop`, the box's
  post-`vtop_adjust` height/depth are authoritative; do not special-case
  the subtype in shipout.
- **Leaders**: `Node::Glue { leader }` already exists
  (`nodes.rs:537-541`), but `lrs-vm` currently reports `LEADER_SHIP`
  unimplemented (`dispatch.rs:423-425`).  A separate DeepSeek leaders
  scanner/list slice is starting on this existing representation; M3 must
  not wait for it and must not mutate its source.  After glue adjustment,
  repeat the leader box according to `A_LEADERS`/`C_LEADERS`/`X_LEADERS`;
  port the exact count/offset rule from `tex.web` §625.  M3.3b implements
  traversal against whatever reviewed list the leaders slice produces;
  S5 is its oracle, not a first-slice blocker.
- **Whatsits**: execute at their exact list position.  Deferred
  `\write`/`\openout`/`\closeout` call the existing `out_what`; `\special`
  and PDF whatsits call the new sink.  A whatsit never changes the cursor
  unless its own specification says so.
- **Disc/Unset/Noad/Style/Choice/Math/Ins/Mark/Adjust/Span**: these must
  have been eliminated by paragraph/alignment/math/page construction.  An
  unexpected one is `UnsupportedNode` with its `\showbox` name, never a
  silent skip.

Overflow rules: every `x/y` addition uses `checked_add`; the glue adjustment
uses `round(glue_set * total)` with a finite `f64` check and an `i64` range
check; a result outside `i32` sp is `DimensionOverflow`.  A negative glue
width is legal and moves the cursor backward.  A page dimension outside
`i32` sp is `InvalidPageBox`.

### 5.4 Glue rounding

TeX's `glue_set` is `f64` in web2c; round with `floor(x + 0.5)` (the
web2c `round` semantics), not Rust's ties-away-from-zero `f64::round`, and
test negative values against pdfTeX.  The adjusted glue is computed once
per glue node; do not accumulate a floating coordinate.  The existing
`BoxNode` already carries `glue_set`, `glue_sign` and `glue_order`
(`nodes.rs:72-82`), so no new packing state is needed.

## 6. Traversal, ownership, and error paths

### 6.1 Ownership sequence

`\shipout <box>` is a consuming box scan.  The scanner uses the existing
`scan_box`/`box_end` ownership machinery and constructs `ShipoutBox` from
the resulting `NodeId`.  `\box255` voids the register; `\copy255` deep-copies
it first.  The backend never touches the box register directly.

`Vm::ship_out` builds a `ShipoutJob`:

```rust
struct ShipoutJob<'a> {
    vm: &'a mut Vm,
    root: Option<NodeId>,
    page: PdfPageBuilder,
    committed: bool,
}
```

- The root is the single owner.  The job frees it with
  `vm.nodes.flush_node_list(Some(root))` after the content stream and all
  resource references have been generated.  `flush_node_list` already
  descends into box lists, ligature diagnostic lists, discretionaries,
  leaders, noads, choices, adjustments and insertions
  (`nodes.rs:1065-1109`).
- `ShipoutJob`'s `Drop` flushes the root if it is still owned.  The success
  path flushes and sets `root = None` before committing the page; therefore
  a later drop cannot double-free.  An error path drops the page builder and
  flushes the root exactly once.
- A page is committed only after the whole box has been traversed.  If a
  deferred write already happened and a later node fails, the side effect is
  not rolled back (TeX would already have executed it), but the PDF page is
  not committed and the root is freed.  This is the documented partial
  failure behaviour.
- `Ligature.list` is diagnostic component text, not painted; it is still
  owned and freed by `flush_node_list`.  Do not recurse into it as a content
  list.  `Language` whatsit has no PDF output and is explicitly consumed,
  not silently dropped.  `Special` and `Pdf` are never ignored: they call a
  handler or produce `UnsupportedWhatsit`/`UnsupportedSpecial`.

### 6.2 Error policy

Use exhaustive matches on `Node` and `Whatsit`; no wildcard that drops a
future variant.  For the first slice:

- `Ins`, `Mark`, `Adjust` in a shipped box: `UnsupportedNode` with the node
  name.  The pagebuilder must remove them (or define `\holdinginserts`
  behaviour) before `\shipout`.  This is an open M2e interface question.
- `Disc`, `Unset`, `Span`, `Noad`, `Style`, `Choice`, `Math`: construction
  bug or invalid user box; report, do not guess.
- Unknown `PdfWhatsit`/`Special`: report.  A first-slice document using
  `\special` or `\pdfliteral` fails visibly rather than producing a PDF with
  missing content.
- A missing font face/map entry: `MissingFontFace`; never fall back to AFM
  widths, T1 names, or another face.
- `\pdfoutput=0`: `PdfOutputDisabled` (DVI output is not M3).  Do not write
  a PDF or silently ignore `\shipout`.

The error is an engine diagnostic (with the source position if available),
not a panic.  A panic in shipout is a bug; the ownership drop guard still
runs during unwinding, but normal paths return `Result`.

## 7. Pagebuilder/output/dead-cycle boundary

The merged M2e pagebuilder is the reference for page state.  Its
`docs/trial/M2-PAGES.md` (main `bcf7d9c`) establishes:

- `fire_up` packs the page into box 255 and invokes the user's `\output`
  routine; `resume_after_output` checks that box 255 was emptied and folds
  held-over insertions back into the contribution list.
- Inserts, marks and `\vadjust` are page/contribution state; the page
  builder, not the PDF writer, owns them.
- `\shipout` is deliberately undefined; `default_output` is an honest error
  until M3.  The page tests manually reset `\deadcycles` because a real
  `\shipout` would do it.
- `\tracingoutput`'s "Completed box being shipped out" diagnostic and the
  `[n]` page counter are M3 work; `15-page-tracingoutput` is ungated for
  that reason.

Therefore the contract is:

| Owner | Responsibility |
|---|---|
| Pagebuilder (`page.rs`, M2e) | page/contribution lists, breakpoints, inserts, marks, `\vadjust`, box 255 packing, `dead_cycles`, output routine execution, `\output` group, hold/restore insertions, page counters |
| Output routine / `\shipout` scanner | choose and consume the box; `\box255` ownership; `\shipout` invocation; page-level counter/log line |
| M3 shipout | consume that box only; traverse nodes; resolve rules/glue/leaders; emit content/resources; execute deferred whatsits; build a page object; report unsupported nodes; reset `dead_cycles` only after successful shipout |

Concrete rules:

1. `Vm::ship_out` must not run `\output`, `build_page`, `fire_up`, or
   `resume_after_output`.  It is called *from* that machinery (or from an
   explicit user `\shipout`) and must be reentrant-safe only to the extent
   that the pagebuilder already governs output activity.
2. `\shipout` consumes the box argument exactly once.  A successful shipout
   sets `dead_cycles = 0` (pdfTeX behaviour; the M2e tests currently emulate
   this manually) and does **not** modify the page/contribution lists.  The
   exact reset point on an error is an open question; the default proposal
   is reset on success only, then let the pagebuilder's error path decide.
3. `box255` with `\holdinginserts>0` may still contain `Ins` nodes.  The
   pagebuilder/output routine must remove or account for them before M3
   shipout; otherwise M3 returns `UnsupportedNode`.  The same applies to
   `Mark`/`Adjust` if they survive.  This is the most important unresolved
   ownership question because M2e explicitly documents held insertion nodes
   in box 255.
4. The pagebuilder owns page numbers and `\count`/log bookkeeping; M3
   returns `ShipoutOutcome.page_number` and must not print/alter page
   counters by itself.  `\tracingoutput`'s box dump should be emitted at
   the start of the shipout hook, before deferred content-writing whatsits,
   but the exact pdfTeX ordering is an oracle item.
5. `default_output`: now that M2e is merged, the default routine should call
   the same `ship_out` path on box 255 rather than flushing it.  Until M3
   lands, direct user `\shipout` is the only supported entry and default
   output remains an honest error.
6. A user output routine may call `\shipout` multiple times; each call is an
   independent page object and consumes its argument.  The pagebuilder
   decides whether this is legal output activity; M3 does not lock a global
   `output_active` flag.

Open pagebuilder questions are listed in section 12; they must be answered
before assigning M3.1 code.

## 8. Fonts, encodings, and ToUnicode

### 8.1 Glyph mapping is the first M3 prerequisite

`\pdfglyphtounicode` is not a shipout whatsit.  It is an immediate, global
map update.  `latex.ltx:22488-22526` loads `glyphtounicode` and
`glyphtounicode-cmex` during format construction, then sets
`\pdfgentounicode=1`; the map must therefore be saved in the format and
restored by `load_fmt_file`.  A no-op primitive is not acceptable: it would
be a production workaround and would make every later ToUnicode map wrong.

Add a real, dedicated primitive with these semantics (verified against
pdfTeX 1.40.29):

1. Scan two expanded general-text arguments (`{glyph name}` and
   `{unicode hex}`).  Both arguments expand macros; the map update is
   global, is not restored by group exit, and is not deferred to shipout.
   `\immediate\pdfglyphtounicode` also works (the prefix is harmless; the
   update is immediate either way).
2. Glyph names are exact byte strings.  Do not require UTF-8 and do not
   lower-case or normalise them.  The Type1 charstring names are ASCII in
   practice, but the storage type should be `Vec<u8>` so no name is lost.
3. The Unicode argument is whitespace-separated hexadecimal Unicode scalar
   values.  Each value is emitted as UTF-16 code units:
   `1F600 -> [0xD83D, 0xDE00]`; `0041 -> [0x0041]`; `0041 00 ->
   [0x0041, 0x0000]`.
4. Duplicate valid definitions replace the earlier value with no warning
   (verified).  Empty or malformed input (`{A}{}` or `{A}{ZZZZ}`) warns and
   leaves an existing valid mapping intact.  A syntactically valid value
   above U+10FFFF (`{A}{110000}`) warns and leaves no usable mapping; the
   probe showed the prior entry no longer present.  Empty is invalid, not a
   deletion request.
5. The map is not merely used glyphs; it is consulted per font encoding
   code when the font's `/ToUnicode` CMap is generated.  The CMap is
   encoding-wide: for a cmr10 code 0x41 -> U+0041 and ligature slots
   0x0B..0x0F -> `ff`, `fi`, `fl`, `ffi`, `ffl`; ecrm1000 produced 94
   mapped slots from `cm-super-t1.enc` (for example 0x20 -> U+2423 and
   0xDF -> U+0053 U+0053).
6. `\pdfgentounicode=0` suppresses the `/ToUnicode` object entirely.  When
   it is positive and a font has no non-empty entries, pdfTeX emits
   `pdfTeX warning: pdftex: no GlyphToUnicode entry has been inserted
   yet!` and omits the object.  Missing individual glyph names are skipped
   without a warning.
7. A format dump/load must preserve every live entry.  The verified probe
   dumped a plain-based format after `\pdfglyphtounicode{A}{1F600}` and
   reloaded it; the resulting CMap still contained `<41> <D83DDE00>`.
   The real LaTeX format has 5,505 + 132 mapping calls, so the persisted
   map is around 5.6k entries, not a tiny test table.

Storage proposal:

```rust
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct GlyphToUnicode {
    // exact glyph-name bytes -> UTF-16 code units (surrogates allowed)
    entries: std::collections::BTreeMap<Vec<u8>, Vec<u16>>,
}

impl GlyphToUnicode {
    pub fn insert_hex(&mut self, name: &[u8], hex: &[u8]) -> Result<(), GlyphMapError>;
    pub fn get(&self, name: &[u8]) -> Option<&[u16]>;
}
```

Add `glyph_to_unicode: GlyphToUnicode` to the serialized `PdfState` (or a
new serialized `PdfFontState` field beside it).  It must be inside
`FormatState`; a `Host` side table or a lazy load of `glyphtounicode.tex`
at runtime would not preserve user/package overrides and would be wrong.
`\pdfglyphtounicode` itself needs a dedicated command/scanner path in
`pdfext.rs`; it is not an `EXTENSION` number that may be confused with
`\immediate`/`\openout` (the current extension table is only for the
commands already implemented).

Schema coordination: the reviewed main tree is now 12 (M2e merged;
`crates/lrs-vm/src/dump.rs:28`).  M3.0 branches from `bcf7d9c` and takes
**13** for the glyph map (one bump for the persistent table).  Do not
present parallel schema-11/12 trees as mergeable.  The format header must
reject 12 and all older layouts, and a snapshot test must round-trip a
mapping table with non-BMP values and byte keys.

**M3.0 acceptance (independent of shipout):**

- `scripts/vm-latex-fmt.sh none` gets past `latex.ltx:22488` with the real
  primitive, reaches `Beginning to dump`, and produces a reloadable
  `.lfmt`; the first normalized difference is the known dump-statistics
  block, not an undefined `\pdfglyphtounicode`.
- A format built with mappings reloads and still has the same map (not just
  the token/macro text).
- Mapping parser cases match the live pdfTeX outputs in section 2:
  `1F600`, `0066 0066`, `0041 00`, duplicate replacement, `ZZZZ`,
  `110000`, empty/clear, and a group-scope attempt.
- `\pdfgentounicode=0` creates no `/ToUnicode`; positive with no entries
  emits pdfTeX's warning; positive with cmr10/ecrm1000 produces the
  encoding-wide entry set.  This test belongs with M3.2 (font output), not
  M3.0, but the storage API must support it from day one.

### 8.2 Font map and encoding

The backend must load the pinned `pdftex.map` for the active format (the
normal map is `.../fonts/map/pdftex/updmap/pdftex.map`; `lrs-kpse` already
has `Format::Map`, `Enc`, `Type1` and `Afm`).  A map entry is selected by
TFM name, and `FontInfo.name/area/size` supplies the exact TFM record.
Do not infer names from Latin Modern display names or from T1/OT1 tables.

`FontMapEntry` must preserve at least:

```rust
pub struct FontMapEntry {
    pub tfm_name: String,
    pub ps_name: String,                 // /BaseFont without subset tag
    pub font_file: Vec<PathBuf>,         // <foo.pfb
    pub encoding: EncodingSpec,          // builtin | .enc file | ReEncodeFont | Standard
    pub flags: FontMapFlags,             // SlantFont/ExtendFont/NoEmbed, later
    pub synthetic: Option<...>,          // explicitly unsupported at first
}
```

Encoding resolution order must follow pdfTeX:

1. `ReEncodeFont <enc <pfb` -> `.enc` file, applied to the Type1
   `/Encoding`.
2. A map `<pfb` with no encoding -> the Type1 program's built-in
   `/Encoding` (cmr10's clear `/Encoding 256 array`), or
   `/StandardEncoding` when that is what the program declares (sfrm1000).
3. `\pdfmapfile`/`\pdfmapline` runtime additions are a later layer; the
   default map must be loaded before the first Type1 font is resolved.
4. A missing map/font/encoding entry is `MissingFontFace`; never fall back
   to T1 names, AFM advances, or another face.

`Encoding` should be a 256-entry typed table:

```rust
pub struct Encoding {
    pub name: Option<Vec<u8>>,           // e.g. cm-super-t1
    pub glyphs: [Option<Vec<u8>>; 256],  // code -> exact Type1 glyph name
}
```

Parse both `.enc` forms used by TeX Live: a PostScript array
(`/T1Encoding [ /grave /acute ... ]`) and `dup <code> /<name> put`
vectors.  The old `lrs-pdf::rewrite_encoding` only handles
`/Encoding 256 array` with T1/OT1 names (`type1.rs:581-594`), so it cannot
be used for `cm-super-t1.enc` or a general map.

### 8.3 Exact widths and font resources

- Placement and `/Widths` use `FontInfo` TFM values scaled at the current
  font size.  AFM widths are not authoritative; `lrs-pdf`'s fallback to
  `info.width(code)` (`type1.rs:450-454`) is prohibited.
- `/Widths` covers `FirstChar..=LastChar`, which are the minimum/maximum
  used character codes for the font resource (verified: cmr10 used
  A,V,I,f,i -> FirstChar 65, LastChar 105; the array contains every code
  in that range, including unused ones).  Use the exact `divide_scaled`
  arithmetic at the font's quantized size, not `size * width`.
- `/FirstChar`/`/LastChar`/`/Widths` and `/Encoding /Differences` are
  generated from actual code/encoding/glyph-name data.  The old writer's
  hard-coded T1/OT1 name policy and `F{old_id+1}` names are not sufficient.
- The Type1 font object is shared by the same face/encoding at different
  `\font ... at` sizes; only the `Tf` size changes.  Resource names are
  allocated deterministically from the face/encoding and pdfTeX's observed
  internal numbering (`/F1`, `/F4`, `/F20`, `/F51`); port the rule and
  oracle-check it.  Object/xref numbering may differ, but content-stream
  resource names may not for the normalized target.
- `\pdffontname`, `\pdffontobjnum`, `\pdffontsize` are later expandable
  queries; do not fake them now.

### 8.4 ToUnicode generation

At font-resource finalization:

```rust
fn cmap_for_face(
    face: &PdfFontFace,
    map: &GlyphToUnicode,
    gen: bool,
) -> Option<Vec<u8>>
```

Iterate `face.encoding.glyphs[0..=255]`; for every code with a glyph name
and a non-empty `map.get(name)`, emit `<code:02X> <utf16_hex>`.  Use a
single `<00> <FF>` codespace range for simple Type1 fonts, `<0000>
<FFFF>` only for a later CID/TrueType path.  Name the CMap as pdfTeX does:
`TeX-<fontname>-<encodingname>-0` (observed `TeX-cmr10-builtin-0`,
`TeX-ecrm1000-cm-super-t1-0`).  Emit `beginbfchar` in deterministic code
order and split into legal chunks if needed.  Attach `/ToUnicode` only when
at least one entry exists and `\pdfgentounicode > 0`.

The map is consumed by glyph **name**, not by Unicode character or TFM code.
For a font with code 0x0B named `ff`, the value for glyph name `ff` is
used; for a re-encoded font the `.enc` name is authoritative.  This is why
the old `to_unicode_simple` (`writer.rs:928-957`) is not reusable: it maps
old-pipeline glyph IDs through `FontBook.used`, not glyph names/encoding.

### 8.5 Type1 subsetting

M3.2 can embed the full Type1 program first and add subsetting as a separate
reviewable step; the gate requires the same face/glyphs/positions, not the
same file size or subset tag (PLAN:20-29).  When subsetting is added:

- Use the real encoding to choose glyph names; include `.notdef`; preserve
  `/Subrs` and private dictionary structure; revalidate `lenIV`, `eexec`
  and `/CharStrings` lengths against `writet1.c`.
- Do not use the old FNV subset tag as a semantic name; subset tags are
  explicitly outside the gate.  A deterministic tag is fine for
  reproducibility.
- Revalidate the old parser's re-encryption path before trusting it; it is
  `type1.rs:493-572` and `:662-684`, and it has no test coverage in
  `lrs-pdf`.

## 9. Resources, output mode, metadata, reproducibility, later features

### 9.1 `PdfConfig` and output mode

Capture pdfTeX parameters from `State.eqtb` at shipout start; do not keep
references to mutable eqtb.  `PdfConfig` includes at least:

```rust
pub struct PdfConfig {
    pub output: bool,                 // \pdfoutput == 1
    pub draft: bool,                  // \pdfdraftmode > 0
    pub page_width_sp: i32,
    pub page_height_sp: i32,
    pub h_origin_sp: i32,             // pdfhorigin + hoffset
    pub v_origin_sp: i32,             // pdfvorigin + voffset
    pub decimal_digits: u8,           // \pdfdecimaldigits, default 3
    pub compress_level: u8,           // \pdfcompresslevel 0..9
    pub obj_compress_level: u8,       // \pdfobjcompresslevel 0..4
    pub major_version: u8,
    pub minor_version: u8,
    pub info_omit_date: bool,
    pub suppress_ptex_info: bool,
    pub omit_charset: bool,
    pub omit_info_dict: bool,
    pub omit_procset: bool,
}
```

`\pdfoutput=0` is not a supported M3 mode: return `PdfOutputDisabled` and
leave DVI for a separate backend.  `\pdfdraftmode>0` must not write a PDF;
the shipout may still execute bookkeeping/whatsits according to pdfTeX, but
the first slice can reject draft mode explicitly rather than silently
writing.  `\pdfpagewidth/height` must be positive; if zero the exact
pdfTeX fallback (which is not simply `\hsize`/`\vsize`; a probe with zero
page dimensions produced a 151.472 x 150.808bp page) is an open item.  Use
only the executed `pdftexconfig.tex`/format values for normal operation.

`\pdfpageresources`, `\pdfpageattr` and `\pdfpagesattr` are token lists in
eqtb (`assign.rs:1048-1054`).  First slice: if non-empty, either parse the
raw PDF dictionary/attribute syntax and attach it, or fail with a clear
unsupported-config error; never silently ignore.  `\pdfcatalog` is later.

`progname`/`pdftexbanner`: `Host::set_program_name` already controls
kpathsea's `$progname`; the backend must not invent a different banner.
`\pdfcreationdate` is implemented by `pdfutil::creation_date`; keep it.

### 9.2 Object store, xref, trailer and reproducibility

- Use typed `PdfObjId`/`PdfRef` and a document-owned `ObjectStore`.
  Conventional xref and a PDF-1.7 header are enough for the first slice;
  target file byte identity is explicitly not required (PLAN:20-29).
- Add `/Info` and `/ID` deliberately.  `Producer`/`Creator` are allowed to
  differ by the gate; do not copy `lrs-pdf`'s `latex-rs` values as if they
  were pdfTeX.  A useful choice is `Producer (lrs-vm)` with a documented
  version, and a content-derived `/ID`.
- Dates: use `Host`/`SOURCE_DATE_EPOCH`/`FORCE_SOURCE_DATE` semantics
  already tested in `pdfutil::pdf_date` (`pdfutil.rs:172-216`); do not use
  `SystemTime::now` directly in the PDF writer.  With
  `SOURCE_DATE_EPOCH=0` and `FORCE_SOURCE_DATE=1`, two builds should be
  byte-identical for the same input (a separate reproducibility goal, not
  the pdfTeX gate).
- `pdfcompresslevel=0` means no Flate; 1..9 map to `flate2::Compression`.
  The old `Compression::fast` and "fall back to uncompressed" rule
  (`writer.rs:1605-1619`, `:2782-2811`) are not acceptable for exact
  configuration.  Object streams (`pdfobjcompresslevel>0`) are a later
  structural layer; first slice may use a conventional xref, but must
  document the difference and still honor page content/program semantics.
- `pdfobjcompresslevel` default 2 from `pdftexconfig.tex`; if the first
  slice does not implement object streams, it should either force 0
  explicitly in `PdfConfig` (documented) or provide a plain-xref fallback
  while preserving valid PDF.  Do not claim object-stream parity.

### 9.3 Page resources and media

`PageResources` owns per-page names; `PdfDocument` owns the object bodies.
The media box uses the integer `sp_to_millibp` conversion and `fmt` with
at most three decimals.  `\pdfpagewidth=210 true mm`/`\pdfpageheight=297
true mm` from `pdftexconfig.tex` become the observed 595.276 x 841.89bp
MediaBox.  A page's content stream may be uncompressed or Flate-compressed;
the normalized target compares decompressed bytes, not filters.

Resources must be complete before a page object is written.  Fonts/images/
forms referenced only from raw `\pdfpageresources` are not known to the
traversal and are a later feature; do not parse arbitrary PDF text into
objects without a validator.

### 9.4 Links, destinations, images, forms

These are later reviewable layers, in this order:

1. **Destinations and links**: `\pdfdest`, `\pdfstartlink`, `\pdfendlink`,
   `\pdfannot`; typed names, page/XYZ destinations, link rectangles from
   the current content position; annotations on the page, not in the
   content stream.  `\pdfstartlink`/`\pdfendlink` are what hyperref uses;
   no source-order loss.
2. **Images**: `\pdfximage` loads/validates image metadata and reserves an
   image object; `\pdfrefximage` is a whatsit that paints at the current
   position.  Preserve image type/colorspace/interpolation/bbox semantics;
   no `lrs-layout::ImageData` types.
3. **Forms**: `\pdfxform` builds a Form XObject from a consumed box;
   `\pdfrefxform` paints it.  Forms have their own BBox/Matrix/Resources and
   may nest; resource names are local to the form.  A form source box is
   owned by the form creation path until its content is serialized; do not
   paint it on the page by accident.  No annotations inside forms.
4. **Colour stacks, matrices, object references**: `\pdfcolorstack`,
   `\pdfsetmatrix`, `\pdfobj`/`\pdfrefobj`, `\pdfsavepos`; later still.
5. **Metadata/outlines/catalog**: `\pdfinfo`, `\pdfcatalog`, outlines,
   page labels, page attributes; `hyperref` parity is a later layer.

### 9.5 Specials and source-order extension

`Whatsit::Special` must never hit the `_ => {}` arm in `out_what`.  The
shipout sink gets a handler:

```rust
pub trait SpecialHandler {
    fn handle(&mut self, bytes: &[u8], sink: &mut dyn ContentSink)
        -> Result<(), ShipoutError>;
}
```

First slice: a `RejectSpecial` handler returns `UnsupportedSpecial`.
Later `PdfSpecialHandler` recognizes the driver's `pdf:` forms and emits
the corresponding content, preserving source order and graphics-state
stacking.  Unknown specials remain visible errors, not silent drops.  A
special that changes colour/matrix must be paired with the same state
restoration TeX/pdfTeX uses; do not let it leak across a page.

### 9.6 First-slice primitive boundary (honest)

M3.1/M3.2 should implement only:

- `\shipout`, `\pdfoutput` (1 only), `\pdfpagewidth`, `\pdfpageheight`,
  `\pdfhorigin`, `\pdfvorigin`, `\pdfcompresslevel`,
  `\pdfdecimaldigits`, `\pdfminorversion`/`\pdfmajorversion` as read-only
  version configuration, `\pdfdraftmode` as a visible unsupported mode,
  `\pdfgentounicode`, `\pdfglyphtounicode`, `\pdfsuppresswarningdupmap`
  where it affects the map warning.
- `\hbox`, `\vbox`, `\vtop`, `\hrule`, `\vrule`, `\hskip`/`\vskip`,
  `\kern`, `\raise`/`\lower`/`\moveleft`/`\moveright`, `\leaders`
  (traversal only after M2a wires `LEADER_SHIP`), glyph/ligature nodes,
  line-broken paragraphs.
- Deferred `\openout`/`\write`/`\closeout` via `out_what`.

Do **not** claim `\pdfliteral`, `\special`, `\pdfdest`, `\pdfstartlink`,
`\pdfendlink`, `\pdfannot`, `\pdfxform`, `\pdfximage`, `\pdfrefximage`,
`\pdfobj`, `\pdfrefobj`, `\pdfcolorstack`, `\pdfsetmatrix`, `\pdfsavepos`,
`\pdfcatalog`, `\pdfinfo`, `\pdfmapfile` or the other ~100 pdfTeX
pdf-backend primitives in the first slice.  `docs/trial/PRIMITIVES.md`
currently lists the missing set; update it only when a primitive really
works, and leave undefined primitives undefined (`\ifdefined` truth).

## 10. First implementation milestone and ordering

The ordering is deliberately bottom-up.  Each layer has a live pdfTeX
oracle; no layer is accepted by a test that merely asserts our own proposed
data structures.

| Step | Scope | Pass/fail oracle |
|---|---|---|
| **M3.0** glyph map prerequisite | real `\pdfglyphtounicode`, `GlyphToUnicode` storage, format schema 13, dump/reload; no PDF writer | `scripts/vm-latex-fmt.sh none` gets past `latex.ltx:22488`, reaches `Beginning to dump`, and reload works; map parser cases equal pdfTeX outputs; a full 5,505+132-entry format map survives dump/load; no-op/stub is a fail.  M3.2 verifies actual ToUnicode consumption. |
| **M3.1** shipout skeleton, page, rules | `\shipout` consuming a box, `PdfConfig`, `PdfDocument`/`ObjectStore`, media box, hlist/vlist/rule/glue/kern/shift/depth, **no fonts** | S1: exactly 1 page; MediaBox `199.253 x 99.626`; normalized content stream equals pdfTeX's S1 stream; 144dpi PNG is byte-identical with the same renderer.  A page with a missing/unsupported node fails visibly. |
| **M3.2** Type1 glyphs and ToUnicode | `pdftex.map`, Type1 face, built-in/`.enc` encoding, TFM widths, `/FirstChar`/`LastChar`/`/Widths`, `/Differences`, `/ToUnicode`, glyph codes; full embedding first, subsetting a separate follow-up | S2: 2 pages, media exact; same face/glyph code/position for both cmr10 and ecrm1000; `/Encoding`/width semantics match; ToUnicode map equality for cmr10/ecrm1000 with maps loaded; normalized stream and 144dpi raster equal.  A hard-coded T1/OT1 fallback is a fail. |
| **M3.3** line-broken text, vboxes, glue | paragraph line boxes from `line_break`, `glue_set`, interline glue, vbox/vtop, shifts/depth; `\tracingoutput`/`[n]` only if its ordering is settled | S3 and S4: page count/media exact; line baselines and glue-adjusted positions exact; normalized streams equal; 144dpi rasters equal.  Leaders (S5) may remain a separate M3.3b if `LEADER_SHIP` is not wired by M2a. |
| **M3.3b** leaders | `A_LEADERS`/`C_LEADERS`/`X_LEADERS` traversal on the existing `NodeGlue.leader` representation; depends on the separate reviewed leaders scanner/list slice, not on unreviewed source | S5: page count/media exact; repeated-leader positions/counts exact; normalized stream + raster equal. |
| **M3.4** resources/links/dests/specials/colour | page resources, named destinations, URI/internal links, annotations, `\special` handler, colour stack, `\pdfliteral` | hyperref/color/graphicx small sources; page count/media/content stream/annotations/destinations/raster; unknown special fails, never drops silently. |
| **M3.5** images/forms/metadata/outlines | `\pdfximage`/`\pdfrefximage`, `\pdfxform`/`\pdfrefxform`, page/catalog attrs, `\pdfinfo`, `\pdfcatalog`, outlines | Image/form/outline/link small sources; XObject/annotation/outline graph equality at the semantic/gate level; raster; no old `lrs-layout` types. |

The first **coherent implementation milestone** is M3.1 plus M3.2 and
M3.3 for S1-S4.  It is not M3.4/M3.5 and it is not "all pdfTeX primitives".
The glyph-map prerequisite M3.0 should land first because it is required to
build the real LaTeX format honestly and because every later ToUnicode
test depends on it.

## 11. Smoke sources and oracle commands

These are small, self-contained plain pdfTeX sources.  `s1`-`s4` are the
first-milestone set; `s5` is the leaders follow-up.  They were all compiled
with the pinned binary.  The source files live only in the untracked scratch
directory during this audit; the text below is the complete source.

### S1: page media, rules, shifts, depth

```tex
% s1-rules.tex
\pdfpagewidth=200pt \pdfpageheight=100pt
\pdfhorigin=10pt \pdfvorigin=20pt
\shipout\vbox{%
  \hrule width 30pt height 2pt depth 1pt
  \vskip 5pt
  \hbox{\vrule width 10pt height 3pt depth 2pt\hskip 4pt
        \raise 2pt\hbox{\vrule width 1.5pt height 1pt depth 0pt}}%
}
\end
```

Observed reference: 1 page, MediaBox `[0 0 199.253 99.626]`, stream begins
`q 1 0 0 1 9.963 76.712 cm 0 0 29.888 2.989 re f Q ...`, and the third rule
is a stroked 1.494 x 0.996 rectangle.  This catches the rule-centre/half-
width and running-rule issues.

### S2: Type1 built-in encoding and map/enc encoding

```tex
% s2-glyphs.tex
\pdfpagewidth=200pt \pdfpageheight=100pt
\pdfhorigin=10pt \pdfvorigin=20pt
\font\tenrm=cmr10
\font\tentt=ecrm1000
\shipout\hbox{\tenrm AVI f\/i}
\shipout\hbox{\tentt AVIf\/i}
\end
```

Observed reference: 2 pages, same media; page 1 uses `/F1 9.9626 Tf` and
`[(A)111(VI)-333(f)-78(i)]TJ`; page 2 uses `/F51` (ecrm1000 face) and
`[(A)111(VIf)-78(i)]TJ`.  cmr10 has no `/Encoding` object (built-in); ecrm1000
has `/Differences [65 /A 73 /I 86 /V 102 /f 105 /i]` from the map/`cm-super-t1.enc`.

### S3: line-broken paragraph

```tex
% s3-lines.tex
\pdfpagewidth=200pt \pdfpageheight=200pt
\pdfhorigin=20pt \pdfvorigin=20pt
\shipout\vbox{\hsize=150pt \parindent=0pt \baselineskip=12pt
  \noindent The quick brown fox jumps over the lazy dog.
  The quick brown fox jumps over the lazy dog.\par}%
\end
```

Observed reference: 1 page, MediaBox `199.253 x 199.253`; three text lines;
first baseline `19.925 172.409 Td`; subsequent `0 -11.955 Td`; no
overfull/underfull diagnostic.

### S4: glue setting, shift, depth (first-milestone)

```tex
% s4-glue.tex
\pdfpagewidth=200pt \pdfpageheight=120pt
\pdfhorigin=10pt \pdfvorigin=10pt
\shipout\vbox{\hsize=100pt \parindent=0pt
  \hbox to 100pt{a\hfil b}
  \vskip 10pt plus 5pt minus 2pt
  \hbox{\raise 3pt\hbox{raised}\kern 2pt\lower 2pt\hbox{lowered}}%
}
\end
```

Observed reference: 1 page, MediaBox `199.253 x 119.552`; `a` at x=9.963,
`b` at the far side (`[(a)-8944(b)]TJ`), raised/lowered baselines separated
by 4.982bp, no overfull.

### S5: leaders (follow-up)

```tex
% s5-leaders.tex
\pdfpagewidth=200pt \pdfpageheight=120pt
\pdfhorigin=10pt \pdfvorigin=10pt
\shipout\vbox{\hbox to 80pt{\leaders\hrule height 1pt\hfil}
  \hbox to 80pt{\cleaders\hbox{\vrule width 2pt height 2pt}\hfil}
  \hbox to 80pt{\xleaders\hbox{\vrule width 2pt height 2pt}\hfil}}
\end
```

Observed reference: 1 page, leader rules/boxes at x=9.963, 11.955, 13.948,
... and exact 1.993bp squares.  This must not be claimed until M2a's
`LEADER_SHIP` path exists.

### Commands

M3.0 format-persistence probe (reference pdfTeX; the eventual VM must use
the same input):

```sh
cd /tmp/opencode/m3probes
cat > mapdump2.tex <<'EOF'
\input plain.tex
\pdfglyphtounicode{A}{1F600}
\pdfgentounicode=1
\dump
EOF
cat > mapuse2.tex <<'EOF'
\pdfoutput=1 \pdfpagewidth=200pt \pdfpageheight=100pt
\shipout\hbox{A}\end
EOF
pdftex -ini -etex -interaction=nonstopmode -jobname=mapdump2 mapdump2.tex
pdftex -fmt=mapdump2 -interaction=nonstopmode mapuse2.tex
# inspect mapuse2.pdf: <41> <D83DDE00> must survive the format reload
```

Smoke sources and rendering:

```sh
cd /tmp/opencode/m3probes
for f in s1-rules s2-glyphs s3-lines s4-glue s5-leaders; do
  pdftex -interaction=nonstopmode "$f.tex"
done

pdfinfo s1-rules.pdf | grep -E 'Pages|Page size|PDF version'
pdftotext -bbox s2-glyphs.pdf -          # word boxes; page widths too
pdftoppm -r 144 -png -singlefile s1-rules.pdf s1-rules-144
pdftoppm -r 144 -png -singlefile s3-lines.pdf s3-lines-144
pdftoppm -r 144 -png -singlefile s5-leaders.pdf s5-leaders-144
```

To compare a candidate PDF with the reference (object IDs and subset tags
are excluded; content operators and numeric positions are retained):

```sh
python3 - "$REF.pdf" "$OURS.pdf" <<'PY'
import re, sys, fitz
def streams(path):
    return [[l.strip() for l in p.read_contents().decode("latin1").splitlines() if l.strip()]
            for p in fitz.open(path)]
r, o = streams(sys.argv[1]), streams(sys.argv[2])
if len(r) != len(o):
    raise SystemExit(f"page count {len(r)} != {len(o)}")
for i, (a, b) in enumerate(zip(r, o), 1):
    a = [re.sub(r"[ \t]+", " ", l) for l in a]
    b = [re.sub(r"[ \t]+", " ", l) for l in b]
    if a != b:
        print(f"page {i} differs")
        print("REF:", *a, sep="\n")
        print("OURS:", *b, sep="\n")
        raise SystemExit(1)
print("normalized streams equal")
PY
```

For font/encoding inspection, use PyMuPDF (`fitz`) rather than an extra
dependency:

```sh
python3 - <<'PY'
import fitz
d = fitz.open("s2-glyphs.pdf")
for x in range(1, d.xref_length()):
    obj = d.xref_object(x)
    if any(k in obj for k in ("/Type /Font", "/Encoding", "/ToUnicode")):
        print(x, obj[:800])
    if d.xref_is_stream(x):
        s = d.xref_stream(x)
        if b"beginbfchar" in s:
            print(x, s[:800].decode("latin1"))
PY
```

`pdftotext -bbox` gives word boxes, not per-glyph origins; the content stream
(or PyMuPDF rawdict character boxes) is the exact position oracle.  Raster
comparison must use the same `pdftoppm` binary and 144dpi settings for both
files; object-stream/xref differences do not affect the rendered pixels.

## 12. Open questions for M2e/manager

These are the decisions that should be settled by the Sol-high design review
before M3 code is assigned.  They are interface questions, not implementation
requests.

1. **Box 255 with held insertions.**  M2e documents that
   `\holdinginserts>0` leaves `Ins` nodes in box 255.  Does M2e's output
   path remove/relocate them before `\shipout`, or must M3 shipout ignore
   them?  If ignore, what is the pdfTeX-observable rule (annotation? page
   content? log?) and how is "no silent drop" satisfied?  Same question for
   `Mark` and `Adjust`.
2. **Dead-cycle reset point.**  Is `\deadcycles=0` set at the start of
   `ship_out`, after a successful page commit, or by the output routine?  M2e
   tests currently set it manually.  The answer affects error recovery and
   repeated `\shipout` calls.
3. **Default output.**  After M2e merge, should `default_output` call the M3
   `ship_out` on box 255, or remain an honest error until a later layer?
   What page counter/`[n]` and `\tracingoutput` ordering does pdfTeX use?
4. **`\tracingoutput` ownership.**  Does the "Completed box being shipped
   out" dump happen before or after executing deferred writes/specials in
   the box?  M3 owns `15-page-tracingoutput`, but the pagebuilder owns the
   box; define the hook.
5. **Page counter / log.**  Who increments the printed page number `[n]`,
   and does a failed/unsupported shipout increment it?  Keep this out of the
   backend if the pagebuilder already has the counter.
6. **Multiple shipouts in one output routine.**  Is it supported for an
   output routine to call `\shipout` several times?  Does M3 commit each
   page independently, and what does `dead_cycles` do?
7. **Running rules.**  Confirm that M3 shipout resolves `NULL_FLAG` from
   the enclosing box dimensions (TeX's `hlist_out`/`vlist_out`), while
   `hpack`/`vpack` deliberately ignore running dimensions.  If M2a plans to
   resolve them earlier, the shipout contract must change; otherwise M3
   owns it and needs a `\showbox`/raster oracle.
8. **Font resource identity.**  The observed `/F1`/`/F4`/`/F20`/`/F51`
   names appear to be pdfTeX's internal font numbers, and one PDF font
   object is shared by a face at multiple `at` sizes.  Confirm the exact
   face/encoding/first-use rule with a LaTeX-format probe before M3.2; this
   is content-stream-visible.
9. **Glyph-map schema.**  Main is schema 12; M3.0 needs a persistent glyph
   map.  Confirm the merge order and use exactly one new version (proposed
   13), not parallel 11/12/13 trees.  Should the map live in serialized
   `PdfState` or a new `PdfFontState`?  (Recommended: dedicated field,
   persisted through `FormatState`.)
10. **Map timing.**  If `\pdfglyphtounicode` changes after a font resource
    has already been emitted in the same document, does pdfTeX update that
    font's ToUnicode or only later resources?  The first implementation can
    defer all font-object finalization to document end; confirm that this
    does not change observable behavior.
11. **`\pdfgentounicode`/warnings.**  Confirm the exact warning count and
    timing for an empty/missing map, including `\pdfsuppresswarningdupmap`
    and `\pdfomitcharset`; the first slice should not emit extra warnings.
12. **Zero page dimensions / draft mode.**  Is the pdfTeX fallback for
    `\pdfpagewidth=0`/`\pdfpageheight=0` required by the corpus, or may M3
    reject it?  Same for `\pdfdraftmode>0`: reject or implement pdfTeX's
    bookkeeping.
13. **Object streams.**  Is a conventional xref with no `/ObjStm` acceptable
    for the first slice when `pdfobjcompresslevel=2` is the default?  The
    content-stream target is unaffected, but the manager should accept the
    structural deviation explicitly (or force it to 0 in the first slice).
14. **Subsetting.**  Is full Type1 embedding acceptable for M3.2's first
    pass, with subsetting as a separate layer?  The gate does not compare
    subset tags/sizes, but later font-object tests might.
15. **Raw page resources/attrs.**  `\pdfpageresources`, `\pdfpageattr` and
    `\pdfpagesattr` can contain arbitrary PDF syntax.  Should M3.1 reject
    non-empty values, or parse them?  Rejecting is honest and safer than
    silently losing hyperref/color resources.
16. **M2e basis.**  M3.0/M3.1 branch from reviewed main `bcf7d9c`
    (schema 12).  This document does not require any old M2e candidate
    source, and the stable page/box-255 contract is now available in
    `docs/trial/M2-PAGES.md`.  Confirm only that M3.0 takes schema 13.

## 13. Evidence and available tools

### 13.1 Scratch evidence

All temporary probes are under `/tmp/opencode/m3probes` (untracked; not part
of the handoff).  They include the five smoke sources, the `gtu*.tex`
glyph-map probes, `mapdump2.tex`/`mapuse2.tex` format-persistence probe,
`fonts.tex`/`fontids.tex`, and `rules2.tex`.  No repository source, test or
PLAN file was changed.

### 13.2 Tool availability (checked on this machine)

Present:

- `pdftex` 3.141592653-2.6-1.40.29 (TinyTeX; oracle only)
- `pdfinfo`, `pdftotext`, `pdftoppm` (Poppler)
- `gs` (Ghostscript)
- `python3` with `fitz`/PyMuPDF and `zlib`
- `perl`

Absent: `mutool`, `qpdf`, `pdftk`, `zlib-flate`; Python `pypdf`, `PyPDF2`
and `pdfminer` are not installed.  Do not write tests that assume them.

Useful decompression/inspection command:

```sh
python3 - <<'PY'
import fitz
d = fitz.open("s1-rules.pdf")
print(d.metadata)
for i, p in enumerate(d):
    print("page", i + 1, p.mediabox)
    print(p.read_contents().decode("latin1"))
PY
```

Raw object/xref inspection (the reference PDF is compressed with object
streams and an xref stream; fitz decompresses object streams):

```sh
python3 - <<'PY'
import fitz
d = fitz.open("s1-rules.pdf")
for x in range(1, d.xref_length()):
    print("OBJ", x, d.xref_object(x)[:500])
PY
```

### 13.3 Verification boundary

- The 144dpi raster and page count/media checks are gate-level and do not
  depend on object numbering or subset tags.
- Normalized content-stream equality is a target; it includes resource
  names and text operators, so it must not be claimed until the font/text
  emission layer is exact.
- Whole-file byte equality is explicitly not a goal (PLAN:20-29).
- No external TeX subprocess is used by the backend in production; pdfTeX
  is only the test oracle.
- This audit did not run the corpus, benchmarks, or any large download.

### 13.4 Handoff

The deliverable is this document.  The design review should decide the
open questions in section 12, especially the box-255 held-insertion rule,
dead-cycle reset point, and glyph-map schema/merge order, before any M3
backend code is assigned.  The proposed first code task is **M3.0**, not a
PDF writer: a real `\pdfglyphtounicode` implementation with format
persistence.  If the review accepts the shipout contract, M3.1 (rules and
page) follows; M3.2 (Type1/glyphs/ToUnicode) and M3.3 (line-broken text)
are the first coherent PDF milestone.
