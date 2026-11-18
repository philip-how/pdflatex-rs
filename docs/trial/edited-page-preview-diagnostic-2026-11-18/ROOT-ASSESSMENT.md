# Root acceptance — bounded edited-preview artifact, 2026-11-18

Accept the scoped artifact and same-owner publication result from `c7730723`.
This is not a production preview API, source GO, latency, UI freshness or
cancellation claim. Engine/configuration trees remain accepted `41cc4554`,
crates `475c6a7c`, native 834/0/66/schema 33; no broad suite was repeated.

Root read the full report, independent Grok review, profile/oracle/capture/
same-owner/stale-control code and finalizer helper. A fresh archive of the owner
commit passed 75 manifest entries at
`/var/tmp/lrs-edited-preview-root-archive-l1o5sumn`. The independent report is
preserved as `GROK-REVIEW.md`; it finds no material defect in these two proofs.

## Root verification

`/var/tmp/lrs-edited-preview-root-check-2026-11-18` contains a separate check,
four new pdftoppm invocations, PNGs and logs. It passed **25 assertions** without
rebuilding or executing the engine helper. Small records are copied into
`root-check/`; supplied raw evidence was not overwritten.

Root checked the actual pre-run frozen debug helper against
`787f373009d886c441f763c0aabbf9e6e231183a76dd532986e1ed13b4eefd18`,
109522952 bytes; both original and edited terminal/status pairs; final published
PDF/log/aux against their clean oracle; deterministic previews; and every saved
stale-control file's length, nanosecond mtime, inode, nlink, hash and file union
against the surviving post-refusal directory. That last check supplements the
executed in-process pre/post inventory assertions; it is not a race-free claim.

The independent 150/300 dpi renders passed the strengthened parser/pixel gate,
with the reported exact RGBA digests `7a39e226…` and `de8cad83…`. Root also ran
two separate tiny negative inputs: a wrong candidate PDF is rejected while
structure/render still pass; an absent full marker is rejected even though the
word EDITED still appears. No old candidate, oracle, facts, PNG or result was
altered for those probes.

## Review dispositions and limits

- Corrected report wording: three `PdfDocument` fonts at pause, five actual
  Type1 resource objects in the final preview including the imported Form.
- `render/verify-owner.py` preserves the original standalone verifier. The
  strengthened `verify.py` requires both full-marker flags, candidate/full-clean
  PDF equality, five Type1 objects, three Differences encodings and nonempty
  ToUnicode streams in addition to the existing render/structure checks. It
  requires explicit render/output paths and refuses to overwrite a result.
  Existing owner `verify.json` remains the historical original result; root's
  new `root-check/verified.json` is the stronger validation.
- Candidate P0 PDF bytes were overwritten by E1 publication, as expected for
  write-through outputs. P0 equality is an executed runtime assertion with
  retained terminal/status pairs and the surviving independent oracle0 PDF.
  Do not reconstruct or label an oracle copy as the lost candidate artifact.
- “Empty protected diff during” in the completion summary was imprecise. The
  built working tree included the recorded temporary cfg(test) patch. Empty
  committed-tree diff and clean restored working tree are separate facts.
  The actual executable is pinned as base PLUS patch; no clean-source build
  is claimed.
- `PreviewFacts` covers selected page/content/resources hashes, counts and
  cursor/pending state, not a complete graph digest or a direct hash of every
  edit-guard/font/image/import field. Same-owner exact continuation is the
  stronger exercised independence evidence. C's fingerprint remains diagnostic.
- One fixed-clock three-page fixture, one unread disk edit, stable warm aux and
  one newer same-byte request are covered. No arbitrary-document/custom drawing
  metadata/cross-page navigation guarantee follows. No display-ticket exists.

## Provider experiment

The Grok reviewer found the earlier ordinary DS diagnostic and this GLM edited
diagnostic sound within their different scopes. This GLM packet improves the
specific process gaps from the earlier task: contemporaneous actual-helper pin,
separate terminal/status pairs and no child cleanup. Two fixture/sequencing
failures were retained and repaired without guard changes. These are useful
observations about these tasks, not a controlled model ranking or speed claim.
Continue the isolated GLM trial for the next measurement; final source gates
remain unchanged if production code is proposed later.

## Next

The missing number is an actual edit-to-rendered-bitmap wall, including checked
capture, copying, finalization, external rendering and decode. Use
`ROOT-PREVIEW-LATENCY-PLAN.md` under the continuity contract directory. No supported
preview API should be inferred from the test-only staged-capture route. A real
paper may expose that this route needs an unread suffix even when preview itself
does not; report that refusal rather than relaxing capture admission.
