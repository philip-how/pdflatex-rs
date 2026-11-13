# PDF raster state isolation (2026-11-13)

Status: **narrow comparer-state false raster failure repaired and verified** on
the retained arxiv-2611.14425 pair, with a permanent self-contained regression.
No engine, PDF, source, reference or format was changed.

Actual UTC: start `2026-11-13T16:19:28Z`, close `2026-11-13T16:52Z` (Friday,
paid window open, elapsed about 33 minutes). One-time paid pause is verified
enabled/bound with next run `2026-11-16T00:55:00.000Z`, task
`scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`; this work finished far before that
HARDSTOP and outside the blocked weekday windows.

Branch `t3/isolate-raster-inspection-state`, base `6c81eb9`, author
`Philip Howard <161447541+philip-how@users.noreply.github.com>`.

## Scope and immutability

Changed only `bench/texbench/texbench/compare.py` and
`bench/texbench/tests/test_compare.py`, plus this report/repro. No engine,
vendor, Cargo, package, source, golden, normalizer, PLAN or MANAGER-NOTES file
was changed. No Rust build, reference rebuild, engine run or format rebuild was
performed.

Retained runtime and format are byte-unchanged (rechecked):

- `/home/philip/.t3/worktrees/latex-rs/t3-9386e1db/target/debug/lrs-vm`
  SHA-256 `8d571c2b2e85f9439883a5347a7e3c5919a89f6dcd3d60c21368a963f83ffea3`.
- `/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt`
  SHA-256 `c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96`.

## Proved root: per-document inspection changes later render

The diagnosis was consumed unchanged:
`docs/trial/STAGE5-GATE-ONLY-DIAGNOSIS-2026-11-13.md` and
`docs/trial/stage5-gate-only-diagnosis-2026-11-13/probe_14425.py`.

Retained pair:

- reference
  `.../corpus-stage5-arxiv-2026-11-13/reference-work/arxiv-2611.14425/work/Revised_Template.pdf`
  SHA-256 `61bfd622ec1cd75acc68274b704d9896a99c420d02c6e93f2a7f3de393bc6aed`;
- candidate
  `.../corpus-stage5-native-pilot-2026-11-13/cases/arxiv-2611.14425/candidate/Revised_Template.pdf`
  SHA-256 `8cc50657cfc1f29a79a8a5022e741cc93f1d9b176920516bc46366859fd375da`.

Independent read-only probe (`probe_14425_state.py`, raw log
`probe-14425-sequence.txt`):

- Fresh handles render both PDFs identically: page-4 RGB SHA-256 prefix
  `39945a5923b2b2f8` for both (the normal/reference pixels).
- On one handle, `get_image_info(hashes=True)` followed by `get_pixmap` gives
  `02a96eb52472b151`, **16,420 changed pixels**, bbox `[632,630,1115,768]`.
  The public comparer recorded bbox `[632,630,1116,769]`.
- Inspect both documents, then render both: reference is normal
  (`39945a...`) and candidate is altered (`02a96e...`), producing the recorded
  false gate failure. Interleaving/rendering in either direction changes which
  document is altered; full-page reversed order still gives the same page-4
  false difference.
- Four isolation strategies were measured against independent untouched
  baselines: (A) fresh parallel render handles, (B) a fresh render handle per
  page, (C) inspect all pages, close inspection handles, then render fresh, and
  (D) inspect in reverse or forward order then render fresh. Every strategy
  gave **0 changed pixels on all 5 pages for both PDFs**, including repeated
  runs and an inspected handle left open.
- Boundary proved for this pair/PyMuPDF 1.26.7: the cache is per document
  handle, not a leaked process-global store. A newly opened uninspected handle
  remains normal while an inspected handle is open or after it is closed.
  Render-before-inspection alone was therefore not accepted: inspection of an
  earlier page or any later inspection of the same handle changes later
  renders, so the smallest robust fix is a dedicated pristine render handle.

## Fix

`compare_pdfs` opens two additional fresh handles, `render_a`/`render_b`, per
comparison. They are used **only** for `raster_diff` (and the missing-page
artifact); they are never passed to `inspect_page`, `glyphs`, `page_content`
or `Envelope`. The existing inspection handles and every semantic call are
unchanged, so image hashes, properties, decoded bytes, SMask, Decode,
Interpolate, colorspace, resources, node budgets and guards remain exactly as
strict as before. No dependency version, cache constant, tolerance, PNG
equality, flattening, re-encoding or case exception was introduced.

Relevant lines: `bench/texbench/texbench/compare.py:431-439` (dedicated
handles), `:504` (raster uses render handles). Source hash
`acb34d71123711e1a3b8a322ffcef1ee4a5d65b10a7a104dc9cd77ee7f8f549e`.

## Permanent regression

`bench/texbench/tests/test_compare.py` now builds a deterministic
self-contained 3-image `/Indexed` RGB PDF (about 455 KB) with the cache-heavy
geometry. It demonstrates both directions:

- Baseline with the pre-fix comparer: gate **False**, target **True**, page 1
  raster **False**, **17,640** changed pixels, only `{raster: 1}` (the exact
  false-failure shape).
- Fixed comparer: self compare, identical semantics with different Flate
  packaging, reference/candidate swap, and repeated compares all gate+target
  pass with **0** changed pixels, even while a separately inspected handle is
  open.
- A real content change still fails: **10,574** changed pixels, gate False,
  `{images: 1, raster: 1}`. Setting `/Interpolate` on an image still fails the
  semantic envelope. The comparer's image-record/hash, SMask, Decode,
  colorspace and decoded-byte logic is untouched; existing compression-only
  and one-pixel failures are retained, and this test adds the Interpolate
  negative.

Full Python harness run once on the final source: **Ran 72 tests in 44.278s,
OK (skipped=1)** — 71 passed, 1 pre-existing TeX Live integration skip (prior
baseline 69 passed + 1 skip, plus these two meaningful tests). Raw log
`full-harness.log`.

## Actual 14425 after fix

Unchanged public CLI:

```
python3 -m texbench compare REF CAND --output .../14425-public-fixed
1/1 gate passes (100.0000%), 1/1 target matches.
```

`report.json`: gate **True**, target **True**, page counts **5/5**, target
pages **5/5 identical**, raster exact on **all 5 pages**, changed pixels
`[0,0,0,0,0]`. Baseline control with the pre-fix comparer from base `6c81eb9`
on the same retained bytes: gate **False**, target **True**, page 4 **16,420**
changed pixels, bbox `[632,630,1116,769]` — the diagnosis reproduced exactly.

Exact runtime association (no new every-pass claim): this PDF was produced by
the stage-5 native pilot at `2026-11-13T15:35:42Z` with the retained **541**
runtime source `8aff613` (on `b7a3036`) binary
`252ce05c60fc3282d89b688229bf8a39befb39de2868baf59f9993ad7affab18` and schema-33
format `c68b93...`. It was **not** freshly compiled with the current 542
runtime `586e3a4` / current binary `8d571c2b...`; no engine/paper/reference
recompilation was performed. The pilot's already-verified **3/3 ALL aux**
result stands; this note only reuses the retained PDF and does not restate or
extend acceptance.

Retained-artifact hashes verified unchanged: **57/57** reference-corpus 14425
entries and **64/64** native-pilot 14425 entries (`sha256sum -c --quiet`), i.e.
the exact PDFs, source/prepared files, aux/bbl/out snapshots, external outputs
and result metadata. No retained path was written. No full 76/100, full-corpus,
parity or performance claim is made. Reference pixels are from the retained
pinned-pdfTeX reference PDF; the fixed comparer independently rendered both
sides; no reference was regenerated.

## Raw evidence

Outside git:
`/home/philip/.cache/latex-rs-build-tmp/pdf-raster-state-isolation-2026-11-13/`,
33 files, self-excluded manifest `raw-sha256.txt` SHA-256
`75bbb3a02c09d66bf4377a373a58991c0523c6038312a9d9e31755ee39fe4ea0`.

Key hashes (full list in the raw manifest):

| artifact | SHA-256 |
|---|---|
| `14425-public-fixed/report.json` | `f5b7b42baa270e226ca92fc29c4142754a7cdb63d6648715609966f4e73dbb7a` |
| `14425-public-old.json` | `59fd7e1c403a7db6ed18f0f7e07cfa04900d8926482282ad6f3a0805f61d4658` |
| `full-harness.log` | `e1c88623a0b6fd4930a3f531837040fd7b58088058524957d4927965887bb177` |
| `probe-14425-sequence.txt` | `c40ead9b147b0c0d37161a27d7d442aad9ef0df5ff1e5cbf57f9ce19ca253aeb` |
| `probe-14425-isolation.txt` | `b0168aabe66f2905066264faa6192032fc3299d7b47b1009f3360100cdb5c148` |
| `probe-fixture.txt` | `fef95e7f8cc1dd45d6725697bce0e5883b627444e0d67775fae063d5b0af3aa4` |
| `fixture-baseline-old.json` | `3b1665703038f8f1f78a3732fd5dbd5c8ab0ce037f220398bd51ecc76f17a9fe` |
| `fixture-fixed.json` | `7784a04f76b6b7578b1dbb8fc3b5effa8af7eaa848a742403932e88b47177a19` |
| `fixture-changed-fixed.json` | `9608942e79e0a3265779ec9a47a684341ef8d7f2cd5b62397e8ada11343ce009` |
| `14425-public-old/page-0004/reference.png` | `59aa46f4562a5fab0d1221c6b6f5985f4ba42f0a61302549b3374edad1150e01` |
| `14425-public-old/page-0004/candidate.png` | `c74b2aa17faad0a1b8af4bb666c1a2b36cf52ec9e3ca0971227ddf16d3c4d93e` |

Committed repro: `probe_14425_state.py`, `commands.sh` and self-excluded
`SHA256SUMS` in
`docs/trial/pdf-raster-state-isolation-2026-11-13/`. Test-file hash
`c350dea2b4f95d1f84f5b65831596c38c2963ca4c31ebf8cb49434804170ab6f`.

## Not claimed

- No engine/raster defect, no engine fix, no dependency upgrade, no cache
  retuning and no PDF/reference rewrite.
- No waiver or relaxation of image hashes, decoded bytes, SMask, Decode,
  Interpolate, colorspace, resources, node counts or any gate/target check.
- No full 76/100 corpus, all-pass, parity or performance claim. The 14425
  pilot's prior 3/3 aux evidence is untouched but is not re-adjudicated here.

Hand-off: branch `t3/isolate-raster-inspection-state`, commits by
`Philip Howard <161447541+philip-how@users.noreply.github.com>`.
