# Page preview seam map — read-only, no implementation

Actual 2026-11-17T23:52Z start; packet 2026-11-18T00:04Z. Required local accepted
root commit `2e1f5a3bd8094ab35c455845e89ff724296ffc6f`, branch
`t3/map-page-preview-seams`. Accepted source/tests
`41cc4554d22dbd793dc1fecab4f939ceb37da9df`, crates tree
`475c6a7c95fa465717e14f961f71ddf933defe3e`, accepted docs
`198903dc41f733e15f811786991086a1d030b849`. `git diff 41cc4554..HEAD` is empty
for `crates`, `Cargo.toml`, `Cargo.lock`, `vendor`, `scripts`, `bench`;
`HEAD:crates` is `475c6a7c`. Reviewed repeated-refresh acceptance:
834 passed / 0 failed / 66 ignored / 25 sections / schema 33, full report
`/var/tmp/review-repeated-refresh-final-198903dc/REVIEW.md`.

Read first/full: `docs/trial/MANAGER-NOTES.md`,
`docs/trial/publication-continuity-contract-2026-11-16/ROOT-PAGE-PREVIEW-SEAM-PLAN.md`,
and the accepted review above. No build, test, benchmark, format, corpus,
reference campaign, child, Arena, or cleanup was run. This packet is docs-only.

## Decision in one line

The smallest private diagnostic is: pause the ordinary attempt at an existing
`AfterShippedPages(N)` boundary, take the existing complete typed
`SessionSnapshot` (`deep_clone_vm`), build a crate-private **one-page preview
view over that clone**, and run the **existing**
`PdfDocument::finish` / `ObjectStore::finish` on clone-owned document, objects,
font cache and attributes. Write the preview bytes only to a separate external
diagnostic path. Do not add an incremental serializer, production API, preview
format, output name, or ordinary-finalization change.

## Contract: durable final bytes vs preview artifact

- Ordinary durable PDF path is unchanged: the VM takes `pdf_doc`, renders
  metadata, calls `PdfDocument::finish` with the live `ObjectStore`,
  `FontCache`, font attributes and glyph map, then `Host::publish_pdf` writes
  into the attempt `FileLayer`; `FileLayer::commit` publishes the exact staged
  bytes (`lib.rs:1969`, `lib.rs:2016`, `host.rs:780`, `io.rs:1933`,
  `io.rs:2429`). Preview never calls this path and never commits.
- **Exact positions**: the selected page's content stream, Page dictionary,
  MediaBox/attributes and resources dictionary were already written by
  `finish_page` during shipout (`pdf/mod.rs:458`). Preview reuses those bytes;
  text/graphics placement is therefore not re-laid-out. The page's `/Parent`
  object is rewritten by page-tree finalization (count 1), but `/Parent` is
  not drawing geometry.
- **Exact PDF bytes**: preview bytes, object numbering, font subsets/tags,
  encoding/ToUnicode object numbers, Info/trailer and xref offsets may differ
  from the clean final PDF. That is allowed **only** for the separate preview
  artifact. The durable final PDF must remain the ordinary byte sequence; the
  spike proves this by exact SHA-256 equality with a clean control run.
- Preview must not be written under the session's `main.pdf` name or through
  the attempt layer, and must not mint or consume a publication ticket.

## Actual ownership at an `AfterShippedPages` pause

| Owner / seam | Source | State at pause | Dependency / mutation |
|---|---|---|---|
| `PdfDocument` | `crates/lrs-vm/src/pdf/mod.rs:271` | `pages: Vec<CommittedPage>`, `pages_objects`, `current_pages`, `fonts`, `font_index`, frozen config/flags | `finish` consumes it, writes font objects and page tree. `CommittedPage` keeps only `{object, parent}` (`mod.rs:240`); no typed per-page font/XObject list. |
| Page build | `mod.rs:248`, `mod.rs:359` | Page object, resources placeholder and content stream ids reserved before traversal; page/content/resources bodies already written | `finish_page` writes stream, Page dict (MediaBox/Annots/Group/Parent), resources dict; Pages tree bodies are deferred to finalization. |
| `PdfFont` | `mod.rs:258` | `{canonical, object, face: Rc<FontFace>, info, x_height, used: BTreeSet<u8>}` | Created at first font use, font object reserved then (`mod.rs:399`); `mark_char` accumulates `used` over the **whole shipped prefix** (`mod.rs:421`), not per page. Page→font relation exists only inside the raw resources dictionary body. |
| `ObjectStore` | `crates/lrs-vm/src/pdf/object.rs:290`, owned by `State.pdf_objects` (`lib.rs:200`) | Opaque object bodies, `used`/`defined`/`scheduled`, object-stream membership, `dest_names`, `write_log`, active/completed streams | Page content/resources, font dictionaries, images, forms, annots and dests live here as bytes. `finish` emits every `used` slot and refuses any used slot without a body (`object.rs:1912`). `get_or_create_page` reserves forward page ids without marking them used (`object.rs:1693`); `begin_object` marks a write/slot used before its body exists (`object.rs:1069`). |
| `FontCache` | `crates/lrs-vm/src/pdf/font.rs:554`, `Vm.pdf_font_cache` (`lib.rs:700`) | Runtime faces/descriptors, imported replacement faces, subset tags | Populated/rewritten only at finalization: `mark_native_used` (`font.rs:832`), `register_imported` (`font.rs:888`), `write_shared_font_objects` (`font.rs:936`). `FontFace` is a plain immutable handle (`font.rs:511`); cache clones share those `Rc`s. |
| Font attributes | `Vm.pdf_font_attrs` (`lib.rs:704`) | Custom `/pdfattr` raw bytes | Read by font writer; cloned for preview. |
| Images | `State.pdf_images` (`lib.rs:204`), `pdf_image_data` (`lib.rs:208`) | Image metadata table plus runtime PNG/JPEG bytes | `\pdfximage`/`\pdfrefximage` streams are written by shipout (`write_pending_images`, `shipout.rs:2384`); preview reads the already-written XObject, not image decoding. |
| Imported PDFs | `State.pdf_imports` (`lib.rs:215`) | `SourceCache` of `lopdf::Document`, source→destination map, queue/written set | Imported Form XObjects and their copied resource closure are written at import time; the queue is flushed by `write_references` (`import.rs:1043`, `import.rs:1081`). Unsupported import resources fail in the existing importer during shipout, not newly at preview. |
| Metadata / marks | `Vm.pdf_meta` (`lib.rs:737`), `PdfMetadata` (`meta.rs:41`), `Vm.pdf_marks`, `pdf_pending_objects` | Outline entries, names/catalog/trailer token lists, open-action id, no in-flight marks at a top-of-loop pause | `finalize_page_marks` drains general annots, links and dests per page (`shipout.rs:4151`); outlines/name tree/catalog/Info/trailer are materialized at `finish` (`mod.rs:813`, `lib.rs:1903`). |
| Char glyph store | `State.fonts: Vec<FontInfo>` only | Char info is not owned by PDF document/font cache; PDF holds `FontInfo` by value and `Rc<FontFace>` | Snapshot docs already state each source identity gets a fresh `CharInfoStore`; PDF clones cannot alias that mutable store (`session/snapshot.rs:17-25`, `deep_clone_state` at `snapshot.rs:990`). This must still be checked by the exact-continuation proof, not assumed from snapshot existence. |
| Session file layer | `session/io.rs:395`, publish at `1933`, commit at `2429` | Uncommitted attempt overlay; no durable PDF yet | Preview path bypasses this owner; session commit remains the only durable publication. |

## Snapshot capture is complete at this pause

- `AfterShippedPages` is a checked positive target; the pause is the first
  top-of-`main_control` state after at least N pages were counted shipped, so
  one output action may overshoot N (`snapshot.rs:124`, `snapshot.rs:852`).
  Select the **last actually committed page** (`pages.last()` /
  `status.pages`), never assume target N equals an exact page.
- `CompileAttempt::snapshot` requires a live paused attempt, no active loaded
  checkpoint guard, not done/fatal/pdf_aborted, and a clonable host
  (`snapshot.rs:417`). It deep-clones the VM; `deep_clone_vm` explicitly
  clones `PdfDocument`, `FontCache`, font attrs, `ObjectStore` (inside State),
  `ImageStore`, image bytes and `SourceCache` (`snapshot.rs:876`, `990`). The
  owner is not mutated: baseline capture is performed on the clone.
- The older `PdfDocumentSnapshot` shell capture (`mod.rs:110`) is **not** this
  capability: it deliberately refuses committed pages/fonts. The pause
  snapshot is the complete runtime clone, not that shell DTO.
- Ordinary unedited snapshot instantiation is available; continuity snapshots
  refuse unedited instantiation (`snapshot.rs:707`). The first spike therefore
  uses an ordinary (continuity-disabled) session. If continuity must own the
  source, that is a later authorization question, not this experiment.

## Can clone + existing finalizer export one selected page?

**Yes, with a small crate-private selection view; not with unchanged
`finish` alone.** `PdfDocument::finish` has no page selector: it always writes
all `self.pages`, all `self.fonts` and all `dest_names`/outlines. Running it on
the complete clone at the pause produces a complete **shipped-prefix PDF**, not
a one-page standalone document.

The minimal sound view is:

1. Clone the paused document, object store, font cache, font attributes and the
   glyph map into preview-local owners (the existing deep clone already does
   this; consume a fresh clone, never the owner).
2. Keep the selected last `CommittedPage` and its `parent`; set the preview
   document's `pages` to exactly that page, keep `fonts` (or later prune them)
   and keep `pages_objects`. `build_pages_tree` (`mod.rs:1055`) will fill the
   selected Pages leaf with `/Count 1` and `/Kids [selected]`; the existing
   Page object/body and its object number are unchanged.
3. Call the existing `finish` on those clone-local values. Pass reduced
   metadata: no prepared outline, no `names_toks`, no custom catalog/trailer
   tokens, omit Info, `trailer_id = None`, `pages_attr = None`. Clear the
   cloned store's `dest_names` so `build_name_tree` (`mod.rs:948`) emits nothing
   for the preview; otherwise a name tree could point at page objects outside
   the one-page tree.
4. `write_font_objects` (`mod.rs:594`) reuses the existing width/encoding/
   ToUnicode/subset-tag/descriptor logic. Its glyph union is the shipped-prefix
   union, not the selected page's exact set. That is harmless for drawing
   (same widths and glyph names) but the embedded program/tag/derived object
   ids can differ from the clean final page. Font dictionary ids reserved at
   first use are preserved; widths/encoding/ToUnicode and native descriptor/
   program objects are allocated at document finalization, so preview-local
   ids can differ from the clean final. Imported descriptor/program ids may
   already be fixed at shipout.
5. `ObjectStore::finish` (`object.rs:1894`) writes the clone's xref/trailer and
   emits every `used` object. Prefix pages/resources remain as complete,
   unreachable objects; they are not emitted as pages because the catalog page
   tree has one page. This is a **one-page document**, but not a byte-minimal
   page object closure. No typed reachability/renumbering exists to prune it.

Because page bodies are opaque bytes, there is no typed page→font/XObject
closure to prune safely. Keeping all prefix fonts/resources is intentional.
The preview still cannot be called "only selected bytes"; it is "only selected
page tree, with retained prefix objects".

### Existing finalization vs a new incremental serializer

| Option | Reuse | Advantages | Honest cost/risk |
|---|---|---|---|
| Clone + existing finalizer + one-page view | Font writer, page tree, xref/streams, compression, ToUnicode, encoding, subsetting, imported forms/images already written | Smallest code touch; exact existing semantics; original owners isolated | Private glue to select one page, reduce metadata and clear dests; unreachable prefix objects; prefix glyph union; cross-page annots/dests unsupported |
| New incremental/subset serializer | Would need to parse raw object dictionaries/streams, build typed closure, renumber, rewrite refs, xref/object streams, fonts/images/imports/annots/dests | Could be byte-minimal and renumber page-local | New serializer and graph traversal over opaque bodies is materially larger and riskier; not justified before the preview semantics are proved |

Preference: existing-finalization reuse for the first spike. A minimal
serializer is a later gate only if the preview must be byte-minimal or link
interactive.

## Alias / cache safety is source-backed, not assumed

- `ObjectStore: Clone` copies bodies, flags, stream membership, `dest_names`
  and write log (`object.rs:290` onward; `capture_runtime_table` shows the
  cloned fields at `object.rs:348`). Preview mutates only its clone.
- `FontCache: Clone` shares immutable `Rc<FontFace>` and clones descriptor/
  used-tag maps. `FontFace` has no interior mutability; `mark_native_used`,
  `register_imported` and `write_shared_font_objects` take `&mut FontCache`, so
  they can only mutate the clone. Subset tags allocated during preview live in
  the clone's `used_tags`.
- `SourceCache: Clone` clones the imported `lopdf::Document`, identity map,
  queue and written set; preview finalization does not write imports. Images
  are already materialized as object bodies; preview finalization does not
  decode or mutate `ImageStore`/`pdf_image_data`.
- `PdfDocument.fonts[].used` is a prefix-wide set. Preview does not mutate it
  or the owner. Per-page font usage would require new shipout-side tracking;
  do not invent it.
- The spike must still prove isolation by continuing the owner after preview
  and comparing the durable final PDF byte-for-byte with a clean control. A
  fingerprint or successful clone is diagnostic only.

## Cross-page references and unsupported resources — explicit policy

- A selected page with local-only content/resources is the first target. Link
  annotations and named destinations that target a page outside the one-page
  tree are **not guaranteed** to resolve; the preview is visual-only. The
  first spike suppresses outlines and the name tree and does not claim link,
  outline, named-destination or open-action behavior.
- Annotation bodies on the selected page remain as written (rects, appearance
  data). Their presence in the page dictionary does not promise interaction.
- Outlines, catalog tokens and trailer tokens from the in-progress document are
  omitted from the preview rather than guessed. They are finalization-time
  metadata, not page drawing.
- Imported PDF forms are included only when the existing importer already
  wrote a complete Form XObject at shipout. Unsupported imported resources are
  already refused/failed by the existing importer; no new support is claimed.
- Object streams / xref streams use the existing `ObjectStore` path. If the
  fixture enables them, the preview clone retains prefix stream membership and
  `finish` flushes it; no new stream encoding is added.
- A used-but-bodyless slot at the pause (for example a forward page begun but
  not shipped, or a pending object begun before its body) makes existing
  `finish` refuse. That is an honest refusal. The first fixture avoids
  forward references across the pause; do not "fix" it by deleting slots.

## Shipped-page count is not visible-preview or latency evidence

`total_pages` is the TeX-side accepted shipped-page count. It says nothing
about rendering, viewer display, visibility, or how long a reader needed.
Page 1 having been shipped in the VM does **not** make page 1 the visible
preview page or the affected page. The spike records the actual pause count,
the selected `CommittedPage` object id and its physical page index, and compares
that exact index in the clean final PDF. No rendering or latency claim is made
until an actual renderer is exercised; missing copy cost and rendering
correctness remain unknown and are not estimated from page averages.

## Later cooperative cancel / stale output (map only, no implementation)

- The pause is already after fetch/reswitch and before tracing/dispatch; the
  fetched token remains pending and the continuation dispatches it exactly
  once (`dispatch.rs:40`, `dispatch.rs:81`, `dispatch.rs:101`). This is the safe
  dispatch pause a future cooperative cancel could inspect.
- A later cancel path could drop only the paused attempt/staged state; it must
  not publish, roll back a durable head, or join a broad scheduler design. No
  cancellation code or threads are added here.
- Existing continuity tickets already prevent stale output: owner/key/
  generation/request-epoch/expected-head are checked before durable write
  (`continuity.rs:498`), receipts recheck head and epoch (`continuity.rs:554`),
  and a verified publication advances head so old tickets fail. Snapshot edit
  instantiation rejects a stale generation before cloning (`snapshot.rs:777`).
  Retired tickets only drop staged state; they do not publish.
- The preview artifact is outside this ticket protocol. It must never write a
  durable role and must never be treated as a publication. If a future preview
  is ever published, it needs a separate explicit artifact rule; do not infer
  one from this map.

## Deliberate non-questions

No whole-product, editor API/UI, daemon, cadence, COW/fork, frame/capsule,
performance, corpus, parity, race-free or crash-atomic design. No change to
font/object numbering on the ordinary path. No claim that the preview is a
supported public feature.
