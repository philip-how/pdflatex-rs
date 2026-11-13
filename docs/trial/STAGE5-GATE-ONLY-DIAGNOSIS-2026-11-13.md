# Stage-5 gate-only differentials: 14493 / 14505 / 14425 (2026-11-13)

Status: **bounded read-only diagnosis of exactly three new stage-5 gate-only
differences.** Two roots are proved from retained artifacts and pinned source;
one (14505) is narrowed to the destination/matrix path with the basic path
ruled out. No engine, harness, vendor, Cargo, PLAN, MANAGER-NOTES, package,
source, golden or normalizer file was changed. No Rust build, reference
rebuild, format rebuild or full paper/corpus rerun was performed. No PR, main,
trial or sibling push. No acceptance claim.

Actual UTC at start: `2026-11-13T15:53:57Z`; report closed at
`2026-11-13T16:16:40Z` (elapsed 22m43s, Friday, paid window open). Next
one-time paid pause in MANAGER-NOTES: `2026-11-16T00:55:00.000Z`, task
`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`. This work is far before that HARDSTOP
and outside the blocked weekday windows.

## Immutability and runtime

- Retained runtime
  `/home/philip/.t3/worktrees/latex-rs/t3-c82afa97/target/debug/lrs-vm`
  SHA-256 `252ce05c60fc3282d89b688229bf8a39befb39de2868baf59f9993ad7affab18`
  (rechecked unchanged).
- Retained schema-33 format
  `/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt`
  SHA-256 `c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96`
  (rechecked unchanged).
- Tested source ancestry is the pilot's: `8aff613` / merge `4ed9679` /
  runtime `b7a3036`; current worktree tree was not used to rebuild anything.
- Retained PDFs were opened read-only. Their hashes still match `case.json`:
  - 14493 reference `8990b425...`; candidate `076b46cf...`.
  - 14505 reference `db8cdaf8...`; candidate `5c1db880...`.
  - 14425 reference `61bfd622...`; candidate `8cc50657...`.
- All reference-work source/aux trees and pilot PDFs/trees/aux/results were
  left untouched. The only oracle/candidate executions were one tiny
  single-`\rotatebox` pair in `/tmp` for 14505 (no retained path written).
  Reference protocol for that pair was the pinned pdfTeX 1.40.29; candidate
  was the retained runtime with its retained format.

## 14493 — ToUnicode / text extraction (root proved)

First failing page 1; gate-only, target and 144-dpi raster exact. Page 1
`/F82` (CMSY9) emits code `\017` (0x0F) in a content stream that is
**byte-identical on every page, including page 9** (all ten page content
stream SHA-256 values equal between reference and candidate).

- Reference `/ToUnicode` is the `cmap` package/mmap object `TeX-OMS-0`
  (shared object `(3,0)`), which maps `<0F> <2219>` (BULLET OPERATOR).
- Candidate has no `TeX-OMS-0`, `TeX-MI-H` or `TeX-OT1-0` object. It emits
  its own `TeX-cmsy9-builtin-0`, which maps the glyph name `bullet` through
  `glyphtounicode.tex:1359` `\pdfglyphtounicode{bullet}{2022}` to `<0F>
  <2022>` (BULLET). That is the first extraction-visible mapping difference:
  `∙` vs `•`. The trailing space in the gate's candidate text is PyMuPDF
  word joining after U+2022; there is no extra space glyph in the content.
- Page 9 `/F142` (CMMI8) code 0x72 (`r`) and 0x6D (`m`) are the same class:
  reference `TeX-MI-H` maps them to `D835DC5F`/`D835DC5A`
  (U+1D45F/U+1D45A); candidate built-in maps `r`/`m` through
  `glyphtounicode.tex:3423` etc. to `0072`/`006D`.

Source hook: `acmart.cls:839-848` loads `glyphtounicode`, sets
`\pdfgentounicode=1`, then `\RequirePackage{cmap}`. `cmap.sty:33-52` probes
`\pdffontattr` and `\pdfextension`; both are absent from the native engine
(no definitions in `crates/lrs-vm/src`, and `--list-primitives` lists neither).
The candidate log proves the consequence at line 387:
`Package cmap Warning: pdftex not detected - exiting.` The mmap CMaps are
therefore never attached, and the engine's built-in ToUnicode generation is
used instead. This is not a generic CMap bug and is not the known font-6
deferral. Practical repair rank: **high for text extraction/accessibility**
(affects every acmart case that loads `cmap`), but it is a font-attribute/
`cmap` package compatibility gap, not a content-stream or raster defect.

## 14505 — named destination `table.8` (bounded unknown)

Target and raster exact, every-pass aux exact. The only semantic divergence is
the named destination (`/Names/Dests`, not an outline):

- reference: `[<page 34> /XYZ 471.572 4179.468 null]`
- candidate: `[<page 34> /XYZ 472.899 98.771 null]`

The same page object (page 34) and the same link annotations on pages 10/33
are used by both; all other 334 named destinations compare equal. The page-34
content stream is byte-identical, including the `1 0 0 1 306 62.138 cm`,
`0 1 -1 0 0 0 cm`, `1 0 0 1 0 21.949 cm`, `.82384 0 0 .82384 0 0 cm`
sequence. Source: `sections/A3-related-work-table.tex:6` uses
`\begin{sidewaystable}[p]` with `adjustbox{max width=\textheight}`; the
`\label{tab:related-full}` is inside that rotated and scaled float.

Source primitive: `pdftex.web:36704` `do_dest` uses the `matrixused` branch of
`set_rect_dimens`, which calls `matrixtransformrect` (`utils.c:1500-1524`);
`graphicx`'s `pdftex.def:519-544` `\Grot@start` is `\pdfsave` +
`\pdfsetmatrix`. The native engine implements the same matrix stack
(`crates/lrs-vm/src/pdf/graphics.rs`) and the same `dest_rect` branch
(`crates/lrs-vm/src/pdf/shipout.rs:3620-3660`).

Bound: a minimal single `\rotatebox{90}{\pdfdest name{x} xyz \rule...}` pair
matches exactly (both `149.709, 657.235`), so the basic rotation destination
path is not the divergence. The unresolved scalar is the **nested
rotation + `adjustbox` scale, and/or the `\pdfsave`/`\pdfrestore` rewind around
the caption anchor**, where the reference keeps the transformed 4179.468 and
the candidate falls back to the unrotated 98.771. Exact next step: a reduced
`sidewaystable` + `adjustbox` + `\label` pair, then compare the matrix stack
at the destination and the `set_rect_dimens`/`transform_rect` inputs; do not
treat this as page layout (page content is identical). Practical repair rank:
**medium** (one link destination, gate-only), after 14493.

## 14425 — Figure 3 raster (measurement/reader artifact, proved)

Gate records one raster difference on page 4: 16,420 changed pixels,
bbox pixels `[632,630,1115,768]`, bbox points `[316.0,315.0,558.0,384.5]`.
The region is exactly the third image `/Im4` (12980x3801, indexed RGB,
palette 61; placement `.01877 0 0 .01877`, `12980 0 0 3801`).

Structural evidence, all read-only:

- All five page content streams are byte-identical between the retained
  reference and candidate PDFs.
- `/Im2`, `/Im3`, `/Im4` dictionaries match in every semantic key; no
  `/SMask`, `/Mask`, `/Decode`, `/Interpolate`, `/Intent`, `/Group` or
  `/DecodeParms` exists. The decoded image streams are byte-identical
  (`/Im4` 49,336,980 bytes, SHA-256 `377c0a35...`), and the indexed palette
  bytes are identical (`3fefba12...`). Only the Flate *compressed* length
  differs, which is informational.
- Rendering page 4 directly with the comparer's own `render()` gives
  identical RGB pixels for reference and candidate.

The recorded difference is nevertheless reproducible by the full public
comparer, and the trigger is isolated: `compare_pdfs` calls
`inspect_page`, which calls `page.get_image_info(hashes=True)`, before
`raster_diff`. Calling `get_image_info(hashes=True)` on a document changes
that document's own subsequent `get_pixmap` result to the same altered image
(16,420 changed pixels, bbox `[632,630,1116,769]`, SHA-256 prefix
`02a96eb5...`), while a document not inspected last still renders the normal
image (`39945a59...`). Both retained PDFs produce the *same* altered render
when inspected (and the same normal render when not), so this is not
candidate-specific and not an engine raster defect. The retained
`reference.png` equals the direct normal render; the retained `candidate.png`
equals the post-inspection altered render.

Conclusion: the recorded 14425 gate failure is a **PyMuPDF image-cache
side effect of `get_image_info(hashes=True)` before rendering**, i.e. a
comparer/reader-state artifact, not a semantic PDF difference. No comparer,
renderer, normalizer or PDF was changed; the exact repro is committed. The
correct follow-up is a comparer-state fix (render from a fresh document or
avoid the hash-inspection cache path), not an engine change. Practical repair
rank: **high for gate stability**, because it can false-fail any case with a
large inspected image; no acceptance claim for the paper.

## Repros and commands

Committed report-local directory:
`docs/trial/stage5-gate-only-diagnosis-2026-11-13/` containing
`probe_14493.py`, `probe_14505.py`, `probe_14425.py`, `commands.sh`, the tiny
`dest-matrix/t.tex`, and a self-excluding `SHA256SUMS`. Raw outputs and the
tiny-pair PDFs are outside git under
`/home/philip/.cache/latex-rs-build-tmp/stage5-gate-only-diagnosis-2026-11-13/`
with a self-excluded `raw-sha256.txt`.

## Not claimed / limitations

- No acceptance, full 76/100 result, full corpus rerun, performance claim or
  production patch.
- 14493 is proved at the ToUnicode/`cmap.sty` boundary, not a full review of
  all acmart papers or all font-attribute primitives.
- 14505 is a bounded unknown: single-rotation destinations match; nested
  rotation+scale/rewind remains to be isolated. The reference 4179.468 is the
  oracle value and is not being "dismissed" as page layout.
- 14425 is proved as a reader/comparer-state artifact for this exact retained
  pair and PyMuPDF 1.26.7; the possibility of a version-specific renderer
  difference is noted, but the retained candidate PNG is not reproducible
  from the retained candidate PDF under direct rendering.
- The pending hpack review/branch and the known font-6 RED were not touched,
  polled or duplicated; 14508 was excluded.

Hand-off: branch `t3/stage-five-gate-diagnosis`; author
`Philip Howard <161447541+philip-how@users.noreply.github.com>`.
