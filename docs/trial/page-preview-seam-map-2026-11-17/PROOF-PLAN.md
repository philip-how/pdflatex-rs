# Ranked future diagnostic spike: one-page preview at AfterShippedPages

Status: plan only. No code, build, test, render, corpus or reference campaign was
run for this packet. The spike requires a separate source authorization and
storage/build gate; it must not start from this docs slice. Rank 1 of 1:
**reuse the existing finalizer on a clone**, not a new incremental serializer.

## Why this rank

The complete pause snapshot already owns independent `PdfDocument`,
`ObjectStore`, `FontCache`, font-attribute, image and import state. A
one-page view over that clone reuses the accepted font/subsetting/encoding/
ToUnicode/page-tree/xref/stream finalization. A serializer would need to parse
opaque bodies, build a reachable closure, renumber refs and reimplement font/
import/image/annot/dest handling before the preview's visual semantics are even
proved. Defer the serializer; do not mix it into this spike.

## Fixture and control

Use a deterministic, fixed-clock ordinary session (continuity disabled) so
unedited snapshot instantiation is allowed (`snapshot.rs:707`).

1. Build a one-page `embedded.pdf` by an ordinary separate run:
   `embedded page two` on a fixed page size.
2. In a scratch directory, copy one real image (for example
   `legacy/examples/assets/loom.png`) and write a three-page source:
   - page 1: plain text, a default Type1/TFM resource;
   - page 2: `\pdfximage width 2cm height 2cm {embedded.pdf}` +
     `\pdfrefximage\pdflastximage`, plus the PNG via `\includegraphics`;
     this page is the selected preview page and has no cross-page links;
   - page 3: a section/outline and a cross-page reference, so outlines and
     named destinations exist in the document but are deliberately outside the
     preview page policy.
   Set `\pdfglyphtounicode{A}{0041}` and `\pdfgentounicode=1` to exercise a
   real `/ToUnicode` path. Primary arm keeps `\pdfobjcompresslevel=0` for a
   conventional xref; an optional second arm may set object-stream compression
   without changing the proof criteria.
3. Run one clean full control (`control.pdf`) once in a sibling directory with
   the same fixed clock, environment and copied inputs. This is the durable
   oracle. Do not reuse candidate output as its own oracle.

## Phase 1 — capture boundary

Entry: fixture and control are complete; ordinary session attempt starts.

1. Start the ordinary session in a fresh run directory and call
   `try_run_until(AfterShippedPages(2))`.
2. Require `phase == Paused`, `paused_at` is that boundary, and
   `status.pages == 2` for the fixture. If an output action overshoots, record
   the actual count and select the **last actually committed** page; never
   silently relabel target 2 as page 2. Do not select page 1 as a proxy.
3. Reject the capture if `vm.done`, `vm.fatal`, `vm.pdf_aborted`, an active
   loaded-checkpoint guard, a non-clonable host, or an in-flight form/pending
   state is present. Existing `snapshot()` makes these refusals; do not patch
   around them.
4. Call `attempt.snapshot()` and retain it. Record before/after owner facts:
   page count, `ObjectStore.slot_count()`, font count and used-glyph counts,
   `dest_names` count, pending-object count, status/phase, and the diagnostic
   fingerprint. The owner must stay exactly paused at the same boundary.
5. Select `CommittedPage` index `status.pages - 1`; assert the document's
   `page_count()` matches the actual shipped count and capture the selected
   page object id/parent id. Export is forbidden if the page is not complete.

Exit: immutable snapshot exists; owner untouched and still paused.

## Phase 2 — export boundary

Entry: snapshot selected page verified; control page index known.

1. In a later authorized change, add a **crate-private test-only** preview
   helper in `pdf/mod.rs` (plus, if needed, a test-only `ObjectStore` method to
   clear cloned `dest_names`). No public API, no production route, no editor/
   daemon wiring, no `finish` behavior change for ordinary calls.
2. Consume only clone-local values. Build the one-page view:
   `preview_doc.pages = [selected CommittedPage]`, keep `fonts` and
   `pages_objects`, clone the captured `ObjectStore`/`FontCache`/
   `FontAttrStore`, and call the existing `PdfDocument::finish` with reduced
   `PdfMetaRender`: `omit_info = true`, no outline, no `names_toks`, no custom
   catalog/trailer tokens, `trailer_id = None`, `pages_attr = None`. Clear the
   cloned `dest_names` so no name tree is emitted. Use the captured
   `glyph_to_unicode` map and the frozen document compression/config.
3. Write returned bytes only to an external diagnostic path such as
   `/var/tmp/<new-evidence-root>/preview-p2.pdf`. Never call
   `publish_pdf`, never use `main.pdf`, never create a `FileLayer` entry, and
   never commit the preview.
4. Structural checks: preview parses and reports exactly one page; selected
   page object body, content-stream bytes and MediaBox/Resources bytes equal
   the captured prefix values; `/Parent` points to the rewritten one-page leaf;
   font dictionaries resolve; no outline/name tree in the preview catalog.
   Unreachable prefix objects are expected and must be reported, not called a
   page selection.
5. Repeat the export from a second fresh clone of the same snapshot. Either
   both byte sequences are identical (record it) or report the difference as
   nondeterminism; do not normalize or repair bytes.
6. Recheck owner and snapshot counters/fingerprint. The preview must not change
   `FontCache.used_tags`, descriptor objects, object slots, page/font counts,
   `dest_names`, image/import caches, or the pending token.

Exit: a separate one-page preview file exists; all original owners are
unchanged.

## Phase 3 — exact original continuation

Entry: preview export finished; owner still paused.

1. Continue the **same owner attempt**, not the snapshot clone:
   `try_continue()` (or `try_continue_until` then `try_continue` for the full
   document), then normal commit. The pending fetched token must dispatch once
   and final cleanup/file close must run exactly once.
2. Compare committed `main.pdf` byte-for-byte with `control.pdf` (SHA-256 and
   length). This is the durable contract; a mismatch fails the spike even if
   the preview rendered correctly.
3. Confirm the committed file set/status contains no preview path and that the
   preview external file is not in the session overlay or durable outputs.
4. If the fixture uses an output log/aux, verify those are unchanged only as
   supporting diagnostics; the required pass condition is exact final PDF
   bytes.

Exit: ordinary final bytes exactly equal the clean control.

## Phase 4 — render boundary

Entry: preview and clean control PDFs are complete; actual renderer is run,
not inferred.

1. Record actual renderer version and flags. `pdftoppm` is present in this
   environment; PyMuPDF and PIL are also present. Use one renderer as primary
   and do not mix renderers in the pass comparison.
2. Render preview page 1 and control page `selected_index` at 150 dpi:
   `pdftoppm -png -r 150 -f 1 -l 1 -singlefile preview-p2.pdf preview`
   and `pdftoppm -png -r 150 -f <N> -l <N> -singlefile control.pdf final-pN`.
3. Require both images exist, have equal dimensions, and compare decoded RGBA
   bytes exactly. Repeat at 300 dpi. If either renderer exits nonzero or emits
   an error, the spike fails/unknown; do not hand-wave.
4. On mismatch, retain both PNGs plus a diff bounding box/count and report the
   smallest visible difference; do not adjust the PDF, recompress, or change
   antialiasing to force equality.
5. Record preview object count/size and the presence of expected font/image/
   form resources as diagnostics. **No latency, visibility, copy-cost or
   speed claim**: those remain unknown; measure nothing as a product claim in
   this spike. (Optional wall timings, if any, must be labelled non-product
   diagnostics and are not the root 04 performance slice.)

Exit: exact pixel/page comparison recorded, or an honest mismatch.

## Pass / fail / refusal criteria

Pass requires all of:

- owner stays paused through capture and preview export; snapshot and owner
  counters/fingerprint unchanged;
- preview is structurally a one-page document and its selected page drawing
  data comes from the already-shipped page body;
- actual rendered preview page equals the corresponding clean final page at
  150 and 300 dpi (exact pixel bytes), with page counts 1 vs 3 (or actual
  fixture count);
- original continuation commits a PDF byte-identical to the clean control;
- no preview artifact appears in the session overlay, commit set, or durable
  filenames;
- branch/source/cache checks below are clean.

Expected honest refusals are recorded as failures of this spike design, not
worked around: a used-but-bodyless slot at the pause, an unsupported import,
a selected page with cross-page link/dest requirements, a renderer error, or a
final-byte mismatch. No slot deletion, synthetic body, renumbering, or
"repair" is permitted.

## Immutable branch / cache / artifact checks

Before and after the spike:

```
git status --porcelain=v1
git rev-parse HEAD
git rev-parse HEAD:crates
git diff --quiet <accepted-source-commit>..HEAD -- crates Cargo.toml Cargo.lock vendor scripts bench
```

The spike branch must show only its authorized test/private-helper files; no
committed `Cargo.*`, vendor, bench, script, production API or ordinary behavior
change. Record SHA-256 and length of `control.pdf`, committed `main.pdf`,
`preview-p2.pdf`, both PNGs and the render logs. The preview path must remain
outside the session output root. Recheck the original font cache/object store/
numbering after preview and again after final commit. A fingerprint is only a
diagnostic; exact final PDF bytes are the isolation proof.

## Explicit non-goals / limits

- No new incremental serializer, public preview format/API, editor UI, daemon,
  cadence, COW/fork, cancellation implementation, or broad scheduling design.
- No cross-page annotation/destination/outline promise; visual-only preview
  first. No imported-resource support beyond what the existing importer writes.
- No claim that a shipped page is visible, previewed or rendered. Page 1 being
  shipped in the VM is not a visible-preview mapping.
- No rendering/latency/copy-cost numbers from page averages. Missing rendering
  correctness remains unknown until this spike actually runs.
- Root's next allowed 04 performance slice is a separate sustained
  multigeneration early/late measurement; do not implement or micro-optimize it
  here.
- Preserve all source/history/proofs/helpers/formats/old runs. Stop before the
  storage floor or any authorized build gate; no cleanup or floor
  reinterpretation.
