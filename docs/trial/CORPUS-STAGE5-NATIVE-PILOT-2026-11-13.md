# Stage-5 arXiv native differential pilot (2026-11-13)

Status: **bounded native differential pilot complete for the 11 NEW stage-5
arXiv reference-ready documents.** All 11 cases were attempted; all 11
produced valid candidate PDFs with engine exit 0, zero candidate TeX error
lines and a gate/target verdict. **7/11 pass the strict PDF gate, normalized
target and every-pass auxiliary check; 4/11 are genuine gate differences
(10/11 also pass the normalized target).** Every one of the 4 differences has
all 33 locked auxiliary pass snapshots equal. No case was a native engine
failure, invalid PDF, timeout, comparison error or no-verdict case.

Actual UTC at session start: `2026-11-13T15:27:49Z` (Friday, paid window
open). Clean preflight: `15:34:21Z`. Serial campaign: `15:34:33Z`-`15:44:10Z`
(9m37s). Report and checksums completed inside the bounded 25-35 minute
window. Campaign wall-times are not performance claims.

This is a measurement pilot for this new batch only. It is not a fix, a
76-native-pass result, a 65-native-pass result, a 100-document claim, a
full-combined-corpus result or a performance measurement. No engine, harness,
Cargo, vendor, format, package, pinned source, golden, normalizer, script,
PLAN or MANAGER-NOTES file was changed. No build or format rebuild was run.
No old stage-1/2/3/4 or original-eight case was rerun. The active hpack branch
was not used, inspected or polled.

## Actual result

| scope | actual |
|---|---:|
| stage-5 reference-ready documents selected | **11** |
| native engine runs | **11** |
| engine exits 0 | **11** |
| engine exits nonzero | **0** |
| candidate PDFs valid (PyMuPDF + pikepdf, page count) | **11** |
| PDFs with a gate/target verdict | **11** |
| gate PDF pass | **7** |
| target pass | **10** |
| every-pass auxiliary pass | **11 / 11 cases (33 / 33 passes)** |
| gate + target + auxiliary pass | **7** |
| genuine gate difference | **4** |
| genuine target difference | **1** |
| native engine failure | **0** |
| comparison error / no verdict | **0** |
| candidate timeouts | **0** |
| candidate final-log TeX error lines | **0** |
| byte-identical PDFs | **0 / 11 compared** (informational only) |
| not run | **0 cases** |
| pages locked / candidate pages emitted | **302 / 302** |
| pages with a gate/target verdict | **302** |
| reference passes locked / candidate passes completed with aux | **33 / 33** |
| locked reference BibTeX outputs installed at pass 1 | **5** |
| reference source-owned `.bbl` cases retained | **4** |
| candidate external-tool runs | **0** |
| pass-level external byte installs | **28 / 28** |

The actual pass count for this batch is **7/11**, not a pass rate for the
existing 65 reference-ready documents, the 76 distinct reference-ready union or
a 100-document milestone. All four differences are retained; no successful
case was selected in place of a failure, and no failed case was re-run to seek
a better result.

## Runtime, format and source provenance

- Retained reviewed runtime:
  `/home/philip/.t3/worktrees/latex-rs/t3-c82afa97/target/debug/lrs-vm`,
  **63,820,968 bytes**, SHA-256
  `252ce05c60fc3282d89b688229bf8a39befb39de2868baf59f9993ad7affab18`.
- Genuine retained schema-33 format:
  `/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt`,
  **11,326,404 bytes**, SHA-256
  `c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96`,
  header `LRSFMT01`, schema **33**.
- Current merged engine source: `8aff6133eb5186dfda5a076e78a3fd5fdb409ea1`;
  engine merge: `4ed967997d80a23fb87e2d0b69c68b219910e581`; runtime ancestry:
  `b7a3036f4a06ff27e76ebdb419053cf433fc3f6a`. Pilot start head and tested
  trial tree: `7d0dfb64def0c21561291cc958f6f6fc67b08fae` (the stage-5 intake
  merge on `fa2028d`). For every case the driver rechecked that
  `git diff <tested_source,engine_merge>..HEAD --
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock` is
  empty and that both retained hashes are unchanged. No binary or format was
  rebuilt or overwritten.
- Immutable reference intake:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13/`.
  `source-lock.json` SHA-256
  `82b11fbf6d5908bff81da28215b89e3631619d0613c29d74334ea403a0719ae2`;
  `reference-results.json` SHA-256
  `6591336a217442f36480609c9751296add962170fe30f8dda0a9834e84346bb6`;
  `commands.sh` SHA-256
  `fd4db3d0bae3c97e06e17225e67dc914a44a5ea4c27c87f94757f4163c88366b`;
  `reference_inventory.py` SHA-256
  `0ecb5317c8c4a9b00fc69c8052735179da656edb25ea15f06a361dd52c2fa3d2`;
  raw manifest `logs/raw-sha256.txt` SHA-256
  `bd18bd90eeabfe5ebde44a797470dd4221bde0985d2bb359103a75eb6f4e782e`
  (**1,576 files**, 0 self-entries), `sha256sum -c` passed before and after the
  campaign.
- Reference protocol remains pdfTeX `3.141592653-2.6-1.40.29` (TeX Live
  2026), `-no-shell-escape -interaction=nonstopmode -halt-on-error
  -file-line-error -recorder -synctex=1`, locked 2-4 passes,
  `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
  `LC_ALL=C`, `openin_any=p`, `openout_any=p`, `TMPDIR=/var/tmp`; no
  reference was rerun.
- Candidate command:
  `lrs-vm -fmt=<retained lfmt> -no-shell-escape -interaction=nonstopmode
  {main}`; serial, 120 s per engine pass, explicit no-shell-escape,
  unmodified variant, no lmodern injection, no source edit, no stub, no
  forced break, no compression forcing. The argv is the public
  `resolve_candidate("vm")` launch profile with the retained debug-binary
  path substituted (`-no-shell-escape`, `-fmt`, `-interaction=nonstopmode`,
  `{main}`); `-fmt` precedes `-no-shell-escape`, and the engine accepted this
  option order for all 11 cases. Every per-pass candidate argv is retained in
  `cases/<id>/case.json`.
- The manager notes record the one-time paid pause at
  `2026-11-16T00:55:00.000Z`, scheduled task
  `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, checked through the
  T3 tool at session start: `enabled=true`,
  `boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`,
  `nextRunAt=2026-11-16T00:55:00.000Z`. The launch was outside the blocked
  paid windows and before that future pause.

## Scope verification

- The stage-5 lock contains exactly 20 unique IDs: **11 reference-ready, 7
  reference-unavailable, 2 XeLaTeX-declared and excluded**. All 20 had
  `native_status = not_run` before this pilot. Only the 11 ready documents
  were run; no unavailable or excluded document was treated as a candidate
  failure.
- All 20 IDs are new/deduplicated against stage-1 pinned 23, stage-2 pinned
  20, stage-3 pinned 20, stage-4 pinned 20, five-class breadth 8 and the
  original eight arXiv IDs: overlap is empty in every set. The intake's
  metadata-only remainder after this batch is 0, but that is an intake
  accounting statement, not a 100-document milestone.
- Ready totals were checked against the lock, not assumed: **11 cases, 33
  reference passes, 302 pages**, 5 reference BibTeX runs at pass 1, and 4
  legitimate source-owned `.bbl` cases (`2611.14309`, `2611.14493`,
  `2611.14505`, `2611.14508`). The intake recorded 33 reference passes and
  95 auxiliary-file records; this pilot retained 95 candidate and 95
  reference auxiliary files.
- The 7 unavailable documents are source/package/encoding limitations
  reported with their first actual error, not forced through with patches,
  alternative fonts, installed packages or alternate main files:
  - `2611.13327`: `! LaTeX Error: File 'stix.sty' not found.`
    (`missing_package`).
  - `2611.14244`: `Package fontenc Error: Encoding file 't2aenc.def' not
    found.` (`missing_font_encoding`).
  - `2611.14252`: official arXiv `/src` response is a PDF document, not a TeX
    archive (`source_is_pdf_only_not_tex`).
  - `2611.14325`: `! LaTeX Error: File 'IEEEtran.cls' not found.`
    (`missing_class`).
  - `2611.14462`: `! LaTeX Error: File 'bbm.sty' not found.`
    (`missing_package`).
  - `2611.14467`: `! LaTeX Error: File 'bbm.sty' not found.`
    (`missing_package`).
  - `2611.14491`: `! LaTeX Error: File 'IEEEtran.cls' not found.`
    (`missing_class`).
  - `2611.13451` and `2611.13460` were plainly excluded as
    `declared_compiler_xelatex`; no pdfLaTeX fallback was invented.
- Existing distinct reference-ready documents are **65**; this batch raises
  the reference-ready union to **76**. That is not 76 native passes and not a
  claim about the existing 65. The five generated smoke fixtures remain
  separate and are not part of this count.

## Method

- Report-local driver:
  `docs/trial/corpus-stage5-native-pilot-2026-11-13/run_native_pilot.py`.
  It uses the unchanged public `texbench.prepare.prepare`
  (`variant="unmodified"`), `texbench.build.build` and
  `texbench.compare.compare_pdfs` APIs. The stage-5 lock shape was verified
  field-by-field rather than assumed: ready counts, pass details,
  suffix-presence maps, reference external outputs, preparation fields and
  reference logs are all checked against the actual stage-5 JSON.
- Every case starts from a **fresh source-only workdir**: the pinned source
  tree is prepared again and its hash must equal the pinned source hash. No
  reference work directory, final auxiliary file or output PDF is copied in.
  The only pre-pass auxiliary bytes allowed are source-owned files; `14309`
  carries its upstream `acl_latex.bbl` (37,862 B), `14493` its `main.bbl`
  (6,381 B), `14505` its `main.bbl` (37,797 B) and `14508` its `main.bbl`
  (13,668 B). No case had a seeded output PDF.
- Candidate pass count is forced to the exact locked reference schedule. The
  retained reference external bytes are installed after the exact reference
  pass numbers: 28 pass-level installs across 9 cases (5 BibTeX + 4
  legitimate source-owned `.bbl`; `13400` and `14387` have no external file).
  The candidate ran **zero** external tools.
- Every pass's auxiliary bytes are retained for both sides under
  `cases/<id>/aux/{candidate,reference}/pass-N/`, with per-pass SHA-256 maps
  and exact file-name/suffix presence for all 11 suffixes. External install
  bytes are retained separately under `cases/<id>/external/`. Final
  auxiliary bytes are also compared directly; final convergence alone is
  never accepted as sufficient.
- PDF validity, engine exit status, TeX error lines, gate, target, every-pass
  auxiliary state and comparison errors are recorded separately. A nonzero
  engine exit or invalid/missing PDF is a failure, never a pass. A candidate
  log containing actual TeX error lines is also a failure even if the PDF is
  valid. No such case occurred.
- No comparer budget, depth, key, alias, tolerance or compression exemption
  was changed. The public comparer's 500,000-node semantics budget, media
  boxes, font outlines, links, annotations, paths, images, outlines,
  document metadata and 144 dpi raster checks are unchanged. `byte_equal` is
  informational only; no compression 0 was forced and no whole-PDF identity
  is claimed.
- The first ready case run was `2611.13433` (4 passes), as a one-time
  validation of the new stage-5 evidence path. It is counted in all totals;
  there was no second full batch and no re-run of a completed case. The
  remaining 10 cases ran serially, smallest first, largest last.

## Per-case result

`ext` is the retained reference external bibliography. `gate` is the strict
PDF gate alone; `target` is the normalized content-stream target; `aux` is the
every-pass auxiliary check. `passed` requires all three.

| id (arXiv) | class | pages | passes | ext | gate | target | aux | status | first divergence |
|---|---|---|---:|---:|---|---|---|---|---|---|
| 2611.13433 | elsarticle | 25 | 4 | bibtex | pass | pass | pass | **passed** | none |
| 2611.14425 | article | 5 | 3 | bibtex | fail | pass | pass | **different** | p4 raster-only; figure image bbox |
| 2611.14493 | acmart | 10 | 3 | source `.bbl` | fail | pass | pass | **different** | p1 text `∙` vs `• `; p9 math italic |
| 2611.14424 | article | 20 | 3 | bibtex | pass | pass | pass | **passed** | none |
| 2611.14387 | article | 22 | 3 | none | pass | pass | pass | **passed** | none |
| 2611.14508 | article | 23 | 2 | source `.bbl` | fail | fail | pass | **different** | p22 glyph x −0.010895 bp; TJ grouping |
| 2611.13423 | article | 28 | 4 | bibtex | pass | pass | pass | **passed** | none |
| 2611.14504 | article | 37 | 3 | bibtex | pass | pass | pass | **passed** | none |
| 2611.13400 | article | 38 | 2 | none | pass | pass | pass | **passed** | none |
| 2611.14309 | article | 43 | 3 | source `.bbl` | pass | pass | pass | **passed** | none |
| 2611.14505 | article | 51 | 3 | source `.bbl` | fail | pass | pass | **different** | p10/p33 `table.8` destination y |

All 11 candidate PDFs have the same page count as their reference and all 11
validity checks pass. Candidate final-log TeX error/`file:line`/fatal lines
were zero in all 11; warnings were recorded separately and were not used as
acceptance. Candidate PDF SHA-256 values and byte sizes are in `results.json`.

## Every-pass auxiliary evidence

| counter | actual |
|---|---:|
| cases with auxiliary measured | **11 / 11** |
| locked reference passes covered | **33 / 33** |
| exact suffix/file-name presence by pass | **33 / 33** |
| every-pass SHA-256 maps equal | **33 / 33** |
| final auxiliary bytes equal | **11 / 11 cases** |
| candidate auxiliary files retained | **95** |
| reference auxiliary files retained | **95** |
| pass-level external byte installs retained | **28 / 28** |
| candidate external-tool runs | **0** |
| locked reference BibTeX outputs installed at pass 1 | **5** |
| source-owned `.bbl` pass installs | **11** |

- All 4 differences have every-pass auxiliary files equal on all passes; their
  divergence is in PDF raster/text structure, glyph positioning or
  destinations, not packaging.
- No pass had an extra or missing auxiliary suffix/file; all 33 pass snapshots
  match in name, suffix presence and SHA-256.
- All 5 locked reference BibTeX outputs were installed from their retained
  bytes at pass 1 (one per BibTeX case); the candidate ran no BibTeX. The
  locked intake durations were 0.015730-0.016475 s. No makeindex or Biber
  invocation was requested. The 4 source-owned `.bbl` cases installed the
  identical upstream bytes on every pass (`14309` 37,862 B; `14493` 6,381 B;
  `14505` 37,797 B; `14508` 13,668 B).
- Candidate auxiliary/external bytes are retained under the new raw cache;
  the candidate never ran a bibliography tool.

## First blockers, ranked

These are first observed divergences, not proven roots. No claim is made that
one case's first blocker explains another case, later pages, the 14140 hpack
diagnosis or the font6 user deferral. The one cheap read-only content
extraction described under `14508` used the retained PDFs only; no engine run,
build, format rebuild or package install was performed for any difference.

1. **`2611.14508` (article, 23 pages, 2 passes): TJ-grouping/kerning
   tokenization on page 22; gate and target failure, not a gate exception.**
   - First failed page: **22**. First target difference: canonical content
     byte **12786**; reference 3,972 tokens vs candidate 3,970.
   - First gate detail: 3 glyph `glyph_position` x-origin displacements of
     **−0.010894775390625 bp** (y displacement 0), on `e`, `t` and a space in
     the line "3 estimates rest on only 11 θ, so their intervals are...".
     Page bbox starts at `[359.5857, 515.3067]`; raster is exactly equal and
     the page is `near_passed`. The strict 0.001 bp comparator was not
     relaxed.
   - Actual instruction evidence from the retained PDFs: the same text is
     grouped differently in the content stream. Reference:
     `(estimates) -334 (re) 1 (s) -1 (t) -333 (on) -333 (only) -334 (11)`;
     candidate:
     `(estimates) -334 (r) 1 (est) -334 (on) -333 (only) -334 (11)`.
     This splits "rest" into `re` + `s` + `t` with a `-1` adjustment, versus
     `r` + `est` with the preceding adjustment moved from `-333` to `-334`.
   - Source context (page 22): "The P3 estimates rest on only 11 θ, so their
     intervals are wide." This is the known TJ-grouping symptom class with
     actual instruction evidence in this case. It remains a valid
     target/gate failure. The evidence does not establish the same root as
     the 14140 hpack investigation, the 13962 stage-4 case or the font6
     deferral.
2. **`2611.14493` (acmart, 10 pages, 3 passes): text-extraction/ToUnicode
   differences on pages 1 and 9; gate-only failure, target pass.**
   - First failed page: **1**; 3 text replacements at bullet indices
     `3895`, `3975`, `4100`. Reference extracts `∙` (U+2219 BULLET
     OPERATOR); candidate extracts `• ` (U+2022 BULLET plus a space). First
     bbox `[333.7710, 577.7583, 338.3797, 586.7247]`.
   - Page 9 adds 5 text replacements: reference extracts mathematical italic
     `𝑟`/`𝑚` (U+1D45F/U+1D45A); candidate extracts upright `r `/`m `.
     Source context: the page-1 RQ1/RQ2/RQ3 bullet list, and page-9 table
     entries `r = 0.94`, `r = 0.97` plus inline `r = 0.97`.
   - Every-pass auxiliary files are equal on all 3 passes; the normalized
     target passes and the 144 dpi raster is exactly equal. The gate failure
     is in the extracted text layer, not in glyph positions, fonts or the
     content stream. No root is asserted.
3. **`2611.14505` (article, 51 pages, 3 passes): `table.8` named-destination
   and link Y coordinates; gate-only failure, target pass.**
   - First document-semantics divergence:
     `/catalog//Names//Dests//Kids[1]//Kids[3]//Kids[1]//Names[7]//D[2]/number`
     reference `471.572` vs candidate `472.899`; the next number is
     `4179.468` vs `98.771`.
   - Page 10 records one link difference at `[2]/to[0]` `471.572` vs
     `472.899` and `[2]/to[1]` `4179.468` vs `98.771`; page 33 records the
     same pair at `[5]/to[0]` and `[5]/to[1]`. Both annotations resolve the
     named destination `table.8`.
   - Source context: page 10 "Table 8 (Appendix G) sets the closest..." and
     page 33's appendix Table 8 area. Every-pass auxiliary files are equal on
     all 3 passes; the target and raster pass. No root is asserted.
4. **`2611.14425` (article, 5 pages, 3 passes): raster-only difference on
   page 4 inside the Fig. 3 image; gate-only failure, target pass.**
   - First failed page: **4**. The gate records one `raster` difference and
     no glyph, font, path, image, link, annotation or metadata difference.
     16,420 of 1,938,816 pixels differ (0.8469%; 3.2961% of the foreground
     union), mean channel error **0.1244**, bbox pixels `[632, 630, 1116,
     769]`, bbox points `[316.0, 315.0, 558.0, 384.5]`; `near_passed` is
     true.
   - The changed region is the third page-4 image: digest
     `9fb8f78cf1bc535f541d6c5d5a10e3525982a92e684e11d1585ea41456fe07ab`,
     12,980 x 3,801, bbox `[315.2130, 313.9952, 558.8476, 385.3400]`.
     Reference and candidate object snapshots are equal for geometry, fonts,
     paths, all three images, links, annotations, widgets, PDF envelope and
     all 4,715 glyph records; the normalized target passes. The recorded
     object semantics and target streams therefore do not explain the raster
     difference. Source context: the page-4 Fig. 3 image and caption
     "Fig. 3: F tr_1(0) vs. CDI with pre→post contrastive alignment arrows."
     No renderer-level or image-parameter root is asserted.

No comparison-budget block, unsupported-primitive error, candidate timeout,
invalid PDF or non-zero engine exit occurred. There was therefore no
no-verdict case in this pilot.

## Immutability and source proof

- All 11 pinned archives, source trees, retained prepared trees, reference
  PDFs, every-pass reference auxiliary files, external outputs, external
  command logs and reference engine logs were rehashed before and after each
  case. All 11 cases report `source_unchanged = true`,
  `prepared_unchanged = true` and `reference_unchanged = true`.
- All 11 candidate prepared-tree hashes equal their pinned source-tree hashes;
  all reference prepared trees equal the same pinned hashes.
  `compile_fixes = []`, `replacements = []`, `converted_eps = []`,
  `latin_modern_injected = false` in every case.
- The binary and schema-33 format hashes were rechecked before and after every
  case; no source-relevant path changed and no build or format rebuild ran.
  The retained binary and format were not overwritten.
- Reference raw manifest before/after: **1,576 files, 0 self-entries, 0
  missing, 0 changed**. No reference artifact was overwritten.
- No pre-existing candidate or reference path was seeded from another
  staging path (`staging: []`). Candidate workdirs start source-only; the
  four legitimate source-owned `.bbl` inputs are the only pre-existing
  auxiliary bytes.
- Raw candidate evidence is outside git under
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-native-pilot-2026-11-13/`
  (`cases/`, per-pass aux bytes, external install bytes, logs, PDFs, compare
  reports, runner outputs). Its manifest `raw-sha256.txt` has **996 files**,
  **0 self-entries**, SHA-256
  `4fd0aae53449e6d85cb9ef4cb2f4b4072bb18842c2abb169846c65630a312082`.
  `sha256sum -c raw-sha256.txt` passed after the final write; every manifest
  entry exists. The manifest itself is self-excluded. The stage-5 reference
  intake is external to this cache and is covered by its own 1,576-entry
  manifest.

## Report artifacts

- `docs/trial/CORPUS-STAGE5-NATIVE-PILOT-2026-11-13.md`
- `docs/trial/corpus-stage5-native-pilot-2026-11-13/run-lock.json`
- `docs/trial/corpus-stage5-native-pilot-2026-11-13/results.json`
- `docs/trial/corpus-stage5-native-pilot-2026-11-13/commands.sh`
- `docs/trial/corpus-stage5-native-pilot-2026-11-13/run_native_pilot.py`
- `docs/trial/corpus-stage5-native-pilot-2026-11-13/SHA256SUMS`

`results.json` SHA-256 is recorded in `run-lock.json` as
`180ea5fefa915afcf7ef46d97f131e81674929cb1af56a65dc9cf0a18a2611bd`.
The committed `SHA256SUMS` covers the report, runner, run lock, results and
commands, and excludes itself. The raw cache manifest excludes itself and is
separate from the committed artifact list.

## Not claimed

- Not a 76-native-pass result, not a 65-native-pass result, not a 49-native-
  pass result, not a 100-document milestone, not a full-combined-corpus
  result, and not a pass rate for the existing reference-ready documents or
  the five generated smoke fixtures.
- Not a performance result; campaign wall-times are not speed measurements.
- Not TRIP/e-TRIP, not whole-PDF byte identity, and not a general TJ,
  kerning, Type1, font-metric, ToUnicode, hyperref-destination or compression
  conclusion. The four differences remain failures; no root is asserted for
  any of them.
- No gate relaxation, normalization, alias, tolerance, target-key
  substitution, forced compression, source patch, package installation,
  lmodern injection, prepared-variant change, forced break or document edit.
- No engine/harness/Cargo/vendor/format/package/golden/normalizer/script/
  PLAN/MANAGER-NOTES change. No old accepted case was rerun. No reference was
  rerun. No PR, main/master/trial/sibling push, new worktree or independent
  review was created.
- The active hpack branch remains unused, uninspected and unpolled; nothing
  here approves or infers approval of it or of the font6 deferral. The
  unavailable/excluded stage-5 documents are intake limitations, not
  candidate failures.

## Hand-off

Branch: `t3/stage5-native-pilot`, started at
`7d0dfb64def0c21561291cc958f6f6fc67b08fae`; the report and disjoint
run-lock/results/commands/runner/SHA256SUMS are committed and pushed to the
own feature branch only. Author:
`Philip Howard <161447541+philip-how@users.noreply.github.com>`.
Completion wakes the manager; no polling was used. The four genuine
differences are the first triage targets: `14508` is TJ-grouping/kerning with
actual instruction evidence, `14493` is a text-extraction/ToUnicode class,
`14505` is a named-destination/link-Y class, and `14425` is a raster-only
figure-image difference. None is claimed to share another's root.
