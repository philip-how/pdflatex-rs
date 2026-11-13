# Stage-6 arXiv native differential pilot (2026-11-13)

Status: **bounded native differential pilot complete for the 13 NEW stage-6
arXiv reference-ready documents.** All 13 cases were attempted; all 13 produced
valid candidate PDFs with engine exit 0, zero candidate TeX error lines and the
exact locked pass schedule. **11/13 pass the strict PDF gate, normalized target
and every-pass auxiliary check. One case is a genuine gate+target difference
with every locked auxiliary pass equal. One case has no gate/target verdict
because the unchanged public comparer's 500,000-instruction form-call budget is
exceeded by both retained PDFs.** There was no native engine failure, timeout,
missing or invalid PDF, comparison panic, candidate external tool run or
no-verdict case other than that public inspection-budget refusal.

Actual UTC at session start: **`2026-11-13T19:51:09Z`** (Friday; paid window
open). Preflight-only verification passed before the validation run; the serial
campaign run-lock was written at `19:59:34Z`. One-time validation of `2301.06224`:
`19:59:13Z`-`19:59:20Z`. Remaining serial campaign: `19:59:34Z`-`20:01:25Z`
(**1m51s** of case wall-clock; **84.934 s** of engine invocation time). UTC was
rechecked at `19:51:09Z`, `19:59:12Z`, `20:06:32Z`, `20:09:53Z` and
`20:11:25Z` during the run and evidence write. The report, diagnostic and
checksums were completed at `2026-11-13T20:12Z`, about 21 minutes after the
first recorded session UTC. The manager hard stop is
`2026-11-16T00:55:00Z`. Campaign wall-times are not performance claims.

This is a measurement pilot for this new batch only. It is not a fix, an
89-native-pass result, a 76-native-pass or 65-native-pass result, a
100-document claim, a full-combined-corpus result or a performance measurement.
No engine, harness, Cargo, vendor, format, package, pinned source, golden,
normalizer, script, PLAN or MANAGER-NOTES file was changed. No build or format
rebuild was run. No old stage-1/2/3/4/5 or original-eight case was rerun. The
nested-destination and hpack worktrees were not used, inspected or polled.

## Actual result

| scope | actual |
|---|---:|
| stage-6 intake selected IDs | **30** |
| stage-6 reference-ready documents selected for this pilot | **13** |
| native engine runs | **13** |
| engine exits 0 | **13** |
| engine exits nonzero | **0** |
| candidate PDFs valid (PyMuPDF + pikepdf, page count) | **13** |
| PDFs with a gate/target verdict | **12** |
| gate PDF pass | **11** |
| target pass | **11** |
| every-pass auxiliary pass | **13 / 13 cases (30 / 30 passes)** |
| gate + target + auxiliary pass | **11** |
| genuine gate+target difference | **1** |
| no-verdict: public comparer form-call inspection budget | **1** |
| native engine failure / panic | **0** |
| comparison error other than the public budget refusal | **0** |
| candidate timeouts | **0** |
| candidate final-log TeX error lines | **0** |
| byte-identical PDFs | **0 / 12 compared** (informational only) |
| not run | **0 cases** |
| pages locked / candidate pages emitted | **218 / 218** |
| pages with a gate/target verdict | **197** |
| reference passes locked / candidate passes completed with aux | **30 / 30** |
| locked reference external-tool runs | **0** |
| pinned source-owned `.bbl` cases | **3** |
| pass-level source-owned `.bbl` installs | **7 / 7** |
| candidate external-tool runs | **0** |

The actual full-pass count for this batch is **11/13**. It is not a pass rate for
the existing 89 reference-ready documents or for the five generated smoke
fixtures. The 30 intake-selected IDs and the 17 intake-unavailable IDs are intake
counters, not native pilot cases; only the 13 reference-ready documents were run.
The two non-passing cases are retained; no failed case was rerun to seek a better
result and no successful case was substituted.

## Runtime, harness, format and source provenance

- Retained reviewed runtime:
  `/home/philip/.cache/latex-rs-build-tmp/fontattr-base-fix-target/debug/lrs-vm`,
  **64,309,568 bytes**, SHA-256
  `fc0d8bba245411a11d7ef24ff9c82ff3893db351b1b18cdd6643c1815b9d98af`.
- Genuine retained schema-33 format:
  `/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt`,
  **11,326,528 bytes**, SHA-256
  `a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224`,
  header `LRSFMT01`, schema **33**.
- Tested source: `dbb4afebaa06c7d22e053d8d6b73d70504eaf83e`; engine merge:
  `eda34a812fc63741c95572653d69d1f2911b9c8b`. For every case the driver
  rechecked that
  `git diff <tested_source,engine_merge>..HEAD --
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock`
  is empty. Pilot start head: `d2087711906611a74bd4dac3e9044145ca66c306`
  (docs-only stage-6 intake merge).
- Reviewed harness: `b88bcaf3071916135ff849d2189cc0bc80fa8807`. For every
  case `git diff b88bcaf..HEAD -- bench/texbench/texbench
  bench/texbench/tests` was empty. Pinned public harness file hashes:
  `compare.py` `acb34d71123711e1a3b8a322ffcef1ee4a5d65b10a7a104dc9cd77ee7f8f549e`,
  `build.py` `96a1e425169809ab6ea81f61b60bc4af0ef395c0e9d3d6ffd69c40dd02d7a9c3`,
  `prepare.py` `e039bd676a0cbf7c89436f1ff6b6ce4b92ec91f90778768a8ee88f70e3dbafcd`,
  `corpus.py` `b6afc3386a3bc93ed46693795053d934d521204f4ad11b507b8f3e1230976aa9`.
  The public `prepare(variant="unmodified")`, `build` and `compare_pdfs` APIs
  were used unchanged. The Python suite was not rerun in this pilot.
- Immutable stage-6 reference intake:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13/`.
  Committed intake `source-lock.json` SHA-256
  `d386771e4e95b0ac966a0f2a75f7a084bf9e37b2123d4f5e5e0d74198ed7c43a`;
  `reference-results.json` SHA-256
  `c4269de3777fcbda306341ac35591fe782be3dbc9ea80fcb8aa478e2daf531ad`;
  `commands.sh` SHA-256
  `893ac46b4283659dacb6a0c68ab774a8d4d1c98c2065590d72c356215b2e2395`;
  `reference_inventory.py` SHA-256
  `e4dab5239997f10103b98462bb198b8e8db34094f801b3c4d3f5eab5d9f4370d`.
  Raw manifest `logs/raw-sha256.txt` SHA-256
  `6ff26fec0ba791279dcd7af77c97fd96461b459d030916fec0ecb2449f365be3`
  (**827 files**, 0 self-entries), `sha256sum -c` passed before and after the
  campaign.
- Reference protocol remains pdfTeX `3.141592653-2.6-1.40.29` (TeX Live
  2026), `-no-shell-escape -interaction=nonstopmode -halt-on-error
  -file-line-error -recorder -synctex=1`, locked 2-4 passes,
  `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
  `LC_ALL=C`, `openin_any=p`, `openout_any=p`, `TMPDIR=/var/tmp`; no
  reference was rerun. The reference ran **0** external tools.
- Candidate command:
  `lrs-vm -fmt=<retained lfmt> -no-shell-escape -interaction=nonstopmode
  {main}`; serial, 120 s per engine pass, explicit no-shell-escape,
  unmodified variant, no lmodern injection, no source edit, no stub, no forced
  break, no compression override, no class/prepared-variant change. Every
  per-pass argv, working directory, log, start/finish UTC, duration and exit
  code is retained in `cases/<id>/case.json`.
- The manager notes record the one-time paid pause at
  `2026-11-16T00:55:00.000Z`, scheduled task
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound to manager thread
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`. The session was outside the blocked
  paid windows; no polling or manager wake was used.

## Scope verification

- The stage-6 lock contains exactly **30 unique IDs: 13 reference-ready and 17
  reference-unavailable**. All 30 had `native_status = not_run` before this
  pilot. Only the 13 ready documents were run; no unavailable document was
  treated as a candidate failure.
- The intake counts are unchanged: 30 selected, 30 downloaded/pinned, 22 source
  trees, 1 declared pdfLaTeX, 0 declared XeLaTeX/LuaLaTeX, 21 reference
  compiles attempted, 13 reference-ready, 17 unavailable, 0
  excluded-not-pdflatex, 0 limit-skipped. The 13 ready cases lock **30
  reference passes, 218 pages, 0 reference external-tool runs and 3 legitimate
  source-owned `.bbl` cases**.
- All 30 IDs are new/deduplicated against stage-1 pinned 23, stage-2 pinned
  20, stage-3 pinned 20, stage-4 pinned 20, stage-5 pinned 20, class-breadth 8
  and the original eight arXiv IDs: overlap is empty in every set. The
  original metadata-only remainder is 0; that is an intake statement, not a
  100-document milestone.
- The 17 unavailable documents are source/package/encoding/intake limitations
  reported with their first actual reason and are **not** native failures. They
  were not fetched, compiled, patched or substituted for a runnable candidate:
  - 8 `source_is_pdf_only_not_tex` (`2304.14139`, `2301.07588`, `2301.08133`,
    `2301.07466`, `2301.08900`, `2301.08901`, `2301.11809`, `2302.01685`);
  - 3 `missing_package` (`2301.02599` `ascmac.sty`, `2301.02290` `dsfont.sty`,
    `2301.08747` `eulervm.sty`);
  - 1 `missing_class` (`2301.01192` `IEEEtran.cls`);
  - 1 `missing_font_encoding` (`2302.01911` `ot2enc.def`);
  - 1 `missing_input_encoding` (`2301.01550` `cp1251.def`);
  - 1 `eps_requires_conversion_without_shell_escape` (`2301.04640`);
  - 1 `source_compile_error` (`2301.12078`, `\author` paragraph ended);
  - 1 `main_input_not_unique` (`2302.01907`, three AMS template toplevels).
- Existing real reference-ready documents are **89**; this batch contributes
  13 of them. This pilot measured 13 native cases, not 89 native passes. The
  previous 76 reference-ready union and its native-pilot history are unchanged;
  this batch's 11/13 is not folded into a 76 or 89 native-pass count. The five
  generated smoke fixtures remain separate.

## Method

- Report-local driver:
  `docs/trial/corpus-stage6-native-pilot-2026-11-13/run_native_pilot.py`,
  adapted from the stage-5 native-pilot driver to the **actual stage-6 lock
  fields and protocol**. It verifies the lock and results field-by-field rather
  than copying prior claims: 30 IDs, 13/17 status split, 0 excluded, 30 passes,
  218 pages, 0 reference external-tool runs, 3 source-owned `.bbl` cases, the
  exact pass schedule, all 11-suffix presence maps, pristine preparation and
  all reference artifact hashes. Every case is then prepared again from the
  pinned source with the unchanged public prepare API.
- Every case starts from a **fresh source-only workdir**: the pinned source
  tree is prepared again and its hash must equal the pinned source hash. No
  reference work directory, final reference auxiliary file or output PDF is
  copied in. The pre-pass-1 auxiliary names and bytes must equal the pristine
  pinned source exactly; every case reports
  `prepass1_names_equal_pristine_source=true` and
  `prepass1_bytes_equal_pristine_source=true`. The only pre-existing auxiliary
  bytes are source-owned: `2301.06224` (`Applied_math_review.bbl`, 9,777 B),
  `2301.08149` (`polynomials.bbl`, 6,341 B; the source archive also carries
  `polynomials.out`, 1,045 B) and `2302.02378` (`main.bbl`, 213 B). No case had
  a seeded output PDF.
- Candidate pass count is forced to the exact locked reference schedule. The
  retained reference external bytes are installed **after the same associated
  pass and before that pass's auxiliary snapshot**, exactly as the public build
  protocol records: **7 pass-level installs across 3 cases**, all pinned
  source-owned `.bbl` bytes (2 + 2 + 3). No external tool output was generated
  in this pilot. The candidate ran **zero** external tools.
- Every pass's auxiliary bytes are retained for both sides under
  `cases/<id>/aux/{candidate,reference}/pass-N/`, with per-pass SHA-256 maps and
  exact file-name/suffix presence for all 11 suffixes. External install bytes
  are retained separately under `cases/<id>/external/`. Final auxiliary bytes
  are compared directly; final convergence alone is never accepted as
  sufficient. Both PDFs' exact bytes are retained under `cases/<id>/pdf/`.
- PDF validity, engine exit status, TeX error lines, page count, gate, target,
  every-pass auxiliary state and comparison errors are recorded separately. A
  nonzero engine exit or invalid/missing PDF is a failure, never a pass. A
  candidate log containing actual TeX error lines would also be a failure. No
  such case occurred.
- No comparer budget, depth, key, alias, tolerance or compression exemption
  was changed. The public comparer's 500,000-node/instruction semantics budget,
  media boxes, font outlines, links, annotations, paths, images, outlines,
  document metadata and 144 dpi raster checks are unchanged. `byte_equal` is
  informational only; no compression 0 was forced and no whole-PDF identity is
  claimed. `near_passed` is recorded but is **not** a pass.
- The first ready case run was the cheapest validation case `2301.06224`
  (2 passes, 11 pages). It is counted once in all totals and was not repeated.
  There was no second full batch. The remaining 12 cases ran serially, smallest
  first, largest last.

## Per-case result

`ext` is the retained source-owned external bibliography. `gate` is the strict
PDF gate alone; `target` is the normalized content-stream target; `aux` is the
every-pass auxiliary check. `passed` requires all three. `nv` means no
gate/target verdict.

| id (arXiv) | class | pages | passes | ext | gate | target | aux | status | first divergence |
|---|---|---|---|---:|---|---|---|---|---|---|
| 2301.06224 | article | 11 | 2 | source `.bbl` | pass | pass | pass | **passed** | none |
| 2302.02378 | article | 2 | 3 | source `.bbl` | pass | pass | pass | **passed** | none |
| 2301.09643 | extarticle | 7 | 2 | none | pass | pass | pass | **passed** | none |
| 2302.01341 | amsart | 12 | 2 | none | pass | pass | pass | **passed** | none |
| 2302.01905 | article | 12 | 2 | none | pass | pass | pass | **passed** | none |
| 2301.02430 | birkjour | 14 | 3 | none | pass | pass | pass | **passed** | none |
| 2301.09677 | article | 14 | 2 | none | pass | pass | pass | **passed** | none |
| 2301.06797 | article | 16 | 2 | none | pass | pass | pass | **passed** | none |
| 2301.06006 | article | 17 | 2 | none | pass | pass | pass | **passed** | none |
| 2301.05280 | article | 20 | 2 | none | fail | fail | pass | **different** | p18 glyph origins / text / raster |
| 2301.08149 | article | 21 | 2 | source `.bbl` | nv | nv | pass | **no verdict** | public form-call budget on both PDFs |
| 2302.01912 | svjour | 22 | 3 | none | pass | pass | pass | **passed** | none |
| 2301.07534 | elsarticle | 50 | 3 | none | pass | pass | pass | **passed** | none |

All 13 candidate PDFs have the same page count as their reference, all 13
validity checks pass, and all 13 candidate final-log TeX error/`file:line`/fatal
line counts are zero. Candidate PDF SHA-256 values and byte sizes are in
`results.json`; `byte_equal` is false in every compared case and remains
informational only.

## Difference 1: `2301.05280` (article, 20 pages, 2 passes)

- First failed page: **18**. First gate counts on that page: **123
  `glyph_position`, 2 `text`, 1 `raster`**. The document target fails on pages
  18-20 only; page 18 has 1,490 reference tokens vs 1,492 candidate tokens and
  first canonical content difference at byte **4,607**. Pages 19 and 20 have
  1,603/1,609 tokens at byte 809 and 607/607 tokens at byte 104.
- First gate detail: glyph `B` origin x **129.15782165527344 bp** (reference)
  vs **133.49755859375 bp** (candidate), displacement **+4.3397369384765625 bp**
  with y displacement 0. The next glyphs `a`, `n`, `g` carry the same +4.3397 bp
  displacement. The 144 dpi raster is `near_passed=true` but exact=false on
  pages 18-20; page 18 changes 12,636 of 2,005,644 pixels (0.63%; 9.78% of the
  foreground union), mean channel error 0.7398.
- Actual retained content-stream evidence at the first target difference:
  - reference: `... -490 (Chen,) -265 (Bang-Y) 82 (en.) -250 (...) ... -280
    (immersions) ...`
  - candidate: `... -490 (Chen,) -628 (Bang-Y) 81 (en.) -568 (...) ...
    -572 (and) -572 (L) 50 (agr) 50 (angian) -572 (immer-) ... (sions) ...`
  The reference keeps `Bang-Yen.` and `immersions.` on the line; the candidate
  uses different TJ adjustments and hyphenates `immersions` as `immer-` +
  `sions`, with the following bibliography line shifted. This is the first
  observed divergence, not a proven root. It is retained as a gate/target
  failure; `near_passed` does not make it a pass.
- Source context: the bibliography entry `Chen, Bang-Yen. "Complex extensors,
  warped products and Lagrangian immersions." Soochow J. Math. 26 (2000), no.
  1, 1-17. MR1755131`. The page 18-20 diff PNGs and object snapshots are
  retained under `cases/arxiv-2301.05280/diff/`.
- Every-pass auxiliary files are equal on both passes. There is no font
  divergence reported. No claim is made that this shares the 14140 hpack, 13962
  stage-4, 14508 TJ-grouping or font6 root; it is its own measured case.

## No verdict: `2301.08149` (article, 21 pages, 2 passes)

- Candidate PDF is valid (21 pages, 3,869,187 B, SHA-256
  `c0850020e5d09f069f51922cc72a99e0082b20afd33b5e53cfeee885e59218b8`);
  engine exit 0; zero candidate TeX error lines. All 2 locked passes completed
  with **exact auxiliary bytes/presence** (including the source-owned
  `polynomials.bbl` 6,341 B installed after each pass).
- The unchanged public comparer raised
  **`ValueError: PDF form calls exceed inspection budget`** before producing any
  gate or target verdict. This is a public comparer resource guard, not an
  engine result. No budget was raised and no comparison was rerun.
- One cheap read-only diagnostic over the retained PDFs only (no engine or
  comparison rerun) found that the unchanged 500,000-instruction form-call
  guard is reached independently on **both** the reference PDF (3,854,505 B)
  and the candidate PDF, first on page **2**, then pages 9, 13 and 15. The
  document therefore cannot be given a gate/target verdict under the unchanged
  public budget. The diagnostic file is
  `diag/read-only-diag.txt` in the raw cache; its runner is
  `diag/read_only_diag.py`.
- This case is counted as **no verdict**, never as a pass and never as a native
  engine failure. Its 21 pages are included in emitted pages but not in pages
  with a gate/target verdict.

## Every-pass auxiliary evidence

| counter | actual |
|---|---:|
| cases with auxiliary measured | **13 / 13** |
| locked reference passes covered | **30 / 30** |
| exact suffix/file-name presence by pass | **30 / 30** |
| every-pass SHA-256 maps equal | **30 / 30** |
| final auxiliary bytes equal | **13 / 13 cases** |
| candidate auxiliary files retained | **51** |
| reference auxiliary files retained | **51** |
| suffix-presence entries checked | **330 / 330** |
| pass-level external byte installs retained | **7 / 7** |
| candidate external-tool runs | **0** |
| locked reference external-tool runs | **0** |
| source-owned `.bbl` cases | **3** |

- All 30 pass snapshots match in file name, all 11 suffix-presence flags and
  SHA-256. No pass had an extra or missing auxiliary suffix/file. Both
  `2301.05280` and `2301.08149` have every-pass auxiliary equality; their
  differences or no-verdict are in PDF structure/target/raster or the public
  comparer budget, not packaging.
- The 7 external installs are the pinned source-owned `.bbl` bytes:
  `2301.06224` 9,777 B on passes 1-2; `2301.08149` 6,341 B on passes 1-2;
  `2302.02378` 213 B on passes 1-3. No external tool output was generated
  here and no candidate tool was run.
- Candidate auxiliary/external/PDF bytes are retained under the new raw cache;
  the reference intake remains external to it and is covered by its own
  827-entry manifest.

## Immutability and source proof

- All 13 pinned archives, source trees, retained prepared trees, reference
  PDFs, every-pass reference auxiliary files, external outputs, external
  command logs and reference engine logs were rehashed before and after each
  case. All 13 report `source_unchanged = true`,
  `prepared_unchanged = true` and `reference_unchanged = true`; all 13 report
  `engine_unchanged = true` and `source_runtime_unchanged = true`.
- All 13 candidate prepared-tree hashes equal their pinned source-tree hashes;
  all reference prepared trees equal the same pinned hashes.
  `compile_fixes = []`, `replacements = []`, `converted_eps = []`,
  `latin_modern_injected = false` in every case.
- The binary and schema-33 format hashes were rechecked before and after every
  case; no source-relevant path changed and no build or format rebuild ran.
  The retained binary and format were not overwritten.
- Reference raw manifest before/after: **827 files, 0 self-entries, 0 missing,
  0 changed**. No reference artifact was overwritten.
- No pre-existing candidate or reference path was seeded from another staging
  path (`staging: []`). Candidate workdirs start source-only; the three
  source-owned `.bbl` inputs (and `2301.08149`'s source-owned `.out`) are the
  only pre-existing auxiliary bytes, and they equal the pristine pinned source
  byte-for-byte.
- Raw candidate evidence is outside git under
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-native-pilot-2026-11-13/`
  (`cases/`, per-pass aux bytes/index, external install bytes, logs, PDFs,
  compare reports, diag, runner outputs). Its manifest `raw-sha256.txt` has
  **403 files**, **0 self-entries**, SHA-256
  `ef944cb7d8f5f6c20a960f813a78069103dec967238242c944d1b56c46ecd5be`.
  `sha256sum -c raw-sha256.txt` passed after the final write; every manifest
  entry exists and the manifest itself is self-excluded. The stage-6 reference
  intake is external to this cache and is covered by its own 827-entry
  manifest.

## Report artifacts

- `docs/trial/CORPUS-STAGE6-NATIVE-PILOT-2026-11-13.md`
- `docs/trial/corpus-stage6-native-pilot-2026-11-13/run-lock.json`
- `docs/trial/corpus-stage6-native-pilot-2026-11-13/results.json`
- `docs/trial/corpus-stage6-native-pilot-2026-11-13/commands.sh`
- `docs/trial/corpus-stage6-native-pilot-2026-11-13/run_native_pilot.py`
- `docs/trial/corpus-stage6-native-pilot-2026-11-13/SHA256SUMS`

`results.json` SHA-256 is recorded in `run-lock.json` as
`89511ef1eb043940cdad08156cd0fa80f95471a8639debe1336d56a304010f7f`.
The committed `SHA256SUMS` covers the report, runner, run lock, results and
commands, and excludes itself. The raw cache manifest excludes itself and is
separate from the committed artifact list.

## Not claimed

- Not an 89-native-pass result, not a 76-native-pass or 65-native-pass result,
  not a 49-native-pass result, not a 100-document milestone, not a
  full-combined-corpus result, and not a pass rate for the existing
  reference-ready documents or the five generated smoke fixtures.
- Not a performance result; campaign wall-times and JSON timings are not speed
  measurements.
- Not TRIP/e-TRIP, not whole-PDF byte identity, and not a general
  hyphenation/kerning, Type1, font-metric, ToUnicode, hyperref-destination,
  form-XObject or compression conclusion. The `2301.05280` difference remains a
  gate/target failure; no root is asserted for it. The `2301.08149` no-verdict
  is caused by the unchanged public comparer's form-call inspection budget on
  both retained PDFs, not by the native engine.
- No gate relaxation, normalization, alias, tolerance, target-key
  substitution, forced compression, source patch, package installation,
  lmodern injection, prepared-variant change, forced break or document edit.
- No engine/harness/Cargo/vendor/format/package/golden/normalizer/script/
  PLAN/MANAGER-NOTES change. No old accepted case was rerun. No reference was
  rerun. No PR, main/master/trial/sibling push, new worktree or independent
  review was created.
- The known 14505 nested-destination/node gap remains **RED and is not
  accepted**; it was not inspected, retried or waived here. The font6
  user-deferred case remains RED only in its established old scope and is
  **not a blanket waiver** for any new case. No new case was excused by either
  known gap.

## Hand-off

Branch: `t3/stage6-native-pilot`, started at
`d2087711906611a74bd4dac3e9044145ca66c306` (docs-only stage-6 intake merge);
the report and disjoint run-lock/results/commands/runner/SHA256SUMS are
committed and pushed to the own feature branch only. Author:
`Philip Howard <161447541+philip-how@users.noreply.github.com>`.
Completion wakes the manager; no polling, review launch or manager wake was
used. The first triage targets are the `2301.05280` page-18 line-break/kerning
difference and the `2301.08149` comparer form-call budget no-verdict; neither is
claimed to share another case's root.
