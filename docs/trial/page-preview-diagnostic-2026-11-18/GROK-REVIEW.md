# Independent review — ordinary one-page preview and edited-continuity brief

Reviewer: Grok 4.7, read-only, no child/model/provider call, no build, no source/test/doc edit, no suite/corpus/format/timing run.
Started `2026-11-18T09:53:58Z`. Written `2026-11-18T10:07:13Z`. Absolute stop `2026-11-18T10:45:00Z`.
Standalone directory: `/var/tmp/review-grok-preview-20261118T095358Z`. Previous evidence was not overwritten.

This is not a source GO, a production preview API, or the root-owned Sol source gate.

## Checkout identity

| Item | Value |
|---|---|
| Local HEAD | `405b292a1951c4e5ade741e695e83231838509b6` |
| Branch | `t3/13f0fe12` |
| Worktree | clean |
| HEAD subject | Record 05:55 pricing pause and verified 10:00 resume |
| Accepted engine | `41cc4554d22dbd793dc1fecab4f939ceb37da9df` (ancestor of HEAD) |
| `crates` tree at HEAD and at `41cc4554` | `475c6a7c95fa465717e14f961f71ddf933defe3e` |
| Diff `41cc4554`..HEAD under `crates/`, `Cargo.toml`, `Cargo.lock`, `vendor/`, `scripts/` | empty |
| Accepted accounting, not rerun | 834 passed / 0 failed / 66 ignored / schema 33 |

`docs/trial/MANAGER-NOTES.md` was read first. The pricing pause does not apply to this authorized review. No paid launch was made.

## Verdict

1. The retained ordinary one-page proof supports its narrow claim: two fresh clones export the same one-page PDF of the actual shipped page, that page’s shipout-frozen dictionary/content/resources match the independent clean page, the PNG and imported Form bodies match, Catalog/Pages/xref/trailer are the mandatory one-page tree, and the original owner can continue to an exact full commit. No overlooked source, resource, tree, font, finalizer, or oracle defect invalidates that claim.

2. The proposed temporary edited-continuity proof can preserve the real owner, ticket, and guard and can test the new invariants, if the temporary test follows the corrections below. Those corrections do not change production guards, drop exact publication equality, or invent a display-freshness ticket. The upcoming task can proceed under `ROOT-EDITED-PAGE-PREVIEW-PLAN.md` with those corrections binding. A typed refusal from an unchanged seam stays an honest result.

## What was audited

Read in full: `docs/trial/page-preview-diagnostic-2026-11-18/REPORT.md`, `ROOT-ASSESSMENT.md`, `commands/temporary-cfgtest.patch`, `render/verify.py`, `root-check/RESULT.json` and `root-check/check.py`, and `docs/trial/publication-continuity-contract-2026-11-16/ROOT-EDITED-PAGE-PREVIEW-PLAN.md`.

Source read for the seams the claim depends on: `PdfDocument::finish` / `build_pages_tree` / `write_font_objects`, `FontCache::mark_native_used` / `write_shared_font_objects`, `ObjectStore` clone, `deep_clone_vm` / `deep_clone_fonts`, `CharInfoStore` clone, `clone_session_host`, `snapshot` / `snapshot_staged_replacement` / `instantiate` / `instantiate_edited`, `capture_derived_edit_baseline_with_parent`, `register_request` / `check_publication`, and `CompileAttempt::commit` / `FileLayer::commit`.

Retained PDFs were parsed with PyMuPDF. No engine binary was executed and the 834-test suite was not rerun. Root’s four `pdftoppm` invocations were not repeated.

Known limits not treated as new blockers: debug execution, missing contemporaneous helper pin and later retrospective freeze, unauthorized incremental cleanup with the later 796-pin audit, `verify.py` hardcoding `./embedded.pdf` and leaving renderer exits out of its predicate, and no independent retained clean-terminal file. Root’s `check.py` did check the actual `PTEX.FileName` and the four renderer exits.

## Question 1 — ordinary artifact and owner isolation

The narrow claim holds.

The temporary test pauses the same ordinary owner at `AfterShippedPages(2)`, captures a complete snapshot, and finalizes two `snapshot.instantiate` clones through `export_one_page_preview`. Continuity is off, so `instantiate` is the ordinary clone path (`snapshot.rs` refuses it only when `continuity` is `Some`). The export keeps the last committed page, clears only that clone’s destination-name table, and calls the existing `PdfDocument::finish`. It writes with `OpenOptions::create_new` and does not call `publish_pdf` or the session `FileLayer`.

`deep_clone_vm` is an exhaustive destructure. `ObjectStore`, `PdfDocument`, `FontCache` maps, image bytes, and `SourceCache` clone as owned values. `CharInfoStore::clone` copies the character-info words; `deep_clone_fonts` recreates `char_base` aliases with `shared` only inside the clone. `FontFace` is shared through `Rc`, and finish only reads it. Subset tags and descriptor glyph sets are written into the clone’s own `FontCache`. `clone_session_host` copies the attempt `FileLayer`; the shared piece is `Arc<Kpse>`. This export does not resume the clone and does not perform a new file lookup, so that cache is not exercised. The live publication ticket is not inside the VM. `FileLayer.continuity` is bound only in `commit`, after the layer has been taken from the attempt, so a preview finish cannot mark the owner unknown.

The test then continues and commits that same owner. Exact PDF/log/aux/status/terminal agreement with a clean run that finished before any preview is the isolation evidence. Fingerprints are supplementary. The known gap is that `owner-terminal.bin` stores the clean terminal after an in-process equality assertion, not a separately retained pair. That does not erase the assertion, and it is already disclosed.

Independent parse of the retained files, not a second pixel run:

- `preview-a.pdf` and `preview-b.pdf` are the same 56,206 bytes.
- Preview page 1 and clean page 2 have equal page dictionaries, equal decoded contents, and equal resources dictionaries (both resources object 10).
- PNG object 8 is 480×260 Flate, and the decoded image streams match (`374400` bytes, sha256 prefix `b4fec26c67574cb6`).
- Form object 9 dictionaries and decoded streams match (`133` bytes, sha256 prefix `d764adf77db217f4`). `PTEX.FileName` is the string `./embedded.pdf` on both. Root’s checker used the key lookup, not the hardcoded verifier label.
- Extracted preview text contains `Selected page two text` and does not contain `Page three text`.
- Catalog is `/Type /Catalog` with `/Pages 7 0 R`. Parent 7 is `/Type /Pages` `/Count 1` `/Kids [11 0 R]`. Trailer has `/Size 38` and no Info/ID/Names/Outlines/OpenAction. No `/Annots` on the selected page.
- All five Type 1 font objects have non-empty `/ToUnicode` streams. For each corresponding font, the ToUnicode cmap bytes match the clean document even though the object numbers differ. Three encodings carry `/Differences`, matching the root check.
- Unreachable objects are exactly 1, 2, and 3. They are the orphaned first page, not three empty slots: object 1 is that page’s resources, object 2 is a `/Type /Page` whose `/Parent` is still 7, and object 3 is its 208-byte content stream. They are outside `/Kids`. The one-page tree claim and the “not a minimal closure” disclosure both still hold. A consumer that walks the page tree sees one page, which is what `pdftoppm` rendered.

Font programs are intentionally not byte-identical to the finished three-page file. `write_shared_font_objects` assigns the subset tag from the glyph set at finalization. At the page-2 pause, page 3 has not contributed glyphs, so the preview tags are `OHCNLL+CMBX12`, `ZNTUJX+SFRM1000`, and `ZHZPNY+CMR10`, while the clean file has `AJUMGU+CMBX12`, `SVPIKA+SFRM1000`, and `KGVGIZ+CMR10`. Preview FontFile lengths are 9848, 12896, and 8005; the clean lengths are 10448, 13613, and 8295. The shipout-frozen content and resources dictionary do not include those bodies. Exact 150/300 RGBA, as already recorded by root (`0e965dee…` at 1241×1754 and `3338d39c…` at 2481×3508), is the right visual oracle. Requiring FontFile or subset-tag equality against the full document would be a false failure. The retained report does not make that claim.

`page_ref` is a byte scan for `/Contents` and `/Resources`. This fixture’s page dictionary is a flat object with one of each key, and the external MuPDF comparison does not use `page_ref`. It is not a defect in this artifact.

## Question 2 — edited brief versus the real seams

`snapshot_staged_replacement` is `&self`. It refuses unless the attempt is paused, tracking is disabled, the attempt is an edited continuity branch with a ticket and a checked parent revision, and `capture_derived_edit_baseline_with_parent` accepts the clone. On success it stores a prospective `to_generation = generation + 1` and `head_after = head + 1` only inside the returned snapshot. It does not start a pool, promote, mint a seal, relabel Original, or advance the live generation or head.

`capture_derived_edit_baseline_with_parent` is the real closure: disk main only, canonical path and `nlink == 1`, on-disk bytes equal to `guard.admitted_raw_sha256`, an unread suffix (`file.next` strictly inside the line bank), the line bank equal to those disk bytes, one original `SourceOpen`, no raw utility on the main, and late resource/lookup/scalar receipts present and unpoisoned. PNG and PDF inclusion on the edited branch go through `read_file_io(..., Whole)` and, for PDF, `source_file_stat_io`. A whole read registers a late resource; a later stat of that same path is allowed. That is compatible with this fixture. If this closure returns a typed reason, the test must keep it. Dropping the image or the import, or weakening the guard, is not a repair.

`SessionSnapshot::instantiate` returns `Unsupported("continuity P1 does not enable unedited snapshot instantiation")` when the snapshot carries continuity. The edited preview must use `deep_clone_vm(snapshot.captured_vm())` and the existing external finalizer. It must not call `instantiate`, and it must not clear continuity to make `instantiate` succeed.

`register_request` increments `request_epoch` before minting the token, including when the new request is the same disk bytes (`RequestedSource::Disk` has no content digest). `check_publication` then returns `StaleSourceRequest` when the ticket epoch differs. `CompileAttempt::commit` calls `continuity_guard_for_commit` and maps that error to `CommitError::ContinuityNotReady` before `take_attempt_layer` and before `FileLayer::commit`. `FileLayer::commit` itself also runs `verify_before_write` before the first durable publication, but this epoch control should fail at the earlier `ContinuityNotReady` point. `ContinuityUnknown` is the post-write failure and is the wrong expected variant.

Display freshness is not implemented. A preview file left on disk after a refused commit is outside this proof.

## Ranked findings

No new material-correctness blocker in the retained ordinary proof.

1. **No defect — font-program inequality is expected.** Evidence above. Do not reopen the ordinary result over subset tags. The next oracle must not demand FontFile or BaseFont-tag equality with the completed document.

2. **No defect — unreachable 1, 2, 3 are the orphaned first page.** Already covered by the non-minimal-closure disclosure. The mandatory one-page Catalog/Pages tree is intact. Do not add a reachability prune.

3. **No new process blocker.** Debug binary, retrospective pin, cleanup, verifier predicate, and missing terminal pair stay disclosed limits.

## Binding corrections for the temporary edited proof

These are test constraints. They are not permission to edit production guards, budgets, receipts, anchors, or the finalizer.

1. **Session and admission.** Build the edited session with `ContinuityPolicy::Enabled` and `ObservationPolicy::FieldSensitive`, fixed clock `946684800s/0us`, closed stdin, captured terminal. Do not reuse the ordinary preview helper `open_session`, which leaves continuity and observation off. Admit with `EditedInput::Disk` and `instantiate_edited`. Memory-main staged refresh is unsupported (`MainSourceOrigin` other than disk returns `Unsupported` in the derived capture).

2. **Where the edit is written.** `capture_derived` reads the live main at `parent.entry_path` and requires those bytes to equal the admitted digest. Copy the pre-edit world to an independent oracle directory first. Write the same declared edit into the live main and into the oracle main. Register the request on the live session. Do not write the edit only into the oracle, and do not feed the edited owner’s later aux back into the oracle. The oracle run is an ordinary fixed-clock session (`open_session` / continuity disabled), same source bytes, no one-sided `typeout` or refresh marker.

3. **Capture without promotion.** Call `snapshot_staged_replacement` on the paused edited owner. Do not call `begin_staged`, `capture_staged`, `select`, or `promote_staged`. Assert the live generation, head, and request epoch are unchanged by the call and by both exports. The snapshot may record prospective `to_generation` and `head_after`. Do not change production code so those fields equal the live counters or so the call applies them. Keep C immutable and assert its captured identity is unchanged. Overshoot is not relabeled: record `status.pages` and the prefix cursor; the selected page is the last committed page only when that count is the declared page.

4. **Preview clones are finalizer-only.** `deep_clone_vm` twice on `captured_vm`. Export with the existing one-page finalizer to create-new paths outside the session root. Do not `try_continue` a preview VM and do not `commit` it. Resume would share `Arc<Kpse>` with the owner; commit would publish through the cloned layer’s output root. After both exports, require the paused owner and `captured_vm` page/content/resources hashes, object/font/image/import signatures, and edit-guard poison flag to match the pre-export values. Preview names must be absent from the overlay and from the later commit set.

5. **Same-owner publication.** Continue that same edited owner and `commit` it. Exact artifact union, durable bytes, log, aux, terminal, and status/pages must equal the ordinary oracle. Keep both terminal files and both status records. Generation and C stay unchanged. Head and world move only through that verified commit. The selected clean page must contain the edited marker. Renderer: `/usr/bin/pdftoppm -png -r 150|300`, preview `-f 1 -l 1`, clean `-f N -l N` for the recorded shipped index. Successful exits are part of the pass predicate. Compare dimensions and decoded RGBA, and record a mismatch count and bbox without normalization. Check actual Type 1 / ToUnicode / Differences, the PNG, and the Form `PTEX.FileName` by reading the objects. Do not compare subset tags or FontFile bytes to the full document.

6. **Stale-request control, separate context.** Complete a valid pause, staged snapshot, and external preview first. Then `request_source_revision` with the same disk bytes. Continue the old owner. Its `commit` must return `CommitError::ContinuityNotReady` whose reason is the `StaleSourceRequest` text (`stale source request (latest epoch …, ticket …)`). Durable inventory of the output root is unchanged across that commit. Do not expect `ContinuityRefused` or `ContinuityUnknown` for this case, and do not alter `check_publication`. The old preview file may remain. Do not claim cancellation, visibility, or a display ticket.

7. **Process already required by the brief, restated only where the last packet drifted.** Freeze and hash the actual debug diagnostic binary, including `--list`, before the run. Debug is enough; no timing claim. Restore trap back to exact `41cc4554` before any docs-only commit. The child does not delete caches. Retain every failed run. If aux is not stable in the declared warmup (at most two passes), or the staged capture refuses, preserve that result.

## Proceed

The upcoming edited-preview task can proceed under the existing brief with corrections 1–7 bound to the temporary test. No production change is identified. No source GO is given. The final independent Sol source gate remains root-owned.
