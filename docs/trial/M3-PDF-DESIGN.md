# M3 PDF backend: revised design and `lrs-pdf` reuse audit

Status: **M3.0 approved; narrow rules-only M3.1 contract approved after the
final manager corrections required by Sol-high confirmation.** Genuine glyph
mapping is being implemented separately. The final corrections put huge-page
rejection before per-shipout initialization/traversal and permit both scanner
and default box-255 ownership transfer. This document contains no engine code.

Branch/base: `t3/revise-pdf-design-spec`, based on reviewed main `238cbba`
(**PASSING=290**, serialized schema **12**), with the documentation-only audit
branch `origin/t3/m3-pdf-design-audit` (`10c0ba8`) merged.  The stable M2e
page/box-255/output contract is `docs/trial/M2-PAGES.md` (merged main, not an
unreviewed candidate).  The old draft's sixteen interface questions are removed;
§11 records the resolved decisions and only the genuine later boundaries.

Evidence: pinned pdfTeX **3.141592653-2.6-1.40.29** (TeX Live 2026).  Source
references are to the pinned `pdftex.web`, `tex.web` and pdfTeX C sources
(`tounicode.c`, `zround.c`) fetched by `scripts/fetch-spec.sh`; do not silently
substitute newer trunk line numbers.  Probe scratch: `/tmp/opencode/m3probes`
and `/tmp/m3-review-oxc19j59` (untracked, not part of the handoff).  No large
download, corpus run or full test was performed.

## 1. Scope and non-goals

- Native Rust shipout/PDF writer for `lrs-vm`; no `pdftex` subprocess in
  production.
- Lossless consumption of TeX boxes/whatsits with explicit ownership.
- Audit what in `legacy/crates/lrs-pdf` is reusable, what needs isolation, and what is
  tied to the old `lrs-layout` model, calibration code, or `f64` positioning.
- First slice: rules, basic Type1 glyphs, h/vboxes, line-broken text, genuine
  PDF.  Everything else is an explicit later layer.
- **Type1 only** is the approved initial font slice; this is not a blanket full
  pdfTeX font profile.  TrueType, VF, PK/bitmap, expansion/protrusion output and
  other formats are later/extensible.
- Not claimed: DVI output, the old `lrs-pdf` document model, object-stream
  parity, subset-tag/size parity, byte-identical PDFs, full corpus/M3
  acceptance, or any M3.1 implementation here.

## 2. Reuse audit: verified findings

| # | Finding | Evidence |
|---|---|---|
| F1 | `lrs-pdf`'s public writer is not a VM backend: `write_pdf` takes `&LayoutResult`, `&FontBook`, `&ImageStore`; the crate depends on `lrs-layout`/`lrs-tex`. | `legacy/crates/lrs-pdf/src/lib.rs:5-8`, `writer.rs:109-127` |
| F2 | Old writer is float-positioned: imports `to_bp`, converts page/media/text positions through `f64`. | `writer.rs:6`, `:270-277`, `:1648-1687`, `:1744` |
| F3 | Old writer contains calibration/substitution: hard-coded Nimbus/LM vertical metrics, `zero_lm_roman10_descriptor`, name-inferred faces, bare-article anchor offsets. | `writer.rs:38-39`, `:728-744`, `:881-887`, `:2358-2406`, `:2830-2915` |
| F4 | Type1 support is a self-contained PFB/AFM/CharStrings parser, but encoding vocabulary is only hard-coded T1/OT1.  It does not parse `pdftex.map`, `.enc`, `/StandardEncoding`, or a font's own `/Encoding`. | `type1.rs:9-266`, `:275-308`, `:459-488`, `:493-572` |
| F5 | Type1 subsetter rewrites a `/Encoding 256 array` from T1 names and re-encrypts reconstructed `/CharStrings`.  Byte mechanics are reusable after isolation; encoding/name policy is not pdfTeX's. | `type1.rs:459-488`, `:493-572`, `:607-660` |
| F6 | `subset.rs` is TrueType-only (Identity-H, `glyf`/`loca`); no role in the pinned Type1 target. | `subset.rs:1-184` |
| F7 | Image decoding lives in `lrs-layout/src/image.rs` (PNG/JPEG/PDF import); the writer expects decoded `ImageData`.  PNG alpha becomes an SMask; JPEG DCT is passed through only when untrimmed.  The PDF importer uses `lopdf` and a `65781.598 sp/bp` calibration constant. | `lrs-pdf/src/writer.rs:1496-1602`; `lrs-layout/src/image.rs:413-454`, `:499-545`, `:586-632` |
| F8 | Object writer is a private `ObjectStore` with reserve/add/set and conventional `xref`/`trailer`; no `/ID`, no object streams, compression fixed to `flate2::Compression::fast` with "uncompressed if smaller". | `writer.rs:1605-1619`, `:2782-2811`, `:3106-3158` |
| F9 | Colour/links/annotations are old-layout-specific: packed `u32` RGB emitted as `rg`; URI-only `/Link` with hard-coded cyan border; no colour stack, CMYK, named destinations, or general annotations.  Forms only import a `lopdf` page. | `writer.rs:208-217`, `:1140-1221`, `:1747-1754`, `:2030-2044` |
| F10 | `pdfstate.rs` is pdfTeX's PRNG/timer state, not PDF page/object/resource/font state. | `crates/lrs-vm/src/pdfstate.rs:210-359`; `snapshot.rs:104` |
| F11 | `out_what` handles only `Open`/`Write`/`Close`; its `_ => {}` arm silently ignores `Special`, `Language`, `Pdf`. | `crates/lrs-vm/src/io.rs:246-266` |
| F12 | `Whatsit::Pdf` is a placeholder (`Literal`, `Destination`, `Other`); `\pdfliteral`, `\special`, `\shipout`, `\pdfdest`, `\pdfstartlink`, `\pdfxform`, `\pdfobj` are missing. | `crates/lrs-vm/src/nodes.rs:334-363`; `docs/trial/PRIMITIVES.md:363-493`, `:517`, `:529` |
| F13 | Stable node/font API suffices for a read-only boundary: `NodeId` is typed; `NodeArena::get/link` expose reads; `flush_node_list` frees boxes, ligature diagnostics, discretionaries, leaders, noads, choices, adjustments, insertions. | `nodes.rs:72-82`, `:486-556`, `:820-823`, `:893-958`, `:1000-1125`; `fonts.rs:93-208` |
| F14 | Running rule dims use `NULL_FLAG`; `hpack`/`vpack` do not resolve them and let a child rule's running dims contribute zero to the parent.  Shipout resolves them per enclosing list. | `nodes.rs:16`, `:1829-1846`, `:1983-1993`, `:2493-2518`; `s1b-running` probe |
| F15 | Merged M2e pagebuilder packs box 255 and runs the real `\output`; `\shipout`/default output remain M3.  A real shipout resets `\deadcycles`; tests currently set it manually. | `M2-PAGES.md:121-139`; `pdftex.web:19142-19149` |
| F16 | `\pdfglyphtounicode` is missing although `latex.ltx` executes it during format build; it is the unstubbed format blocker.  The map is global, non-group-local, and survives dump/reload. | `PRIMITIVES.md:180`, `:597`; `tounicode.c:61-130`, `:497-556` |
| F17 | Raw PDF defaults: `pdfoutput=1`, A4, `pdfminorversion=7`, `pdfobjcompresslevel=2`, `pdfcompresslevel=9`, `pdfdecimaldigits=3` from `pdftexconfig.tex`.  `lrs-vm` sets only a subset. | `pdftexconfig.tex:1-18`; `crates/lrs-vm/src/eqtb.rs:1573-1596` |
| F18 | One PDF font object is shared for the same map identity plus TFM name at different sizes, or an auto-expanded font and its base.  Resource names use the canonical internal font number (`/F<number>`), not PDF object numbers or `old FontId+1`. | `pdftex.web:16125-16165`, `:16781-16785`, `:16198-16203`, `:19328-19336`; `s2-glyphs` probe |

Probe evidence retained: `cmr10` emits `/BaseFont ...+CMR10`, no `/Encoding`, no
`/ToUnicode` at default; `ecrm1000` emits
`/Encoding << /Differences [65 /A 73 /I 86 /V 102 /f 105 /i] >>` from the map
line `ecrm1000 SFRM1000 " T1Encoding ReEncodeFont " <cm-super-t1.enc
<sfrm1000.pfb`.  The full ToUnicode is encoding-wide: `cmr10` code 0x41 -> U+0041
and ligature slots 0x0B..0x0F -> `ff`, `fi`, `fl`, `ffi`, `ffl`; `ecrm1000` has
94 mapped slots from `cm-super-t1.enc` (e.g. 0x20 -> U+2423, 0xDF -> U+0053
U+0053).  This is not a used-glyph subset.  The old draft's scalar/`Vec<u16>`
storage claim is rejected by `tounicode.c:61-130`; the corrected contract is
§8.1.

## 3. Reuse matrix for `legacy/crates/lrs-pdf`

**Decision: do not make `lrs-vm` depend on `lrs-pdf`.**  Its public API/data
types are the old document model.  A new `lrs-vm::pdf` module (or an isolated
GPL-compatible helper) owns shipout.  Low-level code may be copied/adapted only
after isolation and revalidation.

| Component | Classification | Decision |
|---|---|---|
| `type1::pfb_parts`, eexec/CharStrings | reusable after isolation | Keep byte-level PFB split and `type1_crypt`/CharStrings parser; make it encoding-agnostic.  PFB/CharStrings crypto mechanics are reusable after isolation; revalidate length/`lenIV`/`/Subrs` against `writet1.c`. |
| `type1::Type1Font::subset` | mechanics reusable, policy not approved | Replace T1/OT1 policy with `pdftex.map` plus actual `/Encoding`/`.enc` names.  The existing encoding rewrite is **not approved as-is**. |
| AFM parser | reusable after isolation | Descriptor-only.  Never use AFM advances for placement or `/Widths`; TFM `FontInfo` widths are authoritative. |
| Type1 encoding/`/Differences`/names/subset tags | incompatible as-is | Hard-coded T1/OT1 and FNV tags; need new map/enc parser and pdfTeX naming. |
| `subset.rs` TrueType | not applicable | Pinned target is Type1; TrueType is later/extensible. |
| Image PNG/JPEG decode (in `lrs-layout`) | reusable after isolation | Extract generic decoder; remove `65781.598` calibration and old `ImageData`; add explicit CMYK/indexed/16-bit behaviour.  Do not use the old PDF-page importer. |
| Image XObject writer | incompatible as-is | Bound to `ImageStore`, old trim/DPI, `lopdf` import.  New `PdfImage` type. |
| Flate compression | reusable after isolation | Keep `flate2`, but configure level from `pdfcompresslevel` with pdfTeX policy.  Drop the old fixed `Compression::fast`/silent-uncompressed fallback. |
| Object store/xref/trailer | reusable after isolation | Keep reserve/add/set shape; add typed `PdfObjId`, `/ID`, info dict, deterministic order, version/compression config.  **Never emit unfilled reserved slots as in-use empty objects**; fill referenced slots or omit/free them.  Conventional xref first; object streams later. |
| `divide_scaled`/milli-bp formatting | reusable after isolation | Integer-only utility; sp inputs, not `f64` points.  Do not reuse `to_bp` callers. |
| Text/TJ, `Group`/`TextStream` | incompatible as-is | Bound to `FontBook`, `t1_codes`, `pdf_advance`, old glyph IDs, `f64` positions.  Re-port `pdf_delta_h`/TJ against `FontInfo` and integer sp. |
| Colour/URI links/annotations | incompatible as-is | New colour-stack/destination/annotation model; only PDF syntax helpers are candidates. |
| PDF page import/forms | incompatible as-is | `lopdf` plus old resources; new Form XObject API later. |
| Outlines/page labels/info | incompatible as-is | Old layout/heading model and paper offsets; new metadata model later. |
| Font descriptors/hard-coded metrics | incompatible as-is | Calibration/substitution prohibited by `PLAN.md:43-52`; use TFM + Type1/AFM + map; error rather than substitute. |
| `write_pdf`/`write_pdf_cached` | incompatible as-is | Do not call; do not route VM boxes through `LayoutResult`. |

## 4. Architecture, state split, ownership

### 4.1 Module tree

```text
crates/lrs-vm/src/pdf/
    mod.rs          PdfDocument, PdfConfig, ShipoutRequest/Outcome/Error
    object.rs       PdfObjId, PdfRef, ObjectStore, xref/trailer
    shipout.rs      consuming hook, list traversal, page finalization
    content.rs      PdfPageBuilder, integer positions, rule/glue emission
    page.rs         PageResources, PdfPage, media/attrs
    font/{mod,map,enc,type1,tounicode}.rs
    image.rs  link.rs  form.rs  special.rs   (later)
```

No `lrs-pdf`/`lrs-tex`/`lrs-layout`/`lrs-engine` dependency.  The backend may use
`lrs-kpse` (already a dependency) and `flate2`.  New `lrs-vm` code is
GPL-2.0-or-later; copied MIT/Apache low-level code keeps its attribution and can
be included.

### 4.2 Persistent vs runtime vs emitted state

- **Persistent format state:** corrected `GlyphToUnicode`, eqtb parameters,
  stable font records and VM font IDs.  No `Arc`, PFB blob, `RefCell`, loaded
  face cache or emitted object belongs here.
- **Runtime backend state:** PFB/eexec programs, AFM descriptors, parsed `.enc`,
  `pdftex.map` entries, face caches, `PdfDocument` objects/resources, committed
  pages, emitted bytes.  Rebuilt after format load from persistent records/maps.
- **Emitted state:** bytes/object numbers already written.  A recoverable
  rejection does not promise transactional rollback (§5.3).

After format load, **preserve VM font IDs** and rebuild the runtime face cache
from those IDs plus `FontInfo`/map data.  Do not renumber fonts or perform a
fresh face enumeration; resource names are content-stream-visible.

### 4.3 Core types and single cleanup

```rust
pub struct PdfObjId(u32);            // 1..; 0 = null
pub struct PdfRef(PdfObjId);
pub struct ObjectStore { /* slots, next */ }
impl ObjectStore {
    pub fn reserve(&mut self) -> PdfObjId;
    pub fn put(&mut self, id: PdfObjId, body: Vec<u8>);
    pub fn add(&mut self, body: Vec<u8>) -> PdfObjId;
    pub fn finish(self, catalog: PdfObjId, info: PdfObjId) -> Vec<u8>;
}

pub struct ShipoutBox(Option<NodeId>);  // private constructor; take() once
pub struct ShipoutRequest { pub root: ShipoutBox, pub source: ShipoutSource }

pub enum ShipoutOutcome {
    Shipped { page: PdfObjId },         // accepted traversal, page committed
    Rejected { reason: RejectReason },  // e.g. HugePage; no page committed
}

pub enum ShipoutError {                 // fatal; no partial page
    PdfOutputDisabled, UnsupportedNode { node: &'static str, at: NodeId },
    UnsupportedWhatsit { node: &'static str, at: NodeId },
    UnsupportedSpecial { at: NodeId, bytes: Vec<u8> },
    MissingFontFace { font: FontId, name: String },
    DimensionOverflow { at: NodeId }, InvalidPageBox, Io(String),
}
```

`ShipoutBox` is constructed by either the explicit `\shipout` scanner after
`scan_box` transfers ownership or the default-output transfer of box 255.
Both enter the same consuming hook; `take()` returns the root once.  **Single cleanup:** the
consuming wrapper clears/takes the root *before* the success flush so `Drop`
cannot double-flush; a recoverable rejection flushes exactly once; a fatal error
frees it exactly once during unwinding.  Do not promise atomic transactional
I/O: deferred writes already executed are not rolled back.

## 5. Shared shipout hook, page/output boundary, recovery

### 5.1 One consuming hook

There is **one** VM shipout hook, shared by explicit user `\shipout`, the default
output routine shipping box 255 (`pdftex.web:28615-28625`) wired immediately in
**M3.1**, and multiple manual `\shipout` calls in an output routine.
`Vm::ship_out` must not run `\output`, `build_page`, `fire_up`, or
`resume_after_output`; it is called from that machinery and must not modify
page/contribution lists or count registers.

### 5.2 Hook sequence (mirror `pdf_ship_out`, `pdftex.web:19120-19150`)

1. If `tracing_output > 0`: newline, `Completed box being shipped out`.
2. First PDF output: initialize document-wide settings (`fixed_decimal_digits`,
   compression/version/draft state, map).
3. Page shipout: print `[` and `count0..count9` through the last nonzero count
   (`j:=9; while count(j)=0 and j>0 do decr(j)`).  **Never modify counts.**
4. If `tracing_output > 0`: if a page, print `]`; then
   `begin_diagnostic; show_box(root); end_diagnostic(true)`.  This completed-box
   dump is **before** traversal and deferred writes.
5. Check huge-page limits **before per-shipout initialization and traversal**
   (`pdftex.web:19152-19161`, `15058-15074`): reject if `height > max_dimen`,
   `depth > max_dimen`, `height+depth+v_offset > max_dimen`, or
   `width+h_offset > max_dimen`. Report `Huge page cannot be shipped out`.
   If `tracing_output <= 0`, also issue `The following box has been deleted:`
   and its diagnostic box dump. No whatsit inside the rejected box executes.
   Join the common postlude below: no committed page, box flushed once,
   `dead_cycles=0`. Do not roll back side effects that actually occurred.
6. For an accepted box only, initialize per-shipout objects/positions and
   traverse it, executing whatsits in exact list order. Then increment physical
   `total_pages` after traversal and finalize page content/resources.
   `PdfDocument`'s committed-page vector is separate from `total_pages`.
7. eTeX LR-anomaly check, where supported by the slice.
8. Common postlude: if `tracing_output <= 0` and a page, print `]`.
9. `dead_cycles := 0` (success and recoverable rejection; fatal abort skips it).
10. `update_terminal`; consume/flush the root exactly once, showing statistics
    when requested. The earlier first-output document-wide settings step is
    distinct from the per-shipout initialization guarded by the huge check.

`Output written on ... (N pages, ... bytes)` is document finalization using
physical `total_pages`, not a backend page label.  A rejected huge page prints
its count label but is not in the page tree or final page count.

### 5.3 Fatal vs recoverable

- **Recoverable:** only the TeX huge-page condition (and any future condition
  explicitly modelled so).  Consumes/flushes root, commits no page, resets
  `dead_cycles=0`, leaves earlier deferred writes alone.
- **Fatal:** `UnsupportedNode`/`UnsupportedWhatsit`/`UnsupportedSpecial`,
  `MissingFontFace`, dimension overflow, invalid page box, I/O failure.  Visible
  engine error; no partial page; no silent skip.  Root is still freed exactly
  once; no atomic-transaction promise.

Boundary probe (`/tmp/m3-review-oxc19j59/boundary.tex`):

```tex
\tracingoutput=1\count0=42
\deadcycles=9\setbox0=\vbox to16000pt{}\dp0=1000pt\shipout\box0
\message{AFTER-HUGE-DC=\the\deadcycles,BOX=\ifvoid0 VOID\else LIVE\fi}
\shipout\vbox{\write16{DEFERRED-WRITE}\hrule width5pt}
\shipout\hbox{\vrule height5pt}\end
```

Observed: three `Completed box being shipped out [42]` lines (one rejected huge
page, two accepted pages); `AFTER-HUGE-DC=0, BOX=VOID`; `DEFERRED-WRITE` after
the second completed-box dump; final `Output written on boundary.pdf (2 pages,
...)`.

## 6. Node policy and traversal

Use exhaustive matches on `Node`/`Whatsit`; no wildcard that silently drops a
future variant.  The policy is contextual:

- **Render known visual:** `Char`, `Ligature` (paint its own character; do not
  recurse into `Ligature.list`, the diagnostic component text), `HList`,
  `VList`, `Rule`, `Glue` (leaders later), `Kern`, `Math` (ordinary boundary),
  and whatsits handled by the sink.
- **Ordinary Math boundary:** advance the horizontal cursor by `width(p)`
  (`pdftex.web:38003-38012`); paint nothing.  Direction-changing e-TeX LR math is
  a separate boundary: if reversal is not implemented, fail visibly; never paint
  the wrong direction.
- **Ignore known nonvisual markers:** `Ins`, `Mark`, `Adjust`, `Disc`, and
  `Penalty` are nonvisual in TeX's output routines.  They are ignored for
  painting but remain owned and freed by recursive flush.  A held insertion in
  box 255 need **not** be relocated before output solely for rendering.
- **Disc:** paint nothing; do not follow `pre_break`/`post_break` as painted
  lists.  Continue with the following **main-list replacement glyphs**
  (`replace_count` nodes), as TeX's traversal does.
- **Ligature diagnostic lists** are never painted.
- **Unexpected structural nodes:** `Unset`, `Noad`, `Style`, `Choice`, `Span`
  should have been eliminated by construction; if one survives, report a fatal
  `UnsupportedNode` with its `\showbox` name.  (Distinct from the known
  nonvisual markers above.)
- **Whatsits:** execute at exact list position.  Deferred
  `\write`/`\openout`/`\closeout` call `out_what`; `Special`/`Pdf` call the sink;
  `Language` is explicitly consumed with no PDF output.  A whatsit never moves
  the cursor unless its spec says so.  Unknown `PdfWhatsit`/`Special` is a
  visible fatal error.
- **Leaders (M3.3b):** `Node::Glue { leader }` exists; repeat per
  `A_LEADERS`/`C_LEADERS`/`X_LEADERS` and `tex.web` §625.  **Suppress deferred
  `\openout`/`\write`/`\closeout` during leader replication**
  (`pdftex.web:36179-36198`); do not execute once per copy.  Consume the
  reviewed leaders representation, not unreviewed source.

## 7. Rules, glue rounding, coordinates

### 7.1 Traversal and running rules

Integer sp cursor: `x` right, `y` down from page top-left.  Use `i64`
intermediates and checked arithmetic; final coordinates must fit `i32` sp or be
`DimensionOverflow`.  Negative glue width is legal and moves backward.

- **HList:** char/ligature advances by `FontInfo::char_width(code)`; kern by its
  width; glue by effective width (§7.2); child box/rule by width; `shift` is
  vertical.  Save/restore the parent baseline/left edge around recursion:
  `cur_v := base_line + shift`, recurse, `cur_v := base_line`,
  `cur_h := edge` (`pdftex.web:18835-18843`).
- **VList:** place at current top, advance by `height+depth`, then apply
  glue/kern in source order; `shift` is horizontal.  Restore
  `cur_v := save_v + depth`, `cur_h := left_edge` (`pdftex.web:18971-18979`).
  Interline glue is already in the list; do not add it again.
- **Running rules are axis-specific; never mutate the packed rule:**
  - HLIST: running `height`/`depth` = enclosing box height/depth; `width` is the
    rule's own (`pdftex.web:18845-18853`).
  - VLIST: running `width` = enclosing box width; `height`/`depth` are the
    rule's own (`pdftex.web:18981-18989`).
  - Resolve in local `rule_wd`/`rule_ht`/`rule_dp`.
  - Paint only when actual width and thickness (`height+depth`) are positive.
  - **Advance per TeX even when unpainted:** hlist `cur_h += rule_wd`
    (`pdftex.web:18830-18831`); vlist `cur_v += rule_ht`
    (`pdftex.web:18983-18984`).
  - Negative enclosing dimensions are **not** automatic errors; TeX just may not
    paint a non-positive rule.  Do not invent `DimensionOverflow`.
  - Thin-rule optimization: `pdf_set_rule` uses a stroked line when
    `h <= 1bp` or `w <= 1bp`, else `re f` (`pdftex.web:16381-16401`).  S1's
    ordinary rectangles can gate first; arbitrary thin-rule stream equality is a
    target item, not a reason to skip rules.
- **Shift/depth:** apply TeX's sign; baseline is `top+height`, depth below.  For
  `\vtop`, post-adjust height/depth are authoritative; do not special-case the
  subtype in shipout.

Probe `s1b-running.tex` (verified): page 200x100pt, origin 10/20pt; box0 hbox
vrule width 5pt with `\ht0=10pt \dp0=2pt`; box1 vbox hrule height 2pt with
`\wd1=30pt`; box2 vbox hrule height 2pt with `\wd2=-10pt`; shipout all three.
Observed: MediaBox `199.253 x 99.626`; running hrule/vrule paint as
`4.981 x 11.955` and `29.888 x 1.993`; the negative-width hrule is not painted
and the run succeeds.  Add a following marker rule in the gate to assert the
cursor advanced past the unpainted rule.

### 7.2 Glue rounding is cumulative

The old `floor(x+0.5)` per-glue rule is wrong.  pdfTeX keeps `cur_g` and
`cur_glue` **per enclosing h/vlist**, starting at zero on entry and reset on
recursive box entry (`pdftex.web:18775`, `:18931`, `:18856-18877`,
`:18996-19010`).  For each glue `g` in source order:

```text
old = cur_g
if glue_sign == stretching and stretch_order(g) == g_order:
    cur_glue += stretch(g); cur_g = zround(clamp(glue_set*cur_glue, -1e9, +1e9))
else if glue_sign == shrinking and shrink_order(g) == g_order:
    cur_glue -= shrink(g); cur_g = zround(clamp(glue_set*cur_glue, -1e9, +1e9))
effective_width = width(g) + (cur_g - old)
```

- Per list, not per node/global; recursion gets a fresh pair, parent untouched.
- Non-matching order/normal sign leaves `cur_g`; effective width is natural.
- `vet_glue` clamps the product to `±1_000_000_000` before rounding
  (`pdftex.web:14730-14734`).
- `zround` (web2c `zround.c`): `r>=0 -> trunc(r+0.5)`;
  `r<0 -> trunc(r-0.5)`.  Negative ties go **away from zero**, not
  `floor(r+0.5)`.  Use an explicit port with `zround.c`'s saturation.
- Adjustment is the **delta of rounded cumulative adjustments**, not a
  per-node independent rounding.  A single `\hfil` can hide the difference;
  gates need multiple glue nodes with fractional-sp cumulative totals.

Direct assertions: `zround(2.5)=3`, `zround(-2.5)=-3`, `zround(2.4)=2`,
`zround(-2.4)=-2`; `±1e9` clamp applied before rounding.  End-to-end: many glue
nodes (enough that per-node rounding diverges by >= one `0.001bp` output unit),
both stretch and shrink, including negative cumulative values.  Probe
`s4b-cumglue.tex` (4 glues each direction, 200x100pt, origin 10/10pt) observes
first-hbox markers at `19.925, 45.081, 70.237, 95.392, 120.548` bp and
second-hbox (shrink) markers at `19.925, 20.174, 20.423, 20.672, 20.922` bp;
repeat the pattern to the divergence threshold in the gate.

### 7.3 Coordinates, precision, magnification, page dimensions

- **Integer sp first:** keep positions/offsets in sp; compute
  `pdf_x = XO + x` and `pdf_y = H - (YO + y)` by integer addition/subtraction
  in sp, then convert each coordinate once (`XO = pdfhorigin + hoffset`,
  `YO = pdfvorigin + voffset`).  Never convert the components separately and
  subtract in bp.
- **Fixed decimal digits:** at first PDF output,
  `fixed_decimal_digits := clamp(\pdfdecimaldigits, 0, 4)`
  (`pdftex.web:19824-19836`).  Document-wide fixed, not per-page mutable.
- **Printing bp:** `pdf_print_bp(s) =
  pdf_print_real(divide_scaled(s, 6_578_176, fixed_decimal_digits+2),
  fixed_decimal_digits)` (`pdftex.web:15956-15967`).  `divide_scaled` is the
  integer long-division port with half-up rounding (`2r>=m`); the quotient is in
  `10^-fixed_decimal_digits` bp.  Do not hard-code `dd=5` unless digits=3.
- **Origin emission:** `pdf_set_origin` emits `1 0 0 1 ... cm` only when
  `|h-origin_h| >= min_bp_val` or `|v-origin_v| >= min_bp_val`, where
  `min_bp_val = divide_scaled(6_578_176, 10^(digits+2), 0)` (one output unit,
  e.g. 0.001bp at digits=3) (`pdftex.web:16012-16028`, `:19833-19836`).  Stored
  origin advances by integer `scaled_out`, not the unrounded position.  Port
  exactly for normalized streams.
- **Font sizes:** `divide_scaled(font_size, 6_578_176, 6)` printed with four
  decimals (`9.9626`) (`pdftex.web:16099-16103`, `:16198-16203`).
- **Magnification:** `prepare_mag` at shipout.  `mag != 1000`: page content
  begins `mag/1000 0 0 mag/1000 0 0 cm` (`pdftex.web:19252-19258`); media uses
  `pdf_print_mag_bp` = `round_xn_over_d(s, mag, 1000)` before `pdf_print_bp`
  (`pdftex.web:15962-15967`, `:19399-19401`).  Content coordinates/rules are
  emitted unscaled and inherit the page matrix.  **First slice:** implement
  exactly or visibly reject non-default `\mag`; never ignore.  Normal `\mag` is
  1000.
- **Zero page dimensions (resolved, `pdftex.web:19213-19221`):** width=0 ->
  box width + `2*(pdfhorigin+hoffset)`; height=0 -> box height + box depth +
  `2*(pdfvorigin+voffset)`.  Media conversion then applies `mag`.  Do not use
  `\hsize`/`\vsize`.
- **`PdfConfig`:** capture parameters at shipout for the API, but document-wide
  fixed fields (decimal digits, compression/version, draft) are fixed at first
  PDF initialization; a per-shipout capture does not make them per-page mutable.
- **Output mode/boundaries:** `\pdfoutput=0` -> visible error, no DVI.
  `\pdfdraftmode>0`, non-empty raw `\pdfpageattr`/`\pdfpageresources`/
  `\pdfpagesattr` -> explicit first-slice unsupported boundaries (visible
  reject, never silent).  Later raw parsing must honor pdfTeX's `MediaBox`
  override (`pdftex.web:19395-19404`).
- Keep `pdfutil::pdf_date`/`Host` semantics; no `SystemTime::now` in the writer;
  no invented banner.

## 8. Fonts, encodings, ToUnicode

### 8.1 M3.0 approved contract: genuine `\pdfglyphtounicode` (not implemented here)

Scan two expanded, balanced general-text arguments (TeX token strings), glyph
name and value.  The update is global and immediate, not group-local and not
deferred; `\immediate\pdfglyphtounicode` is harmless because it is immediate
either way.

**Parser (`tounicode.c:61-131`):**

- Glyph name: exact byte string; preserve exactly, including `tfm:<font>/<glyph>`
  namespace form; do not normalize, lower-case, split or strip.  Empty and exact
  `.notdef` are invalid.
- Value: trim only leading/trailing spaces.  An internal space marks a string;
  otherwise it must be one hex number.
- Hex digits: ASCII `0-9` and **uppercase** `A-F` only; lowercase is invalid.
- Empty/invalid/empty-name/`.notdef`: warn
  `ToUnicode: invalid parameter(s): ...`; preserve the existing entry.
- Single number: `>0x10FFFF` warns `ToUnicode: value out of range [0,10FFFF]`
  and **replaces** with `Undefined`; values `0..=0x10FFFF` are accepted,
  **including surrogates `D800..DFFF`**.
- String (internal space): remove all spaces, store bytes verbatim as `RawHex`,
  **without** UTF-16 length/surrogate validation; emitted verbatim later.
- Duplicate valid definition replaces silently (last wins).

| Value | Stored | Effect / CMap |
|---|---|---|
| `1F600` | `Numeric(0x1F600)` | `D83DDE00` |
| `1F600 0041` | `RawHex(b"1F6000041")` | raw `1F6000041` |
| `0066 0066` | `RawHex(b"00660066")` | raw `00660066` |
| `0041 00` | `RawHex(b"004100")` | raw `004100` |
| `1 2` | `RawHex(b"12")` | raw `12` |
| `D800` | `Numeric(0xD800)` | `D800` (accepted) |
| `abcd` | invalid warning | preserve existing |
| `110000` | `Undefined` | replaces old; no usable mapping |
| empty / `ZZZZ` | invalid warning | preserve existing |
| duplicate valid | replacement | last wins |
| name empty / `.notdef` | invalid warning | preserve existing |

**Storage:** exact byte keys plus tagged values; never scalar/`Vec<u16>`:

```rust
pub enum GlyphUnicodeValue {
    Numeric(u32),    // 0..=0x10FFFF, surrogates included
    RawHex(Vec<u8>), // uppercase hex, spaces removed, no UTF-16 validation
    Undefined,       // present but unusable; blocks fallback
}
pub struct GlyphToUnicode { entries: BTreeMap<Vec<u8>, GlyphUnicodeValue> }
// Persist as Option<GlyphToUnicode> (or an initialized flag): None = no tree.
```

`Undefined` is a **present** entry, not deletion.  This is observable:
`set_glyph_unicode` returns a found entry even when its code is `UNI_UNDEF`, so a
present `Undefined` in the TFM namespace prevents fallback to the global name
and `uniXXXX`/`uXXXX` algorithms.  It must persist through dump/load.

**Dump/undump (`tounicode.c:497-556`):** dump count, then exact name,
tag/code and `RawHex` sequence; `Undefined` entries are included.  Undump
restores them.  Never drop `Undefined` or convert `RawHex`.  The no-entry state
is a `NULL` tree, not an empty tree: an empty map must round-trip as empty and
must not materialize a tree on load, or `write_tounicode` would suppress the
pdfTeX "no GlyphToUnicode entry" warning and emit empty CMaps.

**Warnings:** assignment warnings (`deftounicode`) and writer warnings
(`no GlyphToUnicode entry has been inserted yet!` in `write_tounicode`) are
separate.  `\pdfsuppresswarningdupmap` suppresses duplicate font-map warnings,
**not** ToUnicode assignment/registration warnings.

**Schema:** current main is **12**.  Allocation is manager-owned: leaders may
take **13** if serialized layout changes; approved M3.0 may take **14**;
combined layout change gets fresh **15**.  This document does not bind 13; do not
present parallel 11/12/13 trees as mergeable.

**M3.0 acceptance (approved, separate task):** `scripts/vm-latex-fmt.sh none`
past `latex.ltx:22488` with the real primitive, reaches `Beginning to dump`,
produces a reloadable `.lfmt`; first normalized difference is the known
dump-statistics block.  Dump/reload preserves exact entries including non-BMP,
surrogate `Numeric`, `RawHex`, `Undefined`.  Parser cases match live oracle; a
no-op/stub fails.  Actual ToUnicode output is M3.2.

### 8.2 Map and encoding

Load pinned `pdftex.map` via `lrs-kpse` (`Format::Map/Enc/Type1/Afm`).  Map entry
selected by TFM name; `FontInfo.name/area/size` is exact.  Do not infer names
from Latin Modern display names or T1/OT1 tables.

```rust
pub struct FontMapEntry {
    pub tfm_name: String, pub ps_name: String,   // /BaseFont without subset tag
    pub font_file: Vec<PathBuf>,                 // <foo.pfb
    pub encoding: EncodingSpec,                  // builtin|.enc|ReEncodeFont|Standard
    pub flags: FontMapFlags,                     // SlantFont/ExtendFont/NoEmbed later
    pub synthetic: Option<...>,                  // unsupported at first
}
```

Resolution order: (1) `ReEncodeFont <enc <pfb` applies the `.enc` to the Type1
`/Encoding`; (2) bare `<pfb` uses the program's built-in `/Encoding` (cmr10's
clear array) or `/StandardEncoding` when declared (sfrm1000); (3)
the default map is loaded lazily before the first Type1 face, and runtime
`\pdfmapfile`/`\pdfmapline` updates the same database with `+`/`=`/`-`,
default-blocking and first-use pinning (`M3-FONTS.md`); (4) missing
map/font/encoding is fatal `MissingFontFace`; never fall back to T1 names/AFM advances/another face.

`Encoding` is a 256-entry typed table (`name: Option<Vec<u8>>`,
`glyphs: [Option<Vec<u8>>; 256]`).  Parse both `.enc` forms in TeX Live:
PostScript array (`/T1Encoding [ /grave ... ]`) and
`dup <code> /<name> put` vectors.  The old `rewrite_encoding` handles only
`/Encoding 256 array` with T1/OT1 names and cannot be used as-is.

### 8.3 Font identity, resources, widths

- Placement and `/Widths` use `FontInfo` TFM values scaled at the current size.
  AFM widths are not authoritative; the old `info.width(code)` fallback is
  prohibited.
- `/Widths` covers `FirstChar..=LastChar`, the min/max used codes; it contains
  every code in range, including unused ones.  Use exact `divide_scaled` at the
  quantized size, not `size * width`.
- `/FirstChar`/`/LastChar`/`/Widths` and `/Encoding /Differences` come from
  actual code/encoding/glyph data; hard-coded T1/OT1 names are insufficient.
- **Sharing:** one PDF font object only when map identity matches **and** TFM
  name matches at different sizes, or an auto-expanded font shares its base's
  TFM name/expansion relationship (`pdftex.web:16125-16165`).  Same PostScript
  name with a different map entry/encoding is not enough.
- **Resource name:** `/F<canonical font number>` is the canonical positive owner
  font number, not the PDF object number or `old FontId+1`
  (`pdftex.web:16781-16785`, `:16198-16203`, `:19328-19336`).  The object ref uses
  `pdf_font_num[canonical]`.
- **Preserve VM font IDs across format load**; rebuild the runtime face cache
  from those IDs plus stable `FontInfo`/map records.  No renumbering/fresh face
  enumeration; a different order changes content-stream resource names.
- `\pdffontname`, `\pdffontobjnum`, `\pdffontsize` are later expandable queries;
  do not fake them.
- **Type1 only** for the approved slice; TrueType/VF/PK/other formats are
  explicitly later/extensible.

### 8.4 ToUnicode generation (M3.2)

At document-end font finalization, for each of 256 encoding slots: skip
`NULL`/`.notdef`; strip after the first `.`; if `_` remains, resolve components
recursively and concatenate; look up **font-qualified**
`tfm:<tfmname>/<glyph>` first, then exact global name; only then use `uniXXXX`
(one or more 4-hex groups, each `0000..D7FF` or `E000..FFFF`) and `uXXXX`
(one 4-6 hex value `<=10FFFF`, excluding surrogates); emit `Numeric` via
`utf16be_str` (4 hex digits `<=FFFF`, surrogate pair above), `RawHex` verbatim,
nothing for `Undefined`/absent.  This is the required consumer contract; direct
glyph-name-only lookup is insufficient.  The map is encoding-wide, not a
used-glyph subset.

CMap (`tounicode.c:334-495`): name `TeX-<tfmname>-<encname>-0` with `.enc`
stripped, or `TeX-<tfmname>-builtin-0`; codespace `<00> <FF>` for simple Type1;
`bfrange` runs for consecutive numeric codes, `bfchar` otherwise, chunks <=100;
deterministic code order.  `\pdfgentounicode=0` suppresses `/ToUnicode`.
`write_tounicode` warns `no GlyphToUnicode entry has been inserted yet!` and
omits the object only when the global tree is `NULL`; a non-null tree emits a
per-font CMap even if empty.  Fonts/CMaps finalize at document end, so map
changes after page emission are reflected.  Do not use duplicate-font-map
suppression for these warnings.

### 8.5 Embedding/subsetting

M3.2 may embed the full Type1 program first; subsetting is a separate reviewable
step.  The gate requires the same face/glyphs/positions, not file size/subset tag
(`PLAN.md:20-29`).  When subsetting is added: use the real encoding for glyph
names; include `.notdef`; preserve `/Subrs`/private dictionary; revalidate
`lenIV`, `eexec`, `/CharStrings` lengths against `writet1.c`.  The old FNV subset
tag is not semantic; a deterministic tag is fine.  The old re-encryption path
(`type1.rs:493-572`, `:662-684`) has no test coverage; PFB/CharStrings crypto is
reusable only after isolation/revalidation.  The old encoding rewrite is **not
approved as-is**.

## 9. Objects, compression, later features

- **Object store:** typed `PdfObjId`/`PdfRef`, document-owned store, conventional
  xref + PDF-1.7 header first.  Add `/Info`/`/ID` deliberately; Producer/Creator
  may differ by the gate; do not copy `latex-rs` values as pdfTeX.  **Never emit
  unfilled reserved slots as in-use empty objects**; omit/free them or fill every
  reference.  `finish` validates referenced IDs.
- **Compression:** `pdfcompresslevel=0` = no Flate; 1..9 = configured
  `flate2::Compression`.  No old fixed `fast`/silent-uncompressed fallback.
  `pdfobjcompresslevel` defaults to 2; object streams are later, must be
  documented as a deviation, and no parity claim.
- **Dates/reproducibility:** use `Host`/`SOURCE_DATE_EPOCH`/`FORCE_SOURCE_DATE`
  via `pdfutil::pdf_date`; no `SystemTime::now` in the writer.  With
  `SOURCE_DATE_EPOCH=0`/`FORCE_SOURCE_DATE=1`, two builds should be
  byte-identical for the same input (reproducibility, not the pdfTeX gate).
- **Page/media:** `PageResources` owns page names, `PdfDocument` owns bodies;
  MediaBox uses integer sp->bp (§7.3) and magnified media when `mag != 1000`.
  `\pdfpagewidth=210 true mm`/`\pdfpageheight=297 true mm` become 595.276 x
  841.89bp.  Content may be uncompressed/Flate; normalized target compares
  decompressed bytes.  Resources complete before page write; raw
  `\pdfpageresources`-only references are a later boundary.
- **Later layers, in order:** (1) destinations/links (`\pdfdest`,
  `\pdfstartlink`, `\pdfendlink`, `\pdfannot`; page/XYZ, link rectangles,
  annotations not content); (2) images (`\pdfximage` metadata/reservation,
  `\pdfrefximage` paint; no old `ImageData`); (3) forms (`\pdfxform` Form XObject,
  `\pdfrefxform`; own BBox/Matrix/Resources, no annotations inside); (4) colour
  stacks/matrices/object refs (`\pdfcolorstack`, `\pdfsetmatrix`,
  `\pdfobj`/`\pdfrefobj`, `\pdfsavepos`); (5) metadata/outlines/catalog
  (`\pdfinfo`, `\pdfcatalog`, outlines, labels, page attrs; hyperref parity).
- **Specials:** `Whatsit::Special` never hits `_ => {}`.  First slice
  `RejectSpecial` -> `UnsupportedSpecial`; later `PdfSpecialHandler` handles
  driver `pdf:` forms in source order with graphics-state stacking.  Unknown
  specials remain visible errors; colour/matrix state must not leak across a
  page.
- **First-slice primitives:** `\shipout`, `\pdfoutput` (1 only),
  `\pdfpagewidth`, `\pdfpageheight`, `\pdfhorigin`, `\pdfvorigin`,
  `\pdfcompresslevel`, `\pdfdecimaldigits`, `\pdfminorversion`/
  `\pdfmajorversion` read-only, `\pdfdraftmode` as visible unsupported,
  `\pdfgentounicode`, `\pdfglyphtounicode`,
  `\pdfsuppresswarningdupmap` where map warnings apply; `\hbox`/`\vbox`/`\vtop`,
  `\hrule`/`\vrule`, `\hskip`/`\vskip`, `\kern`, `\raise`/`\lower`/`\moveleft`/
  `\moveright`, `\leaders` (after reviewed leaders slice), glyph/ligature nodes,
  line-broken paragraphs, deferred `\openout`/`\write`/`\closeout`.
  Do **not** claim `\pdfliteral`, `\special`, `\pdfdest`, `\pdfstartlink`,
  `\pdfendlink`, `\pdfannot`, `\pdfxform`, `\pdfximage`, `\pdfrefximage`,
  `\pdfobj`, `\pdfrefobj`, `\pdfcolorstack`, `\pdfsetmatrix`, `\pdfsavepos`,
  `\pdfcatalog`, `\pdfinfo` or the other ~100 backend primitives.
  Leave undefined primitives undefined; update `PRIMITIVES.md` only when real.

## 10. Milestones and gates

Every layer has a live pdfTeX oracle; no layer is accepted only by assertions
about our own proposed structures.

| Step | Scope | Gate |
|---|---|---|
| **M3.0** approved glyph map | real `\pdfglyphtounicode`, tagged map, persistence; no writer.  **Approved; separate DeepSeek task; not this revision.** | format past `latex.ltx:22488`, dump/reload, parser cases §8.1, no stub. |
| **M3.1** approved narrow shipout skeleton | consuming hook, `PdfConfig`, `PdfDocument`/`ObjectStore`, media, h/vlist/rule/glue/kern/shift/depth, default box 255, multiple manual shipouts, counts, huge-page recovery, deferred-write ordering; no fonts | S1 + running-rule/negative-parent + boundary.  Automated assertions: page count and MediaBox **separately**, rule geometry/positions in normalized stream, same-renderer 144dpi raster.  Unsupported node fails visibly. |
| **M3.2** Type1/ToUnicode | `pdftex.map`, Type1 face, built-in/`.enc`, TFM widths, `/FirstChar`/`/LastChar`/`/Widths`, `/Differences`, `/ToUnicode`, glyph codes; full embedding first | **S2 both pages.**  Media separately; font encoding/identity per page (cmr10 builtin vs ecrm1000 map/enc); positions; normalized stream **and** raster.  Hard-coded T1/OT1 fallback fails. |
| **M3.3** line-broken text/vboxes/glue | line boxes, cumulative glue, interline glue, vbox/vtop, shifts/depth; `\tracingoutput`/`[n]` from shared hook | S3/S4 + fractional-sp multi-glue + negative ties.  Baselines/glue positions exact; normalized stream and raster. |
| **M3.3b** leaders | `A_LEADERS`/`C_LEADERS`/`X_LEADERS` on reviewed representation | S5; positions/counts exact; **deferred open/write/close suppressed during replication** (`pdftex.web:36179-36198`); stream + raster. |
| **M3.4** resources/links/dests/specials/colour | page resources, destinations, links, annotations, special handler, colour stack, `\pdfliteral` | hyperref/color/graphicx small sources; page/media/content/annotations/destinations/raster; unknown special fails. |
| **M3.5** images/forms/metadata/outlines | image/form XObjects, page/catalog attrs, `\pdfinfo`, `\pdfcatalog`, outlines | small sources; semantic/gate equality; raster; no old `lrs-layout` types. |

First coherent milestone: M3.1 + M3.2 + M3.3 for S1-S4.  Not M3.4/M3.5 and not
all pdfTeX primitives.  **No full feature acceptance is claimed.**

Required gate cases besides smoke sources:

- **Fractional-sp multi-glue:** many stretch/shrink nodes whose cumulative
  rounded adjustments differ from per-node rounding by >= one `0.001bp` unit;
  exact normalized-stream positions.  Single `\hfil` insufficient.
- **Negative ties:** direct `zround` (`-0.5`, `-1.5`, `-2.5`) plus end-to-end
  negative shrink; ties away from zero.
- **Negative parent dimensions:** running rules with negative enclosing
  height/depth/width; no automatic error, paint only positive actual dims,
  advance per TeX.
- **Huge-page recoverable:** `boundary.tex`; `AFTER-HUGE-DC=0`, `BOX=VOID`, no
  committed page, two valid pages, final `Output written ... (2 pages)`.
- **Multiple manual shipout:** independent attempts; accepted commit pages,
  recoverable rejection commits none; `dead_cycles` resets after each completed/
  recoverable path.
- **Count labels:** `[count0...countN]` printed by shared hook, including the
  rejected attempt; backend invents no label; counts never modified.
- **Deferred-write ordering:** completed-box dump, then huge-page check,
  then accepted-box traversal and list-position writes. A deferred write in
  a huge rejected box must not execute. Assert actual output-file bytes (box
  diagnostics can contain the literal write text), plus subsequent accepted
  writes. There is no rollback of side effects that actually occurred.

## 11. Resolved contract and remaining boundaries

No shipout-interface question from the review remains open.  Resolved:

1. **Held insertions:** `Ins`/`Mark`/`Adjust`/`Disc`/`Penalty` are known
   nonvisual markers; shipout ignores them for painting, keeps ownership for
   recursive flush, and does not need held insertions relocated solely for
   rendering.  `Ligature.list` is diagnostic, never painted.
2. **Dead-cycle reset:** after successful **and** recoverable rejected shipout
   (including huge page); fatal backend failure is distinct.
3. **Default output:** box 255 uses the same consuming hook in M3.1
   (`pdftex.web:28615-28625`), not later; insertion/contribution folding stays
   pagebuilder behaviour.
4. **`\tracingoutput`:** shared hook prints completed-box dump before traversal/
   deferred writes; pagebuilder supplies the box.
5. **Page counter/log:** hook prints `count0..count9`; never modifies counts.
   Physical `total_pages` increments after accepted traversal; `PdfDocument`
   committed pages are separate; final `Output written` uses `total_pages`.
6. **Multiple shipouts:** supported; each consumes its own root; accepted calls
   commit pages; completed/recoverable paths reset `dead_cycles`.
7. **Running rules:** HLIST height/depth, VLIST width; no packed-rule mutation;
   paint positive width/thickness only; advance per TeX even unpainted; negative
   parent dimension is not an automatic error.
8. **Font identity:** map identity + TFM name at sizes/expansion; resource
   `/F<canonical font number>`; preserve VM font IDs across load, rebuild cache
   without fresh face enumeration.
9. **Glyph map schema:** main 12; allocation manager-owned (leaders may take 13;
   approved M3.0 may take 14; combined fresh 15); this document does not bind 13.
10. **Map timing:** fonts/ToUnicode finalize at document end; the map at
    finalization is used; deferral is observable-equivalent.
11. **`\pdfgentounicode`/warnings:** only `NULL` global tree omits CMap and warns;
    non-null tree emits per-font CMap (possibly empty).  Assignment and writer
    warnings are separate; duplicate-font-map suppression does not suppress them.
12. **Zero dims/draft:** exact fallback §7.3; draft and non-empty raw page attrs
    are explicit first-slice unsupported boundaries (visible reject).
13. **Object streams:** conventional xref first, object streams later; no parity
    claim with `pdfobjcompresslevel=2`; no unfilled-slot objects.
14. **Subsetting:** full Type1 first, subsetting separate; tags/sizes outside gate.
15. **Raw page resources/attrs:** reject visibly first; later parse with pdfTeX's
    MediaBox override.
16. **M2e basis:** reviewed main schema 12; no old M2e candidate required; schema
    allocation manager-owned.

Genuine later boundaries (not unresolved shipout questions): reviewed leaders
slice/S5 and deferred-write suppression; TrueType/VF/PK/other formats,
expansion/protrusion output, subsetting; object streams and byte/object-number
parity; images/forms/links/destinations/annotations/colour stacks/specials/
`\pdfliteral`/metadata/outlines/hyperref; draft mode, raw page attrs/resources,
remaining backend primitives; full corpus/gate acceptance and any complete
pdfTeX font/PDF parity claim.

## 12. Smoke sources, probes, and oracle commands

Complete source text; files live only in untracked scratch.  S1-S4 are the first
milestone; S5 is leaders; `boundary` is recovery/count/ordering; `s1b`/`s4b` are
correction probes.

### S1: page media, rules, shifts, depth

```tex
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

Observed: 1 page, MediaBox `[0 0 199.253 99.626]`; stream begins
`q 1 0 0 1 9.963 76.712 cm 0 0 29.888 2.989 re f Q ...`; third rule is a
stroked 1.494 x 0.996 rectangle.

### S2: Type1 built-in and map/enc encoding

```tex
\pdfpagewidth=200pt \pdfpageheight=100pt
\pdfhorigin=10pt \pdfvorigin=20pt
\font\tenrm=cmr10
\font\tentt=ecrm1000
\shipout\hbox{\tenrm AVI f\/i}
\shipout\hbox{\tentt AVIf\/i}
\end
```

Observed: **2 pages**; page 1 `/F1 9.9626 Tf`,
`[(A)111(VI)-333(f)-78(i)]TJ`; page 2 `/F51`,
`[(A)111(VIf)-78(i)]TJ`; cmr10 has no `/Encoding`, ecrm1000 has
`/Differences [65 /A 73 /I 86 /V 102 /f 105 /i]`.  Gate asserts both pages.

### S3: line-broken paragraph

```tex
\pdfpagewidth=200pt \pdfpageheight=200pt
\pdfhorigin=20pt \pdfvorigin=20pt
\shipout\vbox{\hsize=150pt \parindent=0pt \baselineskip=12pt
  \noindent The quick brown fox jumps over the lazy dog.
  The quick brown fox jumps over the lazy dog.\par}%
\end
```

Observed: 1 page, MediaBox `199.253 x 199.253`; three lines; first baseline
`19.925 172.409 Td`; subsequent `0 -11.955 Td`; no overfull/underfull.

### S4: glue setting, shift, depth

```tex
\pdfpagewidth=200pt \pdfpageheight=120pt
\pdfhorigin=10pt \pdfvorigin=10pt
\shipout\vbox{\hsize=100pt \parindent=0pt
  \hbox to 100pt{a\hfil b}
  \vskip 10pt plus 5pt minus 2pt
  \hbox{\raise 3pt\hbox{raised}\kern 2pt\lower 2pt\hbox{lowered}}%
}
\end
```

Observed: 1 page, MediaBox `199.253 x 119.552`; `a` at x=9.963, `b` far right
(`[(a)-8944(b)]TJ`); raised/lowered baselines differ by 4.982bp; no overfull.

### S5: leaders (M3.3b)

```tex
\pdfpagewidth=200pt \pdfpageheight=120pt
\pdfhorigin=10pt \pdfvorigin=10pt
\shipout\vbox{\hbox to 80pt{\leaders\hrule height 1pt\hfil}
  \hbox to 80pt{\cleaders\hbox{\vrule width 2pt height 2pt}\hfil}
  \hbox to 80pt{\xleaders\hbox{\vrule width 2pt height 2pt}\hfil}}
\end
```

Observed: 1 page, leader rules/boxes at x=9.963, 11.955, 13.948, ... and exact
1.993bp squares.  Not claimed until reviewed `LEADER_SHIP` exists; inside
leaders, deferred writes are suppressed (`pdftex.web:36179-36198`).

### Correction probes

`s1b-running.tex` (observed in §7.1):

```tex
\pdfpagewidth=200pt \pdfpageheight=100pt
\pdfhorigin=10pt \pdfvorigin=20pt
\setbox0=\hbox{\vrule width 5pt}
\ht0=10pt \dp0=2pt
\setbox1=\vbox{\hrule height 2pt}
\wd1=30pt
\setbox2=\vbox{\hrule height 2pt}
\wd2=-10pt
\shipout\vbox{\box0\box1\box2}
\end
```

`s4b-cumglue.tex` (observed in §7.2):

```tex
\pdfpagewidth=200pt \pdfpageheight=100pt
\pdfhorigin=10pt \pdfvorigin=10pt
\shipout\vbox{%
 \hbox to 122pt{\kern 10pt
   \vrule width 1pt height 1pt\hskip 0pt plus 1.111pt
   \vrule width 1pt height 1pt\hskip 0pt plus 1.111pt
   \vrule width 1pt height 1pt\hskip 0pt plus 1.111pt
   \vrule width 1pt height 1pt\hskip 0pt plus 1.111pt
   \vrule width 1pt height 1pt\kern 10pt}%
 \hbox to 122pt{\kern 10pt
   \vrule width 1pt height 1pt\hskip 0pt minus 1.111pt
   \vrule width 1pt height 1pt\hskip 0pt minus 1.111pt
   \vrule width 1pt height 1pt\hskip 0pt minus 1.111pt
   \vrule width 1pt height 1pt\hskip 0pt minus 1.111pt
   \vrule width 1pt height 1pt\kern 110pt}%
}
\end
```

`boundary.tex` is reproduced in §5.3.

### Commands

```sh
cd /tmp/opencode/m3probes
for f in s1-rules s2-glyphs s3-lines s4-glue s5-leaders s1b-running s4b-cumglue boundary; do
  pdftex -interaction=nonstopmode "$f.tex"
done
pdfinfo s1-rules.pdf | grep -E 'Pages|Page size|PDF version'
pdftoppm -r 144 -png -singlefile s1-rules.pdf s1-rules-144
pdftoppm -r 144 -png -singlefile s2-glyphs.pdf s2-glyphs-144
pdftoppm -r 144 -png -singlefile s3-lines.pdf s3-lines-144
pdftoppm -r 144 -png -singlefile s5-leaders.pdf s5-leaders-144
```

M3.0 format-persistence probe:

```sh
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
# mapuse2.pdf must contain <41> <D83DDE00>
```

Normalized-stream comparison (object IDs/subset tags excluded; operators and
numeric positions retained):

```python
import re, sys, fitz
def streams(p):
    return [[l.strip() for l in q.read_contents().decode("latin1").splitlines() if l.strip()]
            for q in fitz.open(p)]
r, o = streams(sys.argv[1]), streams(sys.argv[2])
assert len(r) == len(o), (len(r), len(o))
for i, (a, b) in enumerate(zip(r, o), 1):
    a = [re.sub(r"[ \t]+", " ", l) for l in a]
    b = [re.sub(r"[ \t]+", " ", l) for l in b]
    assert a == b, f"page {i} differs"
print("normalized streams equal")
```

`pdftotext -bbox` gives word boxes, not per-glyph origins; use the content
stream or PyMuPDF rawdict for exact positions.  Raster comparison must use the
same `pdftoppm` binary and 144dpi settings; object-stream/xref differences do not
affect pixels.  PyMuPDF (`fitz`) is the available inspection tool.

## 13. Evidence, tools, handoff

- Scratch: `/tmp/opencode/m3probes`, `/tmp/m3-review-oxc19j59` (untracked).  They
  include S1-S5, boundary, s1b/s4b, `gtu*.tex`, `mapdump2`/`mapuse2`, `fonts`,
  `fontids`, `rules2`.  No repository source/test/`PLAN.md` changed.
- Present tools: `pdftex` 3.141592653-2.6-1.40.29 (oracle only), `pdfinfo`,
  `pdftotext`, `pdftoppm` (Poppler), `gs`, `python3` with `fitz`/PyMuPDF and
  `zlib`, `perl`.  Absent: `mutool`, `qpdf`, `pdftk`, `zlib-flate`; Python
  `pypdf`/`PyPDF2`/`pdfminer`.  Do not write tests that assume absent tools.
- Gate boundary: page count/media, rule/position, font encoding/identity and
  same-renderer 144dpi raster do not depend on object numbering/subset tags;
  assert media separately.  Normalized stream equality includes resource names/
  text operators and is a target.  Whole-file byte equality is not a goal
  (`PLAN.md:20-29`).  pdfTeX is only the test oracle.
- **Handoff:** M3.0 is approved and separately assigned. Sol-high confirmation
  cleared the narrow M3.1 contract subject to the final huge-page ordering and
  ownership-entry corrections now applied above. M3.1 rules/page/hook/recovery
  may be assigned under this corrected contract; M3.2 Type1/glyphs/ToUnicode
  and M3.3 line-broken text remain later reviewable implementation layers.
