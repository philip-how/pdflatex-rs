# Stage-3 arXiv native differential pilot (2026-11-13)

Status: **bounded native differential pilot complete for the 11 NEW
stage-3 arXiv reference-ready documents.** All 11 cases were attempted; 10
valid candidate PDFs reached a gate/target verdict, and 1 case is a genuine
native engine failure. **5/11 pass the strict PDF gate, normalized target and
every-pass auxiliary check; 5/11 are genuine gate/target or auxiliary
differences; 1/11 is a native Type1-subset panic with no candidate PDF.**

Actual UTC: initial check `2026-11-13T10:26:13Z`; full serial campaign
`10:36:57Z`-`10:43:25Z`; report and checksums completed inside the bounded
25-35 minute window. Campaign walltimes are not performance claims.

This is a measurement pilot for this new batch only. It is not a fix,
milestone-4 acceptance, a 49-native-pass result, a 100-document claim, a
full-combined-corpus result or a performance measurement. No engine, harness,
Cargo, vendor, format, package, pinned source, golden, normalizer, PLAN or
MANAGER-NOTES file was changed. No build or format rebuild was run. The held
ligature candidate `1acef17` was not used, inspected or approved.

## Actual result

| scope | actual |
|---|---:|
| stage-3 reference-ready documents selected | **11** |
| native engine runs | **11** |
| engine exits 0 | **10** |
| engine exits nonzero | **1** (14032, exit 101) |
| candidate PDFs valid (PyMuPDF + pikepdf, page count) | **10** |
| PDFs with a gate/target verdict | **10** |
| gate PDF pass | **6** |
| target pass | **6** |
| every-pass auxiliary pass | **8 / 10 cases** |
| gate + target + auxiliary pass | **5** |
| genuine gate/target/auxiliary difference | **5** |
| native engine failure | **1** |
| comparison error / no verdict | **0** |
| candidate timeouts | **0** |
| candidate final-log TeX error lines (10 valid cases) | **0** |
| byte-identical PDFs | **0 / 10 compared** |
| not run | **0 cases** |
| pages locked / candidate pages emitted | **382 / 343** |
| pages with a gate/target verdict | **343** |
| reference passes locked / candidate passes completed with aux | **35 / 32** |

The actual pass count for this batch is **5/11**, not a pass rate for the
existing 33 or the full 49 reference-ready inventory. The one failure and
all five differences are retained; no successful case was selected in place
of a failure.

## Runtime, format and source provenance

- Retained reviewed runtime:
  `/home/philip/.t3/worktrees/latex-rs/t3-26650b99/target/debug/lrs-vm`,
  **63,572,576 bytes**, SHA-256
  `3b0d9e8183576930417ff5af09a2e948427b55b2943cbc5441c5d4d4a03fe95f`.
- Genuine retained schema-32 format:
  `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  **11,326,128 bytes**, SHA-256
  `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`,
  header `LRSFMT01`, schema **32**.
- Tested engine source: `e7960bc2df6d12c6b174240a4cfc564243922e9d`;
  engine merge: `7a6930cdf97b89e5b070f213a009afd2088d921b`; pilot start head:
  `0d8b703295cfdaa34367f76e677dc87479d797db`.
  `git diff e7960bc..HEAD -- crates/lrs-vm/src crates/lrs-kpse/src vendor
  Cargo.toml Cargo.lock` is empty, and the same diff against `7a6930c` is
  empty. No binary or format was rebuilt or overwritten.
- Immutable reference intake:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-2026-11-13/`.
  `source-lock.json` SHA-256
  `cc331f384821d0fff714ca1f6330e3afb06faa2172f356f80f744357e7337f51`;
  `reference-results.json`
  `f3c9011d48c97abe6b166cf387a5dea67eb0ab16ea7fd8392af96c9c76f76732`;
  `commands.sh`
  `6e214bb6c64d3b259ee139115c607cfbd2bf68991dd340ee0ed925412639e0c8`;
  `reference_inventory.py`
  `f04ceb8ff1fe1f64acf0bb36155dc6934dd89f203d0f094a77f8e29279dffda5`;
  raw manifest
  `b6445cdb520eeda07fb95fa0d369ce93f23941db8fcdd9963c854e35951ef20f`.
- Reference protocol remains pdfTeX 3.141592653-2.6-1.40.29 (TeX Live
  2026), `-no-shell-escape -interaction=nonstopmode -halt-on-error
  -file-line-error -recorder -synctex=1`, locked 2-4 passes,
  `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`,
  `LC_ALL=C`, `TMPDIR=/var/tmp`.
- Candidate command:
  `lrs-vm -fmt=<retained lfmt> -interaction=nonstopmode {main}`; serial,
  120 s per engine pass, no shell escape, unmodified variant, no lmodern
  injection, no source edit, no forced break, no stub.
- Exact per-case archive, source-tree, prepared-tree and reference-PDF hashes
  are in `run-lock.json` and `results.json`.

## Scope verification

- The stage-3 lock contains exactly 20 unique IDs: **11 reference-ready, 8
  reference-unavailable, 1 XeLaTeX-declared and excluded**. All 20 had
  `native_status = not_run` before this pilot. No unavailable or excluded
  document was run.
- All 20 IDs are new/deduplicated against the stage-1 pinned 23, stage-2
  pinned 20, five-class breadth 8 and original eight arXiv IDs: overlap is
  empty in every set.
- Ready totals were checked against the lock, not assumed: **11 cases, 35
  reference passes, 382 pages**, classes `article`, `amsart` and
  `siamart251216`, pages 5-73.
- Reference raw manifest: **1,251 files**, **0 self-entries**, verified with
  `sha256sum -c` before and after the pilot; no missing or changed file.
- The sibling five-class native pilot was not polled or inspected; its
  source, checkouts and cache are disjoint from this pilot.

## Method

- Report-local driver:
  `docs/trial/corpus-stage3-arxiv-native-pilot-2026-11-13/run_native_pilot.py`.
  It uses the unchanged public `texbench.prepare.prepare`
  (`variant="unmodified"`), `texbench.build.build` and
  `texbench.compare.compare_pdfs` APIs (strict gate, normalized target,
  144 dpi, font outlines, media boxes, links, annotations, paths, images,
  document semantics).
- Every case starts from a **fresh source-only workdir**: the pinned source
  tree is prepared again and its hash must equal the pinned source hash. No
  reference work directory, final auxiliary file or output PDF is copied in.
  The only pre-pass auxiliary bytes allowed are source-owned files; 14032
  legitimately carries its upstream `leonelli-weightlifting.bbl` (12,323 B).
  No case had a seeded output PDF.
- Candidate pass count is forced to the exact locked reference schedule. The
  retained reference BibTeX `.bbl` bytes are installed after the exact
  reference pass numbers (six cases, 21 pass-level installs); the candidate
  ran **zero** external tools. No new/changed external tool was used.
- Every pass's auxiliary bytes are retained for both sides under
  `cases/<id>/aux/{candidate,reference}/pass-N/`, with per-pass SHA-256 maps
  and exact file-name/suffix presence. Final auxiliary bytes are also
  compared directly.
- PDF validity, engine exit status, TeX error lines and comparison are
  recorded separately. A nonzero engine exit or invalid/missing PDF is a
  failure, never a pass.
- No comparer budget, depth, key, alias, tolerance or compression exemption
  was changed. The current public comparer (direct-resource identity fix)
  was used unchanged. `byte_equal` is informational only; no compression 0
  was forced and no whole-PDF identity is claimed.
- One 5-page case (14415) was run first as a short validation of the evidence
  path and was not re-run; it is counted in all totals. The remaining 10
  cases ran serially `2026-11-13T10:36:57Z`-`10:43:25Z`.

## Per-case result

`ext` is the retained reference external bibliography. `gate` is the strict
PDF gate alone; `gate+aux` also requires every-pass auxiliary equality.

| id (arXiv) | class | pages | passes | ext | gate | gate+aux | target | aux | status | first divergence |
|---|---|---|---:|---:|---|---|---|---|---|---|
| 2611.14415 | article | 5 | 3 | bibtex | pass | pass | pass | pass | **passed** | none |
| 2611.14432 | article | 15 | 3 | none | pass | pass | pass | pass | **passed** | none |
| 2611.14337 | amsart | 20 | 3 | none | pass | pass | pass | pass | **passed** | none |
| 2611.14492 | article | 27 | 4 | bibtex | fail | fail | fail | fail | **different** | p4 target; aux paragraph page 17→18 |
| 2611.14468 | siamart251216 | 30 | 3 | bibtex | pass | fail | pass | fail | **different** | aux cleveref page 27→28 |
| 2611.14511 | article | 32 | 4 | bibtex | fail | fail | fail | pass | **different** | document destination y offsets; p4 target |
| 2611.14502 | amsart | 34 | 3 | none | pass | pass | pass | pass | **passed** | none |
| 2611.14032 | article | 39 | 3 | source `.bbl` | n/a | n/a | n/a | n/a | **candidate_error** | pass1 Type1 panic, no PDF |
| 2611.14140 | article | 52 | 4 | bibtex | fail | fail | fail | pass | **different** | p25 four glyph x origins, −0.010925 bp |
| 2611.14514 | article | 55 | 3 | bibtex | fail | fail | fail | pass | **different** | document destination y offsets; p2 target |
| 2611.14226 | article | 73 | 2 | none | pass | pass | pass | pass | **passed** | none |

All 10 valid candidate PDFs have the same page count as their reference.
Candidate final-log TeX error/`file:line`/fatal lines were zero in all 10;
warnings were recorded separately and were not used as acceptance. Candidate
PDF SHA-256 values and byte sizes are in `results.json`.

## Every-pass auxiliary evidence

| counter | actual |
|---|---:|
| cases with auxiliary measured | **10 / 10 valid PDFs** |
| locked reference passes covered | **32 / 35** |
| exact suffix/file-name presence by pass | **32 / 32** |
| every-pass SHA-256 maps equal | **26 / 32** |
| final auxiliary bytes equal | **8 / 10 cases** |
| candidate auxiliary bytes retained for every completed pass | **32 / 32** |
| candidate external-tool runs | **0** |
| reference BibTeX runs replayed from locked bytes | **6** |

- 14492: `main.aux` differs on all four passes, same byte counts but changed
  bytes; first difference is a paragraph's page number `18` (reference) vs
  `17` (candidate), and the final auxiliary bytes differ.
- 14468: pass 1 is equal; passes 2-3 differ in one `cleveref` page number
  (`[1][28][]28` reference vs `[1][27][]28` candidate), same byte count
  40,030; final auxiliary bytes differ.
- All other completed cases have every-pass auxiliary SHA-256 maps equal and
  final auxiliary bytes equal.
- No pass had an extra or missing auxiliary suffix/file; all differences are
  changed bytes, not packaging differences.

## First blockers, ranked

These are first observed divergences, not proven shared roots. No claim is
made that the first blocker explains every later page or every other case.

1. **Native Type1-subset panic, 14032 (article, 39 pages, 3 passes).**
   Engine exit **101** on pass 1, no PDF:
   `thread 'main' panicked at crates/lrs-vm/src/pdf/type1subset.rs:276:36:
   header contains key`. Backtrace reaches
   `parse_cs_section` (`type1subset.rs:660`) → `rewrite_private` →
   `subset_program` → `write_shared_font_objects` → `finish`. The actual
   first source error is thus during PDF font subsetting, not TeX execution.
   The pinned source uses `mathpazo`; a 151-byte separate reproducer
   (`repro-type1-14032.tex`: `mathpazo` + `$x+y=\alpha\beta\gamma$`) exits
   101 with the same panic, while `mathpazo` without math and `mathpazo` +
   `microtype` without math both exit 0 with a PDF. No fix was implemented.
   Raw logs/backtrace and reproducer evidence:
   `/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-native-pilot-2026-11-13/repro-type1-14032/`.
2. **Pagination/page-number class, 14492 and 14468.** 14492 first differs on
   p4 target and in every-pass `main.aux` at a paragraph page number
   (`18` vs `17`), with document destination coordinates shifted; 14468's
   PDF gate/target/raster pass but its `cleveref` auxiliary page number is
   `28` vs `27` on passes 2-3. These are real auxiliary/final-byte
   differences, not suffix/packaging differences.
3. **Document-destination/position class, 14511 and 14514.** First gate
   failures are document-semantics destination `number` values (for example
   14511 `476.562` vs `477.342`; 14514 `242.286` vs `243.453`), with target
   divergence first on p4 and p2 respectively. This is not claimed to be the
   same root as 14492/14468.
4. **Four sub-quantum-exceeding glyph origins, 14140 (p25).** Four glyphs
   (`a`, `d`, `d`, `e`) have x-origin displacement
   `−0.01092529296875 bp` with zero y displacement; the 144 dpi raster is
   exactly equal and the page is otherwise near-pass. The strict 0.001 bp
   tolerance was not relaxed, so the gate/target remain failed. This is not
   the 14492/14468 pagination root and is not claimed to explain the later
   pages.

No comparison-budget block and no unsupported-primitive error occurred in
this pilot. There was therefore no comparer no-verdict case; the one
no-verdict case is the native 14032 crash.

## Immutability and source proof

- All 11 pinned archives, source trees, retained prepared trees, reference
  PDFs, every-pass reference auxiliary files, external outputs and reference
  logs were rehashed before and after each case. All 11 cases report
  `source_unchanged = true` and `reference_unchanged = true`.
- All 11 candidate prepared-tree hashes equal their pinned source-tree
  hashes; all reference prepared trees equal the same pinned hashes.
  `compile_fixes = []`, `replacements = []`, `converted_eps = []`,
  `latin_modern_injected = false` in every case.
- Reference raw manifest before/after: **1,251 files, 0 self-entries, 0
  missing, 0 changed**, including the replay directory. No reference
  artifact was overwritten.
- No pre-existing staging directory was recorded (`staging: []`); no
  candidate or reference path was seeded from another staging path.
- Raw candidate evidence is outside git under
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-native-pilot-2026-11-13/`
  (`cases/`, per-pass aux bytes, logs, PDFs, compare reports, repro, runner
  outputs). Its manifest `raw-sha256.txt` has **797 files**, **0 self-entries**
  and SHA-256
  `a626b7b095654f749356dc6868091bcab1d82c08649687cbcbcf69241ddac637`.

## Report artifacts

- `docs/trial/CORPUS-STAGE3-ARXIV-NATIVE-PILOT-2026-11-13.md`
- `docs/trial/corpus-stage3-arxiv-native-pilot-2026-11-13/run-lock.json`
- `docs/trial/corpus-stage3-arxiv-native-pilot-2026-11-13/results.json`
- `docs/trial/corpus-stage3-arxiv-native-pilot-2026-11-13/commands.sh`
- `docs/trial/corpus-stage3-arxiv-native-pilot-2026-11-13/run_native_pilot.py`
- `docs/trial/corpus-stage3-arxiv-native-pilot-2026-11-13/repro-type1-14032.tex`
- `docs/trial/corpus-stage3-arxiv-native-pilot-2026-11-13/SHA256SUMS`

## Not claimed

- Not a 49-native-pass result, not a 100-document milestone, not a
  full-combined-corpus result, not a pass rate for the existing reference-
  ready documents, and not the five generated smoke fixtures.
- Not a performance result; campaign walltimes are not speed measurements.
- Not TRIP/e-TRIP, not whole-PDF byte identity, and not a general Type1,
  mathpazo, lmodern, TTF, object-stream or compression conclusion.
- No gate relaxation, normalization, alias, tolerance, target-key
  substitution, forced compression, source patch, package installation or
  document edit. The 14032 crash and all five differences remain failures.
- No engine/harness/Cargo/vendor/format/package/golden/normalizer/PLAN/
  MANAGER-NOTES change. No old accepted case was rerun. No PR, main/master/
  trial/sibling push, new worktree or independent review was created.
- The held ligature candidate `1acef17` remains HELD; nothing here approves
  or infers approval of it.

## Hand-off

Branch: `t3/stage3-arxiv-native-pilot`, started at
`0d8b703295cfdaa34367f76e677dc87479d797db`. Author:
`Philip Howard <161447541+philip-how@users.noreply.github.com>`. The report
and disjoint run lock/results/commands/runner are committed and pushed to
the own feature branch only. The genuine 14032 Type1-subset panic is the
first code-fix priority; the four pagination/position/auxiliary cases should
be triaged separately rather than assumed to share its root.
