# Stage-7 arXiv native differential pilot (2026-11-13)

Status: **bounded native differential pilot complete for the 19 NEW stage-7
arXiv reference-ready documents.** All 19 were attempted; **18 produced valid
candidate PDFs with engine exit 0 and zero candidate TeX error lines**, and
**17/19 pass the unchanged strict PDF gate, normalized target and every-pass
auxiliary check**. One case (`2401.02010`) is a genuine gate+target difference
with every locked auxiliary pass equal. One case (`2401.01700`) is a native
candidate failure: the engine exited 1 during pass 1 after 46 TeX error lines
and no candidate PDF was written, so it has no gate/target verdict. There was
**no public-comparer NOVERDICT**, no form-budget refusal, no timeout, no
comparison panic and no candidate external-tool run.

This is a measurement pilot for this new batch only. It is **not** a
100-document engine-acceptance result, not a 108-native-pass count, not a
89-native-pass or 76/65/49-native-pass result, not a full-combined-corpus run
and not a performance measurement. The 108 distinct reference-ready count is a
reference-intake count only; the existing 89 were not rerun.

Actual UTC at the first recorded pilot command: **`2026-11-13T21:35:20Z`**
(Friday; outside the blocked paid windows). Preflight-only was written at
`21:35:42Z`; the one-time validation case ran `21:35:21Z`-`21:35:24Z`; the
remaining serial campaign ran `21:35:42Z`-`21:40:39Z`. Total case wall-clock
was **299.004 s** (4 min 59 s) including the validation case. The report,
diagnostic and final manifest were completed around `21:46Z`. The manager hard
stop remains `2026-11-16T00:55:00Z` (scheduled task
`75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound to manager thread
`c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`). Campaign wall-times are not
performance claims.

No engine, harness, Cargo, vendor, format, package, pinned source, golden,
normalizer, script, PLAN, MANAGER-NOTES or prior-lock file was changed. No Rust
build or format rebuild was run. No old stage-1/2/3/4/5/6 or original-eight
case was rerun, and no stage-7 reference case was recompiled. The retained
binary and format were not overwritten.

## Actual result

| scope | actual |
|---|---:|
| stage-7 intake selected IDs | **30** |
| stage-7 reference-ready documents selected for this pilot | **19** |
| native engine runs | **19** |
| engine exits 0 | **18** |
| engine exits nonzero | **1** |
| candidate PDFs valid (PyMuPDF + pikepdf, page count) | **18** |
| PDFs with a gate/target verdict | **18** |
| gate PDF pass | **17** |
| target pass | **17** |
| every-pass auxiliary pass | **18 / 19 cases** |
| gate + target + auxiliary pass | **17** |
| genuine gate+target difference | **1** (`2401.02010`) |
| native candidate failure (exit 1, no PDF) | **1** (`2401.01700`) |
| public-comparer NOVERDICT / form-budget refusal | **0** |
| comparison error | **0** |
| candidate timeouts | **0** |
| candidate final-log TeX error lines | **46**, all in `2401.01700`; **0** in the other 18 |
| byte-identical PDFs | **0 / 18 compared** (informational only) |
| not run | **0 cases** |
| pages locked / candidate pages emitted | **510 / 482** |
| pages with a gate/target verdict | **482** |
| reference passes locked / candidate passes completed with aux | **47 / 45** |
| reference external-tool runs | **1** (BibTeX for `2401.01129`) |
| candidate external-tool runs | **0** |
| pinned source-owned `.bbl` cases | **3** |
| pass-level source-owned `.bbl` installs | **7 / 7** |
| generated BibTeX `.bbl` installs | **3** (same 4,481 B after passes 1-3) |

The actual full-pass count for this batch is **17/19**. It is not a pass rate
for the existing 89 reference-ready documents, the 108 reference-ready count or
the five generated smoke fixtures. The 30 intake-selected IDs and the 11
intake-unavailable IDs are intake counters, not native pilot cases; only the 19
reference-ready documents were run. Both non-passing cases are retained; no
failed case was retried to seek a better result and no successful case was
substituted.

## Runtime, harness, format and source provenance

- Retained reviewed runtime:
  `/home/philip/.cache/latex-rs-build-tmp/bibline-05280-target/debug/lrs-vm`,
  **64,310,136 bytes**, SHA-256
  `caf5fe6ebd66891fe0de71a672398229078f3b416b451bcdab121162cf1146a9`.
- Genuine retained schema-33 format:
  `/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt`,
  **11,326,528 bytes**, SHA-256
  `a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224`,
  header `LRSFMT01`, schema **33**.
- Tested engine source: `520826cf4a3eb9a7ce492254ced3c2ae426aef4e`; engine
  merge: `5b8d6b4ca1b30d4506222410cf4e9c63fe5732d7`. For every case the
  driver rechecked that
  `git diff <tested_source,engine_merge>..HEAD --
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock`
  is empty. Pilot start head:
  `56f94514acc9401f4c809f9f01694612b6ff100f` (docs-only stage-7 intake merge).
- Reviewed harness: `b88bcaf3071916135ff849d2189cc0bc80fa8807`. For every
  case `git diff b88bcaf..HEAD -- bench/texbench/texbench
  bench/texbench/tests` was empty. Pinned public harness file hashes:
  `compare.py` `acb34d71123711e1a3b8a322ffcef1ee4a5d65b10a7a104dc9cd77ee7f8f549e`,
  `build.py` `96a1e425169809ab6ea81f61b60bc4af0ef395c0e9d3d6ffd69c40dd02d7a9c3`,
  `prepare.py` `e039bd676a0cbf7c89436f1ff6b6ce4b92ec91f90778768a8ee88f70e3dbafcd`,
  `corpus.py` `b6afc3386a3bc93ed46693795053d934d521204f4ad11b507b8f3e1230976aa9`.
  The public `prepare(variant="unmodified")`, `build` and `compare_pdfs` APIs
  were used unchanged. The Python suite was not rerun in this pilot.
- Immutable stage-7 reference intake:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage7-arxiv-2026-11-13/`.
  Committed intake `source-lock.json` SHA-256
  `59ef57a1a57ca80e28fe8eee6e829804114266eaa9fd3d2705fea590413b227c`;
  `reference-results.json` SHA-256
  `dd0e0663166e4c26c4eda836be377b345b58abade22c6a1be4d19e5b962bded1`;
  `commands.sh` SHA-256
  `832e3b5c977fcb0104509a1f6948484b11b86f1cdf7dcd09ab39d3f6f9ac4273`;
  `reference_inventory.py` SHA-256
  `81682cde356883888a80dcba38274746450c408514e6793504806238f7c16f77`;
  `new-catalogue-metadata.json` SHA-256
  `f4c9b81a1751ef06d27b99d9db40da82ee23dd5491ae8cd1ec86e4116cd5d1b9`.
  Raw manifest `logs/raw-sha256.txt` SHA-256
  `ace2f5a2d2b38c0881465637abeeda0ab881375cb9b3b469cafbba7da97f49ac`
  (**610 files**, 0 self-entries), `sha256sum -c` passed before and after the
  campaign.
- Reference protocol remains pdfTeX `3.141592653-2.6-1.40.29` (TeX Live
  2026), `-no-shell-escape -interaction=nonstopmode -halt-on-error
  -file-line-error -recorder -synctex=1`, locked 2-4 passes,
  `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
  `LC_ALL=C`, `openin_any=p`, `openout_any=p`, `TMPDIR=/var/tmp`; no
  reference was rerun. The reference ran **one** external tool: BibTeX for
  `2401.01129`.
- Candidate command:
  `lrs-vm -fmt=<retained lfmt> -no-shell-escape -interaction=nonstopmode
  {main}`; serial, 120 s per engine pass, explicit no-shell-escape,
  unmodified variant, no lmodern injection, no source edit, no stub, no forced
  break, no compression override, no class/prepared-variant change. Every
  per-pass argv, working directory, log, start/finish UTC, duration and exit
  code is retained in `cases/<id>/case.json`.

## Scope verification

- The stage-7 lock contains exactly **30 unique IDs: 19 reference-ready and 11
  reference-unavailable**. All 30 had `native_status = not_run` before this
  pilot. Only the 19 ready documents were run; no unavailable document was
  treated as a candidate failure.
- The intake counts are unchanged: 30 selected, 29 archives pinned, 27 source
  trees, 3 declared pdfLaTeX, 0 declared XeLaTeX/LuaLaTeX, 26 reference
  compiles attempted, 19 reference-ready, 11 unavailable, 0
  excluded-not-pdflatex, 0 limit-skipped. The 19 ready cases lock **47
  reference passes, 510 pages, exactly 1 reference external-tool invocation and
  3 legitimate source-owned `.bbl` cases**.
- All 30 IDs are new/deduplicated against stage-1 pinned 23, stage-2 pinned
  20, stage-3 pinned 20, stage-4 pinned 20, stage-5 pinned 20, stage-6 pinned
  30, class-breadth 8 and the original eight arXiv IDs: source-attempt overlap
  is empty in every set. The 10 intentional metadata-only overlaps with stage
  6 are metadata inventory, not prior source attempts; they are not recounted
  as new reference-ready documents here.
- The 11 unavailable documents are source/package/intake limitations reported
  with their first actual reason and are **not** native failures. They were not
  fetched again, compiled, patched or substituted for a runnable candidate:
  2 `source_is_pdf_only_not_tex`, 1 `main_input_not_unique`, 1
  `source_unavailable_official_src_http_404`, 6 `missing_package`
  (`dsfont.sty`, `bbm.sty`, `mathabx.sty`), and 1 `source_compile_error`.
- Existing real reference-ready documents before this batch are **89**; this
  batch contributes 19 distinct reference-ready documents, for **108 distinct
  reference-ready**. That is a reference count only. This pilot measured 19
  native cases, not 89 or 108 native passes. The five generated smoke fixtures
  remain separate. The 100-document reference-ready count is **not**
  100-document engine acceptance.

## Method

- Report-local driver:
  `docs/trial/corpus-stage7-native-pilot-2026-11-13/run_native_pilot.py`,
  adapted from the stage-6 native-pilot driver to the **actual stage-7 lock and
  results schema**. It verifies the lock and results field-by-field rather than
  copying prior claims: 30 IDs, 19/11 status split, 0 excluded, 47 passes, 510
  pages, exactly 1 reference external BibTeX invocation, 3 source-owned `.bbl`
  cases, the exact pass schedule, all 11-suffix presence maps, pristine
  preparation and all reference artifact hashes. Every case is then prepared
  again from the pinned source with the unchanged public prepare API.
- Every case starts from a **fresh source-only workdir**: the pinned source
  tree is prepared again and its hash must equal the pinned source hash. No
  reference work directory, final reference auxiliary file or output PDF is
  copied in. The pre-pass-1 auxiliary names and bytes must equal the pristine
  pinned source exactly; all 19 cases report
  `prepass1_names_equal_pristine_source=true` and
  `prepass1_bytes_equal_pristine_source=true`. No case had a seeded output PDF.
  The only pre-existing auxiliary bytes are the three pinned source-owned
  `.bbl` inputs: `2302.04674` (`TEquation.bbl`, 10,162 B), `2302.07641`
  (`main.bbl`, 9,376 B) and `2401.00937` (`precorn.bbl`, 5,755 B).
- Candidate pass count is forced to the exact locked reference schedule. The
  retained reference external bytes are installed **after the same associated
  pass and before that pass's auxiliary snapshot**, exactly as the public build
  protocol records. The source-owned `.bbl` bytes account for **7 pass-level
  installs across 3 cases** (3 + 2 + 2). For `2401.01129`, the reference ran
  BibTeX `arXiv_version` after pass 1; the generated 4,481 B
  `arXiv_version.bbl` was **not present in the pristine source**, was **not
  present before the pass-1 engine run**, and was first installed after pass 1
  before the pass-1 snapshot. The same locked bytes were re-installed after
  passes 2 and 3 because the reference's external-output map carries the file
  forward; the candidate ran **zero** external tools.
- Every completed pass's auxiliary bytes are retained for both sides under
  `cases/<id>/aux/{candidate,reference}/pass-N/`, with per-pass SHA-256 maps and
  exact file-name/suffix presence for all 11 suffixes. Final auxiliary bytes
  are compared directly; final convergence alone is never accepted as
  sufficient. Both PDFs' exact bytes are retained under `cases/<id>/pdf/`.
  For the failed `2401.01700`, the driver's `aux-index.json` has 0 candidate
  passes; a separate read-only completion copies the two locked reference
  passes' aux bytes from the immutable intake and the candidate's observed
  post-failure pass-1 aux bytes into `aux-index-failed.json`. That failed pass
  is **not** counted as a completed or comparison pass.
- PDF validity, engine exit status, TeX error lines, page count, gate, target,
  every-pass auxiliary state and comparison errors are recorded separately. A
  nonzero engine exit or invalid/missing PDF is a failure, never a pass. A
  candidate log containing actual TeX error lines is also a failure. No
  comparison error or timeout occurred.
- No comparer budget, depth, key, alias, tolerance or compression exemption
  was changed. The public comparer's 144 dpi raster, 0.001 bp position
  tolerance, 500,000-node/instruction form-call guard, media boxes, font
  outlines, links, annotations, paths, images, outlines, document metadata
  and target checks are unchanged. `byte_equal` is informational only; no
  compression 0 was forced and no whole-PDF identity is claimed.
  `near_passed` is recorded but is **not** a pass.
- The first ready case run was the cheapest validation case `2302.07105`
  (2 passes, 5 pages). It is counted once in all totals and was not repeated.
  There was no second full batch. The remaining 18 cases ran serially, smallest
  first, largest last.

## Per-case result

`ext` is the retained external bibliography. `gate` is the strict PDF gate
alone; `target` is the normalized content-stream target; `aux` is the
every-pass auxiliary check. `passed` requires all three. `--` means no
gate/target verdict because the engine did not produce a PDF.

| id (arXiv) | class | pages | passes | ext | gate | target | aux | status |
|---|---|---:|---:|---|---|---|---|---|
| `2302.07105` | article | 5 | 2 | none | pass | pass | pass | **passed** |
| `2302.14852` | amsart | 10 | 2 | none | pass | pass | pass | **passed** |
| `2401.00720` | amsart | 11 | 2 | none | pass | pass | pass | **passed** |
| `2302.07641` | article | 12 | 2 | source `.bbl` | pass | pass | pass | **passed** |
| `2302.06585` | article | 14 | 2 | none | pass | pass | pass | **passed** |
| `2401.01034` | article | 15 | 3 | none | pass | pass | pass | **passed** |
| `2401.00946` | amsart | 17 | 3 | none | pass | pass | pass | **passed** |
| `2302.08786` | article | 21 | 2 | none | pass | pass | pass | **passed** |
| `2401.01153` | amsart | 21 | 3 | none | pass | pass | pass | **passed** |
| `2302.04674` | elsarticle | 22 | 3 | source `.bbl` | pass | pass | pass | **passed** |
| `2401.01129` | amsart | 22 | 3 | BibTeX generated | pass | pass | pass | **passed** |
| `2401.00709` | article | 25 | 2 | none | pass | pass | pass | **passed** |
| `2401.02010` | amsart | 27 | 3 | none | fail | fail | pass | **different** |
| `2401.00937` | amsart | 28 | 2 | source `.bbl` | pass | pass | pass | **passed** |
| `2401.01700` | article | 28 | 2 | none | -- | -- | fail | **candidate_error** |
| `2401.01535` | amsart | 44 | 3 | none | pass | pass | pass | **passed** |
| `2401.01338` | amsart | 45 | 3 | none | pass | pass | pass | **passed** |
| `2401.02060` | amsart | 53 | 3 | none | pass | pass | pass | **passed** |
| `2401.02003` | amsart | 90 | 2 | none | pass | pass | pass | **passed** |

All 18 emitted candidate PDFs have the same page count as their reference, all
18 validity checks pass, and their candidate final-log TeX error/`file:line`/
fatal line counts are zero. Candidate PDF SHA-256 values and byte sizes are in
`results.json`; `byte_equal` is false in every compared case and remains
informational only.

## Difference: `2401.02010` (amsart, 27 pages, 3 passes)

- Valid candidate PDF: **390,136 B**, SHA-256
  `119e9c94a5e402129913763ecf2085c88f5cf9e582b9d2598a8edadda77e826d`;
  engine exit 0; zero candidate TeX error lines; all 3 locked passes completed
  with **exact auxiliary bytes/presence**. `near_passed=true`; it is **not** a
  pass.
- First failed gate page: **3**. Gate counts: **1 `fonts`** difference. The
  only reported font difference is `CMEX10` (Type1, `.pfa`) outline
  fingerprint: reference
  `outlines:34194a156288eef3321f8175db1669eda471f5d0fb65625b29514df827f576b2`,
  candidate
  `outlines:a488ce917bad1b754f251bdec3436d1868a43e5bb35caad357e42449fb3a4d67`.
  The same font-name/type set is otherwise present. Font differences are
  reported on every page; glyph/text/path/raster differences also occur on
  pages 4, 7, 10, 12, 18, 19, 21, 22 and 23.
- First failed target page: **4**; **3,507** reference tokens vs **3,527**
  candidate tokens, first canonical difference at byte **15,065**. One cheap
  read-only diagnostic over the retained PDFs (no engine or comparison rerun)
  found the first actual content-stream instruction:
  - reference: `... /F96 11.9552 Tf 58.13 -21.513 Td [ (V) ] TJ ...`
  - candidate: `... /F96 11.9552 Tf 58.927 -21.513 Td [ (V) ] TJ ...`
  The first scalar is the `Td` x-coordinate: **58.13 bp** (reference) vs
  **58.927 bp** (candidate), displacement **+0.797 bp**; the y-coordinate is
  identical.
- Target-different pages: **4, 7, 10, 12, 18, 19, 21, 22, 23**. The complete
  comparer output, page PNGs, overlay/difference images and object snapshots
  are retained under `cases/arxiv-2401.02010/diff/`. No root cause is asserted.
  This is a new batch case; it is not claimed to share the `14505` nested
  destination, `08149` form-budget, `14140`/`14508` hpack/TJ or font-6
  histories.

## Failure: `2401.01700` (article, 28 reference pages, 2 passes)

- The reference is ready: 28 pages, 2 passes, 0 external tools, 1 recorded
  warning. The candidate engine **exited 1 during pass 1**; no candidate PDF was
  written, so `pdf_valid=false`, `candidate_pages=null`, and there is no
  gate/target verdict. This is a **native candidate failure**, not a reference
  failure and not a public-comparer NOVERDICT.
- The candidate log has **46** TeX error lines. The first actual error is
  `! Undefined control sequence.` in the `\middle` construct inside
  `\left\langle{\vec n}\middle\vert...` at source line **772** (log line 180);
  the same error repeats at lines 780, 789, 801, 806, 828, 835 and 866. The
  final fatal line is:
  `lrs-vm: CharString stack has 10 entries, command 4 needs 1`
  after the document reached page 28. The engine exit is **1**; no output PDF
  exists.
- The candidate's observed post-failure pass-1 `main.aux` (11,492 B, SHA-256
  `52d9393b803688ce6a9375eb1ad1d0259362d841a0659cf72dd404b753a4506c`) and
  `main.out` (9,410 B, SHA-256
  `434dac714e5c09fa6a1dadb3fc74d6d6b52faced6c22d357050ea4af097a203b`) are
  **byte-identical to the reference pass-1 files**. That is retained as
  evidence that typesetting progressed through the auxiliary state before the
  fatal PDF write, but it is **not** a completed pass and does **not** make the
  case a pass. The failed pass has no gate/target or auxiliary verdict.
- No source edit, package install, engine rebuild, retry or reduced repro was
  performed; the failure is retained as-is. The first actual error and fatal
  line are separately recorded in `case.json`, the engine log and the read-only
  diagnostic.

## Every-pass auxiliary evidence

| counter | actual |
|---|---:|
| cases with a completed auxiliary comparison | **18 / 19** |
| locked reference passes covered | **47 / 47** |
| candidate passes completed with an aux snapshot | **45 / 47** |
| exact file-name / 11-suffix presence by completed pass | **45 / 45** |
| every-pass SHA-256 maps equal | **45 / 45** |
| final auxiliary bytes equal | **18 / 18 compared cases** |
| candidate auxiliary files retained in the main index | **83** |
| reference auxiliary files retained in the main index | **83** |
| reference auxiliary files across all 47 locked passes | **87** (83 + 4 for `2401.01700`) |
| suffix-presence entries checked for completed passes | **495 / 495** |
| reference suffix-presence entries retained | **517 / 517** (`47 × 11`) |
| pass-level external byte installs retained | **10 / 10** |
| candidate external-tool runs | **0** |
| locked reference external-tool runs | **1** |
| source-owned `.bbl` cases | **3** |
| generated BibTeX `.bbl` cases | **1** |

- All 45 completed pass snapshots match in file name, all 11 suffix-presence
  flags and SHA-256. No completed pass had an extra or missing auxiliary
  suffix/file. The `2401.02010` gate/target difference is in PDF
  structure/fonts/target, not auxiliary packaging. The `2401.01700` failure has
  no completed candidate pass; its two locked reference passes (4 files) and
  its observed failed pass-1 candidate files (2 files) are retained separately
  and are not counted as completed passes.
- The 10 external installs are: the three pinned source-owned `.bbl` bytes
  (`2302.04674` 10,162 B on passes 1-3; `2302.07641` 9,376 B on passes 1-2;
  `2401.00937` 5,755 B on passes 1-2 = 7 installs), plus the generated
  `arXiv_version.bbl` 4,481 B on passes 1-3 for `2401.01129` = 3 installs.
  The generated file's first install is after reference pass 1, never before
  the pass-1 engine run. The candidate ran no external tool.
- Candidate auxiliary/external/PDF bytes are retained under the new raw cache;
  the reference intake remains external to it and is covered by its own
  610-entry manifest.

## Immutability and source proof

- All 19 pinned archives, source trees, retained prepared trees, reference
  PDFs, every-pass reference auxiliary files, external outputs, external
  command logs and reference engine logs were rehashed before and after each
  case. All 19 report `source_unchanged = true`,
  `prepared_unchanged = true` and `reference_unchanged = true`; all 19 report
  `engine_unchanged = true` and `source_runtime_unchanged = true`.
- All 19 candidate prepared-tree hashes equal their pinned source-tree hashes;
  all reference prepared trees equal the same pinned hashes.
  `compile_fixes = []`, `replacements = []`, `converted_eps = []`,
  `latin_modern_injected = false` in every case.
- The binary and schema-33 format hashes were rechecked before and after every
  case; no source-relevant path changed and no build or format rebuild ran.
  The retained binary and format were not overwritten.
- Reference raw manifest before/after: **610 files, 0 self-entries, 0 missing,
  0 changed**, SHA-256 `ace2f5a2...`. No reference artifact was overwritten.
- No pre-existing candidate or reference path was seeded from another staging
  path (`staging: []`). Candidate workdirs start source-only; the three
  source-owned `.bbl` inputs are the only pre-existing auxiliary bytes, and
  they equal the pristine pinned source byte-for-byte.
- Raw candidate evidence is outside git under
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage7-native-pilot-2026-11-13/`
  (`cases/`, per-pass aux bytes/index, external install bytes, logs, PDFs,
  compare reports, the failed-case evidence, diag and runner outputs). The
  driver's automatic post-run manifest had **607 files**; after the single
  read-only diagnostic and the failed-case evidence completion, the final
  self-excluded manifest has **617 files**, 0 self-entries, SHA-256
  `9c62c9411324f9e5d38c5cd12dc70b0d05a9920362bf232a7f42c5ff55a8b97a`.
  `sha256sum -c raw-sha256.txt` passed after the final write; every manifest
  entry exists and the manifest itself is self-excluded. The committed
  `results.json` and `run-lock.json` are unchanged by those evidence-only
  additions.

## Report artifacts

- `docs/trial/CORPUS-STAGE7-NATIVE-PILOT-2026-11-13.md`
- `docs/trial/corpus-stage7-native-pilot-2026-11-13/run_native_pilot.py`
  SHA-256 `c845b3653de0ff5dfe7bb5b4049f787a1fcd75112d1843812b45861ada0741d2`
- `docs/trial/corpus-stage7-native-pilot-2026-11-13/run-lock.json`
  SHA-256 `3533bb2158608863aa229039b1abf6626dd57823ea643f4146cdc8efd31f2017`
- `docs/trial/corpus-stage7-native-pilot-2026-11-13/results.json`
  SHA-256 `297b7ae87402799a7ebdfb999653633743007b6e4ffc4d3c7e46a022d1fa43a2`
- `docs/trial/corpus-stage7-native-pilot-2026-11-13/commands.sh`
  SHA-256 `a90b9bb7198a076bc31d18c646f7f06dfb22e85fa26403c7188af79947b1bb25`
- `docs/trial/corpus-stage7-native-pilot-2026-11-13/SHA256SUMS`

`run-lock.json` records `results_sha256 =
297b7ae87402799a7ebdfb999653633743007b6e4ffc4d3c7e46a022d1fa43a2`.
The committed `SHA256SUMS` covers the report, runner, run lock, results and
commands, and excludes itself. The raw cache manifest excludes itself and is
separate from the committed artifact list.

## Not claimed

- Not 100-document engine acceptance, not 108 native passes, not an
  89-native-pass result, not a 76/65/49-native-pass result, not a
  full-combined-corpus result, and not a pass rate for the existing
  reference-ready documents or the five generated smoke fixtures.
- Not a performance result; campaign wall-times and JSON timings are not speed
  measurements.
- Not TRIP/e-TRIP, not whole-PDF byte identity, and not a general
  hyphenation/kerning, Type1, font-metric, ToUnicode, hyperref-destination,
  form-XObject or compression conclusion. The `2401.02010` difference remains a
  gate/target failure; no root is asserted for it. The `2401.01700` case
  remains a native candidate failure with no gate/target verdict; it is not a
  public-comparer budget refusal.
- No gate relaxation, normalization, alias, tolerance, target-key
  substitution, forced compression, source patch, package installation,
  lmodern injection, prepared-variant change, forced break or document edit.
- No engine/harness/Cargo/vendor/format/package/golden/normalizer/script/
  PLAN/MANAGER-NOTES change. No old accepted case was rerun. No reference was
  rerun. No PR, main/master/trial/sibling push, new worktree or independent
  review was created.
- The known `14505` nested-destination/node gap remains **RED and is not
  accepted**; it was not inspected, retried or waived here. `08149` retains its
  public inspection-budget **NOVERDICT**; it was not reinterpreted. The font-6
  user-deferred case remains RED only in its established old scope and is
  **not a blanket waiver** for any new case. No new case was excused by any of
  these known gaps.

## Hand-off

Branch: `t3/stage7-native-pilot`, started at
`56f94514acc9401f4c809f9f01694612b6ff100f` (docs-only stage-7 intake merge);
the report and disjoint run-lock/results/commands/runner/SHA256SUMS are
committed and pushed to the own feature branch only. Author:
`Philip Howard <161447541+philip-how@users.noreply.github.com>`. Completion
wakes the manager; no polling, review launch or manager wake was used. The
first triage targets are the `2401.02010` page-3 CMEX10 outline/page-4
`Td` x-coordinate difference and the `2401.01700` `\middle`/CharString
candidate failure; neither is claimed to share another case's root.
