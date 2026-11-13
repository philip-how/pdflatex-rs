# Stage-4 arXiv native differential pilot (2026-11-13)

Status: **bounded native differential pilot complete for the 16 NEW stage-4
arXiv reference-ready documents.** All 16 cases were attempted; all 16
produced valid candidate PDFs with engine exit 0, zero candidate TeX error
lines and a gate/target verdict. **14/16 pass the strict PDF gate, normalized
target and every-pass auxiliary check; 2/16 are genuine gate/target
differences (auxiliary files pass in both).** No case was a native engine
failure, invalid PDF, timeout, comparison error or no-verdict case.

Actual UTC: initial check `2026-11-13T14:15:50Z` (Friday, paid window open);
clean preflight `14:26:03Z`; serial campaign `14:26:09Z`-`14:32:50Z`; report
and checksums completed inside the bounded 25-35 minute window. Campaign
walltimes are not performance claims.

This is a measurement pilot for this new batch only. It is not a fix,
milestone-4 acceptance, a 65-native-pass result, a 49-native-pass result, a
100-document claim, a full-combined-corpus result or a performance
measurement. No engine, harness, Cargo, vendor, format, package, pinned
source, golden, normalizer, script, PLAN or MANAGER-NOTES file was changed.
No build or format rebuild was run. The unreviewed TJ feature `58965b5` was
not polled, inspected, imported or used.

## Actual result

| scope | actual |
|---|---:|
| stage-4 reference-ready documents selected | **16** |
| native engine runs | **16** |
| engine exits 0 | **16** |
| engine exits nonzero | **0** |
| candidate PDFs valid (PyMuPDF + pikepdf, page count) | **16** |
| PDFs with a gate/target verdict | **16** |
| gate PDF pass | **14** |
| target pass | **14** |
| every-pass auxiliary pass | **16 / 16 cases** |
| gate + target + auxiliary pass | **14** |
| genuine gate/target difference | **2** |
| native engine failure | **0** |
| comparison error / no verdict | **0** |
| candidate timeouts | **0** |
| candidate final-log TeX error lines | **0** |
| byte-identical PDFs | **0 / 16 compared** (informational only) |
| not run | **0 cases** |
| pages locked / candidate pages emitted | **352 / 352** |
| pages with a gate/target verdict | **352** |
| reference passes locked / candidate passes completed with aux | **45 / 45** |
| reference BibTeX runs replayed from locked bytes | **7** |
| reference source-owned `.bbl` cases retained | **2** |
| candidate external-tool runs | **0** |

The actual pass count for this batch is **14/16**, not a pass rate for the
existing 49 reference-ready documents, the full 65 reference-ready union or a
100-document milestone. Both differences are retained; no successful case was
selected in place of a failure.

## Runtime, format and source provenance

- Retained reviewed runtime:
  `/home/philip/.t3/worktrees/latex-rs/t3-2ccfddca/target/debug/lrs-vm`,
  **63,819,208 bytes**, SHA-256
  `5fc6f50623c83b6a7fe3966fbfd1eaa62373d6f179219f97daffb479797bedd4`.
- Genuine retained schema-33 format:
  `/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt`,
  **11,326,404 bytes**, SHA-256
  `c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96`,
  header `LRSFMT01`, schema **33**.
- Tested engine source: `e45894c133e1237730de896cd07458b74ff70a12`;
  feature source: `82a9c91108e5de99905cf37145ff3dee31d0cd39`; engine merge:
  `1842d5e1cd667c77db3758519755933b3e9b973b`; pilot start head:
  `31a96afe09993abf529f2ba56efb8ee990f3d0a5`; clean campaign head:
  `ed506bec8a80f4ae2cb2d2bb970a53fef230663c` (report-local runner/commands
  commits). For every case the driver rechecked that
  `git diff <tested_source,feature_source,engine_merge>..HEAD --
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock` is
  empty and that both retained hashes are unchanged. No binary or format was
  rebuilt or overwritten.
- Immutable reference intake:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage4-arxiv-2026-11-13/`.
  `source-lock.json` SHA-256
  `380f7d49dbde3faaf66653516adcff12273e1768b8791f2a244e21d6019dc04e`;
  `reference-results.json` SHA-256
  `cacf732e865d0a0b8c67e9b685d27610ebc4f1f1b47efcc94e4c44126ad2ee48`;
  `commands.sh` SHA-256
  `1ee349a83d35ee913606c2990189202489a5cd8e3b5ac07a02662a41d2589863`;
  `reference_inventory.py` SHA-256
  `3a0c051a515eb2cafe995b62770971c431d7dc949c510b18a721ce1805a144b0`;
  raw manifest `logs/raw-sha256.txt` SHA-256
  `ba4534dd7df2f2a139122a939d7346fc7a8844e4aca3bb37656be5149ef0c561`
  (**790 files**, 0 self-entries), `sha256sum -c` passed before and after the
  campaign.
- Reference protocol remains pdfTeX `3.141592653-2.6-1.40.29` (TeX Live
  2026), `-no-shell-escape -interaction=nonstopmode -halt-on-error
  -file-line-error -recorder -synctex=1`, locked 2-4 passes,
  `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
  `LC_ALL=C`, `TMPDIR=/var/tmp`; no reference was rerun.
- Candidate command:
  `lrs-vm -fmt=<retained lfmt> -no-shell-escape -interaction=nonstopmode
  {main}`; serial, 120 s per engine pass, explicit no-shell-escape,
  unmodified variant, no lmodern injection, no source edit, no stub, no
  forced break, no compression forcing. The argv is the public
  `resolve_candidate("vm")` launch profile with the retained debug-binary
  path substituted (`-no-shell-escape`, `-fmt`, `-interaction=nonstopmode`,
  `{main}`); `-fmt` precedes `-no-shell-escape`, and the engine accepted this
  option order for all 16 cases.
- The manager notes record the one-time paid pause at
  `2026-11-16T00:55:00.000Z`, scheduled task
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, verified enabled and bound to
  manager thread `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`; the launch was
  outside the blocked paid windows and before that future pause.

## Scope verification

- The stage-4 lock contains exactly 20 unique IDs: **16 reference-ready, 3
  reference-unavailable, 1 XeLaTeX-declared and excluded**. All 20 had
  `native_status = not_run` before this pilot. No unavailable or excluded
  document was run.
- All 20 IDs are new/deduplicated against the stage-1 pinned 23, stage-2
  pinned 20, stage-3 pinned 20, five-class breadth 8 and original eight arXiv
  IDs: overlap is empty in every set.
- Ready totals were checked against the lock, not assumed: **16 cases, 45
  reference passes, 352 pages**, 7 reference BibTeX runs, and 2 legitimate
  source-owned `.bbl` cases (`2611.13962`, `2611.14421`).
- The three unavailable documents are source/package limitations reported
  with their first actual error, not forced through with patches, alternative
  fonts or installed packages:
  - `2611.14428`: `main_input_not_unique`; `00README.json` declares both
    `main.tex` and `supplement.tex` as top-level.
  - `2611.14236`: first actual error
    `! LaTeX Error: File 'ccicons.sty' not found.`; classified
    `missing_package_or_class`.
  - `2611.14413`: official arXiv `/src` response is a PDF document, not a TeX
    archive; `source_is_pdf_only_not_tex`.
  - `2611.14161` was plainly excluded as `declared_compiler_xelatex`; no
    pdfLaTeX fallback was invented.
- Existing distinct reference-ready documents are **49**; this batch raises
  the reference-ready union to **65**. That is not 65 native passes and not a
  claim about the existing 49.
- The sibling class-breadth native pilot was not polled or inspected; its
  source, checkouts and cache are disjoint from this pilot.

## Method

- Report-local driver:
  `docs/trial/corpus-stage4-native-pilot-2026-11-13/run_native_pilot.py`.
  It uses the unchanged public `texbench.prepare.prepare`
  (`variant="unmodified"`), `texbench.build.build` and
  `texbench.compare.compare_pdfs` APIs. The stage-4 lock shape was inspected
  field-by-field rather than copied from the stage-3 runner: ready counts,
  pass details, suffix-presence maps, external commands, external outputs and
  preparation fields are all verified against the actual stage-4 JSON.
- Every case starts from a **fresh source-only workdir**: the pinned source
  tree is prepared again and its hash must equal the pinned source hash. No
  reference work directory, final auxiliary file or output PDF is copied in.
  The only pre-pass auxiliary bytes allowed are source-owned files; `13962`
  carries its upstream `ms.bbl` (5,342 B) and `14421` carries its upstream
  `main.bbl` (6,502 B). No case had a seeded output PDF.
- Candidate pass count is forced to the exact locked reference schedule. The
  retained reference external bytes are installed after the exact reference
  pass numbers: 29 pass-level installs across 9 cases (7 BibTeX + 2 legitimate
  source-owned `.bbl`). The candidate ran **zero** external tools. No
  new/changed external tool was used.
- Every pass's auxiliary bytes are retained for both sides under
  `cases/<id>/aux/{candidate,reference}/pass-N/`, with per-pass SHA-256 maps
  and exact file-name/suffix presence for all 11 suffixes. External install
  bytes are retained separately under `cases/<id>/external/`. Final auxiliary
  bytes are also compared directly; final convergence alone is never accepted
  as sufficient.
- PDF validity, engine exit status, TeX error lines and comparison are
  recorded separately. A nonzero engine exit or invalid/missing PDF is a
  failure, never a pass. A candidate log containing actual TeX error lines is
  also a failure even if the PDF is valid. No such case occurred.
- No comparer budget, depth, key, alias, tolerance or compression exemption
  was changed. The public comparer's 500,000-node semantics budget, media
  boxes, font outlines, links, annotations, paths, images, outlines and
  document metadata checks are unchanged. `byte_equal` is informational only;
  no compression 0 was forced and no whole-PDF identity is claimed.
- The cheapest ready 2-pass case `2611.14421` ran first as a one-time
  validation of the new stage-4 evidence path and is counted in all totals.
  There was no second full batch and no re-run of a completed case. The
  remaining 15 cases ran serially, smallest first, largest last.

## Per-case result

`ext` is the retained reference external bibliography. `gate` is the strict
PDF gate alone; `target` is the normalized content-stream target; `aux` is the
every-pass auxiliary check. `passed` requires all three.

| id (arXiv) | class | pages | passes | ext | gate | target | aux | status | first divergence |
|---|---|---|---:|---:|---|---|---|---|---|---|
| 2611.14421 | article | 9 | 2 | source `.bbl` | pass | pass | pass | **passed** | none |
| 2611.14443 | article | 6 | 3 | bibtex | pass | pass | pass | **passed** | none |
| 2611.14241 | article | 5 | 3 | bibtex | pass | pass | pass | **passed** | none |
| 2611.14481 | amsart | 9 | 2 | none | pass | pass | pass | **passed** | none |
| 2611.13464 | IEEEtran | 10 | 3 | bibtex | pass | pass | pass | **passed** | none |
| 2611.14073 | amsart | 10 | 3 | none | pass | pass | pass | **passed** | none |
| 2611.14198 | amsart | 11 | 2 | none | pass | pass | pass | **passed** | none |
| 2611.14290 | article | 13 | 2 | none | pass | pass | pass | **passed** | none |
| 2611.14316 | amsart | 18 | 2 | none | pass | pass | pass | **passed** | none |
| 2611.13754 | article | 22 | 4 | bibtex | pass | pass | pass | **passed** | none |
| 2611.13962 | article | 25 | 3 | source `.bbl` | fail | fail | pass | **different** | p2 glyph x −0.010910 bp; TJ grouping |
| 2611.14162 | amsart | 26 | 2 | none | fail | fail | pass | **different** | named-dest y offsets; p17 ∆ y −0.375 bp |
| 2611.13657 | article | 33 | 4 | bibtex | pass | pass | pass | **passed** | none |
| 2611.13492 | article | 35 | 3 | bibtex | pass | pass | pass | **passed** | none |
| 2611.14167 | amsart | 36 | 3 | none | pass | pass | pass | **passed** | none |
| 2611.14463 | article | 84 | 4 | bibtex | pass | pass | pass | **passed** | none |

All 16 candidate PDFs have the same page count as their reference and all 16
validity checks pass. Candidate final-log TeX error/`file:line`/fatal lines
were zero in all 16; warnings were recorded separately and were not used as
acceptance. Candidate PDF SHA-256 values and byte sizes are in `results.json`.

## Every-pass auxiliary evidence

| counter | actual |
|---|---:|
| cases with auxiliary measured | **16 / 16** |
| locked reference passes covered | **45 / 45** |
| exact suffix/file-name presence by pass | **45 / 45** |
| every-pass SHA-256 maps equal | **45 / 45** |
| final auxiliary bytes equal | **16 / 16 cases** |
| candidate auxiliary bytes retained for every completed pass | **45 / 45** |
| pass-level external byte installs retained | **29 / 29** |
| candidate external-tool runs | **0** |
| reference BibTeX runs replayed from locked bytes | **7** |

- Both differences (`13962`, `14162`) have every-pass auxiliary files equal
  on all passes; their divergence is in PDF content/structure, not packaging.
- No pass had an extra or missing auxiliary suffix/file; all 45 pass
  snapshots match in name, suffix presence and SHA-256.
- 7 reference BibTeX invocations were replayed at pass 1 with their locked
  bytes; durations were 0.015754-0.031919 s. No makeindex or Biber invocation
  was requested. The two source-owned `.bbl` cases installed the identical
  upstream bytes on every pass (`13962` 5,342 B; `14421` 6,502 B).
- Candidate auxiliary/external bytes are retained under the new raw cache;
  the candidate never ran a bibliography tool.

## First blockers, ranked

These are first observed divergences, not proven shared roots. No claim is
made that one case's first blocker explains another case or later pages.
Exactly one cheap diagnostic (well under 5 minutes, read-only, no engine run,
no build) was performed for the highest-priority new first blocker; the other
failure is reported from the retained comparer evidence only.

1. **`2611.13962` (article, 25 pages, 3 passes): TJ-grouping/kerning
   tokenization on page 2; valid failure, not a gate exception.**
   - First failed page: **2**. First target difference: canonical content
     byte **753**; reference 2,675 tokens vs candidate 2,677.
   - First gate detail: 18 glyph `glyph_position` x-origin displacements of
     **−0.0109100341796875 bp** (y displacement 0), plus one link and one
     page-envelope difference; raster is exactly equal and the page is
     `near_passed`. The strict 0.001 bp comparator was not relaxed.
   - Actual instruction evidence from the retained PDFs: the same text is
     grouped differently in the content stream. Reference:
     `(85,000) -334 (to) -333 (ab) -28 (out) -333 (1,000,000)`; candidate:
     `(85,000) -333 (to) -334 (ab) -27 (ou) -1 (t) -333 (1,000,000)`.
     This splits “about” into `ab` + `ou` + `t` with different TJ kern
     adjustments, and moves the preceding “to” adjustment from −333 to −334.
   - Source context (page 2 text): “their central forecasts for the end of
     2030 range from about 85,000 to about 1,000,000 US dollars (Section 7).”
   - This is the known TJ-grouping class with actual instruction evidence in
     this case. It remains a valid target/gate failure. The diagnostic does
     not claim that every TJ difference anywhere shares this root.
2. **`2611.14162` (amsart, 26 pages, 2 passes): document-destination/link
   y offsets and page-17 y-position divergence; distinct class, not claimed
   to share the TJ-grouping root.**
   - First gate divergence is `document_semantics`: named destination
     `number` values differ, for example `429.855` reference vs `433.281`
     candidate, `322.582` vs `320.708`, `158.725` vs `158.35`.
   - First target difference is page **17** at canonical byte **1,923**
     (6,318 tokens on both sides). The page also records 2,015
     `glyph_position` differences, one path, one link, one page-envelope and
     one raster difference. The first recorded glyph detail is `∆` with a
     y-origin displacement of **−0.375 bp** (x displacement 0).
   - Every-pass auxiliary files are equal on both passes. This is a valid
     gate/target failure; no shared root with `13962` is asserted.

No comparison-budget block, unsupported-primitive error, candidate timeout,
invalid PDF or non-zero engine exit occurred. There was therefore no
no-verdict case in this pilot.

## Immutability and source proof

- All 16 pinned archives, source trees, retained prepared trees, reference
  PDFs, every-pass reference auxiliary files, external outputs, external
  command logs and reference engine logs were rehashed before and after each
  case. All 16 cases report `source_unchanged = true`,
  `prepared_unchanged = true` and `reference_unchanged = true`.
- All 16 candidate prepared-tree hashes equal their pinned source-tree hashes;
  all reference prepared trees equal the same pinned hashes.
  `compile_fixes = []`, `replacements = []`, `converted_eps = []`,
  `latin_modern_injected = false` in every case.
- The binary and schema-33 format hashes were rechecked before and after every
  case; no source-relevant path changed and no build or format rebuild ran.
- Reference raw manifest before/after: **790 files, 0 self-entries, 0
  missing, 0 changed**. No reference artifact was overwritten.
- No pre-existing candidate or reference path was seeded from another
  staging path (`staging: []`).
- Raw candidate evidence is outside git under
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage4-native-pilot-2026-11-13/`
  (`cases/`, per-pass aux bytes, external install bytes, logs, PDFs, compare
  reports, runner outputs). Its manifest `raw-sha256.txt` has **718 files**,
  **0 self-entries** and SHA-256
  `5373073cbf4948029d9241a2a0af47b99d3a5d2526c838fbe027a4613e59f655`.
  `sha256sum -c raw-sha256.txt` passed after the final write.

## Report artifacts

- `docs/trial/CORPUS-STAGE4-NATIVE-PILOT-2026-11-13.md`
- `docs/trial/corpus-stage4-native-pilot-2026-11-13/run-lock.json`
- `docs/trial/corpus-stage4-native-pilot-2026-11-13/results.json`
- `docs/trial/corpus-stage4-native-pilot-2026-11-13/commands.sh`
- `docs/trial/corpus-stage4-native-pilot-2026-11-13/run_native_pilot.py`
- `docs/trial/corpus-stage4-native-pilot-2026-11-13/SHA256SUMS`

`results.json` SHA-256 is recorded in `run-lock.json` as
`7284fb2331d3cbb8b17e1243948568e2149c37da0e440f672dbbb135f2c1b91d`.
The committed `SHA256SUMS` covers the report, runner, run lock, results and
commands, and excludes itself. The raw cache manifest excludes itself and is
separate from the committed artifact list.

## Not claimed

- Not a 65-native-pass result, not a 49-native-pass result, not a
  100-document milestone, not a full-combined-corpus result, and not a pass
  rate for the existing reference-ready documents or the five generated smoke
  fixtures.
- Not a performance result; campaign walltimes are not speed measurements.
- Not TRIP/e-TRIP, not whole-PDF byte identity, and not a general TJ, kerning,
  Type1, font-metric, hyperref or compression conclusion.
- No gate relaxation, normalization, alias, tolerance, target-key
  substitution, forced compression, source patch, package installation or
  document edit. Both differences remain failures.
- No engine/harness/Cargo/vendor/format/package/golden/normalizer/script/
  PLAN/MANAGER-NOTES change. No old accepted case was rerun. No reference was
  rerun. No PR, main/master/trial/sibling push, new worktree or independent
  review was created.
- The unreviewed TJ feature `58965b5` remains unimplemented and untouched;
  nothing here approves or infers approval of it.

## Hand-off

Branch: `t3/stage4-native-pilot`, started at
`31a96afe09993abf529f2ba56efb8ee990f3d0a5`; the report and disjoint
run-lock/results/commands/runner are committed and pushed to the own feature
branch only. Author:
`Philip Howard <161447541+philip-how@users.noreply.github.com>`.
Completion wakes the manager; no polling was used. The two genuine
differences are the first triage targets: `13962` is TJ-grouping/kerning with
actual instruction evidence, while `14162` is a distinct
document-destination/position class and must not be assumed to share that
root.
