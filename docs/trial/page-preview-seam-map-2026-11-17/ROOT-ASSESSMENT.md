# Root assessment — preview remains an unproved diagnostic proposal

Read fullseammap/proofplan and actual PdfDocument::finish/build_pages_tree/
begin_page/ensure_pages/finish_page and session snapshot/instantiate code.
Direction accepted for a later private diagnostic: independentcompleteclone+
one-page view+existingfinalizer. No renderer/copycost/actualexport proof yet.

Clarifications before any spike:
- Do NOT suppress the actual mandatory PDF Catalog or trailer. Suppress only
  custom catalog/trailer additions and optional Info/name/outline/openaction
  metadata; existing finish must create a validCatalog/Pages/xref/trailer.
- Dropping arbitrary Pages attributes or custom catalog tokens is NOT always
  drawing-neutral: inherited Rotate/CropBox/etc and catalog optional-content/
  color configuration can affect rendering. First fixture must explicitly have
  no such custom/inherited drawing-affecting settings, or preserve and prove
  them. Scope restriction, not a new equivalence claim for arbitrary documents.
- finish_page writes raw Page dictionary/resources; page-tree finalization fills
  only selected nonempty parent group(s). Unselected prefixPage objects may
  retain references to unused/unwritten originalParents. Report such unreachable
  references/objects honestly; a one-page reachabletree is not a proof of full
  objectclosure or standardsconformance. Used-but-bodyless slots/refusedfinish
  are honest failure, never delete slots/synthesize bodies to force a green.
- Clearing named destinations is not a general annotation-support strategy.
  Firstfixture no cross-page/forward links or customcatalog dependencies; only
  visual/page proof, no interaction promise. Metadata introduced only on future
  page3 is not proof that prefixname/outline handling works; later separatecase.
- A stored display list position is not a renderedpixel proof: prefixfontsubset,
  resources/transparency/imports must actually render at150/300dpi comparedto
  selectedcleanfinalpage. Originalownercontinuation finalPDF/log/aux/terminal/
  status must remain exact. Fingerprints onlydiagnostic, don'tassumeclonesafe.
- Unedited snapshot instantiate is refused for continuitysnapshots. Firstspike
  ordinarycontinuitydisabled, no bypassnewAPI. Previewexternaldiagnostic only,
  never FileLayer.publish/commit, no publiceditor/latencyclaim.

This docs-only map does not authorize implementation. The next allowed04slice
is sustainedmultigeneration continuouswall measurement under the separate
ROOT-SUSTAINED-REFRESH-LATENCY-PLAN.md; previewspike later explicitlyscoped.
