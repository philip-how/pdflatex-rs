# Stage-3 residual CURRENT-engine recheck (2026-11-13)

Status: **bounded read-only recheck complete. Exactly five previously
differing stage-3 arXiv papers were rerun with the current repair-union
engine. All five still differ; no residual case became a full pass.**

Actual UTC read first: `2026-11-13T11:37:22.813Z`. One serial engine campaign
ran `2026-11-13T11:41:50Z`-`11:47:00Z` (5 engine cases, 18 passes, 196
candidate pages). The report and lock files were completed inside the
20-25 minute cap. Campaign walltimes are not performance claims.

This is a measurement recheck of the five old differences only. It is not a
full 49/11/100 corpus run, not a fresh combined acceptance, not a
reacceptance of the old five passing stage-3 cases, and not a 14032 replay.
No engine, harness, source, package, format, golden, normalizer, Cargo,
vendor, PLAN or MANAGER-NOTES file was changed. No build, optimization,
format rebuild, new worktree, PR, review or push to main/trial/master/sibling
was made.

## Engine, format and current tree

- Trial head: `76a9802c9d20b61a46e88086c72116b4b8a4ce0a`
  (`t3/stage3-current-engine-recheck`).
- Production-tested engine source: `4f6b3cd3a1ce3473aff7fedefba2d682108f169d`;
  verified feature `ee3771a`; merge `960338a`.
- Engine-relevant paths (`crates/lrs-vm/src`, `crates/lrs-kpse/src`, `vendor`,
  `Cargo.toml`, `Cargo.lock`) form one identical tree at `HEAD`, `4f6b3cd`,
  `ee3771a` and `960338a`: SHA-256
  `af0219c90a135a9ebac05c73c8e5747c755b3b8ea977cc79fbbe05f07fcf288e`
  (SHA-256 of the sorted `git ls-tree -r --full-tree` lines, 154 entries).
  `git diff 4f6b3cd..HEAD -- <engine paths>` is empty. It was rechecked before
  every case.
- Retained binary:
  `/home/philip/.t3/worktrees/latex-rs/t3-a36c9ddf/target/debug/lrs-vm`,
  **63,537,768 bytes**, SHA-256
  `72db51f270d17230ba5c49340f0ca964f05a096005902eb68cc24c14def12027`.
- Genuine retained schema-32 format:
  `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  **11,326,128 bytes**, SHA-256
  `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`,
  header `LRSFMT01`, schema **32**.
- Full candidate argv (resolution through the current public
  `texbench.runner.resolve_candidate` adapter, label `vm`):
  `lrs-vm -no-shell-escape -fmt=<retained lfmt> -interaction=nonstopmode
  {main}`. The explicit `-no-shell-escape` matches the locked reference
  `build.REFERENCE` policy. The candidate ran no external tool and has no
  exec/shell/subprocess fallback.
- Frozen environment: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`,
  `TZ=UTC`, `LC_ALL=C`, `TMPDIR=/var/tmp`; 120 s per pass; serial cases.
- Paid-window guard: actual UTC was checked before launch. The reused pause
  task `scheduled-task:75b3d8e5-e3ff-45ee-bf56-ee5278c612be` was read back as
  `enabled=true`, `boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`,
  `nextRunAt=2026-11-16T00:55:00.000Z`, still in the future. No paid child was
  launched by this task.

## Locked reference and immutability

The reference side is the immutable stage-3 arXiv intake; it was verified
and reused, never recompiled:

- `source-lock.json` SHA-256
  `cc331f384821d0fff714ca1f6330e3afb06faa2172f356f80f744357e7337f51`.
- `reference-results.json` SHA-256
  `f3c9011d48c97abe6b166cf387a5dea67eb0ab16ea7fd8392af96c9c76f76732`.
- Stage-3 `commands.sh` SHA-256
  `6e214bb6c64d3b259ee139115c607cfbd2bf68991dd340ee0ed925412639e0c8`;
  `reference_inventory.py` SHA-256
  `f04ceb8ff1fe1f64acf0bb36155dc6934dd89f203d0f094a77f8e29279dffda5`.
- Raw reference manifest: **1,251 files, 0 self-entries**, SHA-256
  `b6445cdb520eeda07fb95fa0d369ce93f23941db8fcdd9963c854e35951ef20f`;
  every entry verified `OK` before and after the campaign, with zero missing
  or changed files.
- For every case, before and after the run the recheck verified the pinned
  source-tree digest, archive bytes/SHA-256, retained reference prepared-tree
  digest, reference PDF bytes/SHA-256, every-pass reference auxiliary
  bytes/SHA-256, final auxiliary bytes, external output bytes/SHA-256 and
  reference engine-log hashes. All cases reported `source_unchanged=true`
  and `reference_unchanged=true`.
- The old stage-3 pilot evidence was retained unchanged. Its
  `run-lock.json`, `results.json` and `raw-sha256.txt` hashes were identical
  before and after:
  `4d4122ed...`, `04437652...`, `a626b7b0...` respectively. Its **797-file**
  raw evidence was not rewritten.
- The new raw evidence manifest excludes itself and has no self-entry:
  **581 files**. Raw evidence is outside git under
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-residual-recheck-2026-11-13/`.

## Method

- Selection was exactly the five old differences: **14492, 14468, 14511,
  14514, 14140**. The old 14032 crash was **not** rerun; the five old
  passing stage-3 cases were **not** rerun; the other six stage-3 documents
  were not opened.
- Each case used a fresh `texbench.prepare.prepare` (`variant="unmodified"`)
  source-only directory, whose tree digest had to equal the pinned pristine
  source digest. No reference work directory, final auxiliary file or output
  PDF was copied in. No source, package, lmodern, prepared-variant or
  forced-break edit was applied (`compile_fixes=[]`, `replacements=[]`,
  `converted_eps=[]`, `latin_modern_injected=false`).
- Candidate pass count was forced to the exact locked reference schedule:
  14492/14511/14140 = 4 passes; 14468/14514 = 3 passes. The locked reference
  BibTeX `.bbl` bytes were installed after every locked pass (18 pass-level
  installs of the 5 case-specific locked files); the candidate ran **0**
  external tools.
- Every candidate pass's auxiliary bytes were retained under
  `cases/<id>/aux/candidate/pass-N/`; the reference counterpart was copied
  from the immutable snapshot. Every pass was compared by exact file
  presence and SHA-256, not only the final pass.
- PDF validity, engine exit status, TeX error lines, strict PDF gate,
  normalized target and every-pass auxiliary result were recorded
  separately. `byte_equal` is informational only; the comparer, tolerances,
  keys, resources and depth/budget were unchanged. No compression was forced.
- The post-run helper re-invocation at `2026-11-13T11:48:14Z` only extracted
  the 14468 diagnostic and regenerated the aggregate from the recorded
  `case.json` files; it did not execute the engine again. The campaign
  start/finish are retained separately in `results.json`.

## Actual result

| scope | actual |
|---|---:|
| selected documents | **5** |
| engine exits 0 | **5** |
| valid candidate PDFs (PyMuPDF + pikepdf) | **5** |
| candidate pages equal reference pages | **5 / 5** |
| strict PDF gate pass | **1** |
| normalized target pass | **1** |
| every-pass auxiliary pass | **3 / 5** |
| strict PDF gate + target + every-pass aux pass | **0 / 5** |
| still different | **5** |
| native engine failure / timeout | **0** |
| candidate TeX error lines | **0** |
| byte-identical PDFs | **0 / 5** |
| candidate external-tool runs | **0** |
| measured candidate passes / pages | **18 / 196** |
| reference locked passes / pages | **18 / 196** |

The 18-pass/196-page totals are actual for this selected set and agree with
the lock. They are not a fresh 49-document or 11-document acceptance.

## Per-case result

`gatePDF` is the strict PDF gate alone; `gate` also requires every-pass
auxiliary equality. `aux passes` counts exact pass snapshots.

| id (arXiv) | pages | passes | exit | PDF valid | gatePDF | target | aux | gate | status |
|---|---:|---:|---:|---|---|---|---|---|---|
| 2611.14492 | 27 | 4 | 0 | yes | fail | fail | fail (0/4) | fail | **different** |
| 2611.14468 | 30 | 3 | 0 | yes | **pass** | **pass** | fail (1/3) | fail | **different** |
| 2611.14511 | 32 | 4 | 0 | yes | fail | fail | **pass (4/4)** | fail | **different** |
| 2611.14514 | 55 | 3 | 0 | yes | fail | fail | **pass (3/3)** | fail | **different** |
| 2611.14140 | 52 | 4 | 0 | yes | fail | fail | **pass (4/4)** | fail | **different** |

All five candidate PDFs are valid, have the same page count as reference,
and have zero candidate TeX error/`file:line`/fatal lines. Candidate warning
counts (1, 1, 24, 9, 2) were recorded but are not acceptance evidence.

### 2611.14492 (article, 27 pages, 4 passes) - destination/pagination

- Candidate PDF SHA-256
  `8dc49c694a59a69a2682fcb2ca15be16a3514be97c267066b727858aa53a2d71`,
  1,036,362 B (reference 1,036,446 B; not byte-equal).
- First gate difference is document semantics: named-destination `number`
  values, for example `370.197` reference vs `380.092` native.
- First target difference is page 4 (4,038 reference tokens vs 4,035 native
  tokens).
- First auxiliary difference is pass 1 `main.aux`, line 175:
  `\@writefile{toc}{\contentsline {paragraph}{Extraction and synthesis
  models.}{18}{...}}` reference vs `{17}` native. `main.aux` differs on all
  four passes with equal byte counts (31,442 B pass 1; 34,319 B passes 2-4).
- The candidate PDF bytes are identical to the old pilot's 14492 output.

### 2611.14468 (siamart251216, 30 pages, 3 passes) - PDF-exact, aux-only

- Candidate PDF SHA-256
  `69d1ec666145dbbaf82d03054817969546b9336de5c9f1d98affc71f699a151a`,
  520,949 B (reference 520,595 B).
- Strict PDF gate **passes**, target **passes**, `visual_exact=true` and
  `structure_exact=true`. Only the every-pass auxiliary check fails.
- Pass 1 auxiliary is exactly equal. Passes 2-3 differ in
  `BIPs_for_SIS-arXiv-v3-4.aux` with equal byte count 40,030 B.
- First difference is pass 2, line 445:
  `\newlabel{app:implementation@cref}{{[appendix][3][]C}{[1][28][]28}{}{}{}}`
  reference vs `[1][27][]28` native.
- The candidate PDF bytes are identical to the old pilot's 14468 output.

### 2611.14511 (article, 32 pages, 4 passes) - destination y/position

- Candidate PDF SHA-256
  `49e367b250ead84a250727f69d5c3a3296d365f81e0bf8359afe029a4bd43f78`,
  6,536,565 B (reference 6,537,910 B).
- All four auxiliary snapshots are exactly equal.
- First gate difference is document semantics: named-destination `number`
  values, for example `476.562` reference vs `477.342` native.
- First target difference is page 4 (4,723 tokens both sides).
- The candidate PDF bytes are identical to the old pilot's 14511 output.

### 2611.14514 (article, 55 pages, 3 passes) - destination y/position

- Candidate PDF SHA-256
  `11f758cb85c0599792deb9a1091ad6f897ade198bc05edeee39a0181889e4e89`,
  1,403,386 B (reference 1,403,540 B).
- All three auxiliary snapshots are exactly equal.
- First gate difference is document semantics: named-destination `number`
  values, for example `242.286` reference vs `243.453` native.
- First target difference is page 2 (2,603 reference tokens vs 2,597 native
  tokens).
- Unlike the other four, the current candidate PDF bytes differ from the old
  pilot output
  (`deb6a777f5ce73f9c4733c45f0d4f748db2b30b76384c7dfff8e165d849669c5`,
  1,403,388 B). The recorded first destination/target differences remain in
  the same class; no cause is claimed.

### 2611.14140 (article, 52 pages, 4 passes) - four glyph origins

- Candidate PDF SHA-256
  `905f1faba4fa117240706a1c8db8a6277be8771bd4a0d8dc8c4a2ad7dba25954`,
  616,777 B (reference 616,202 B).
- All four auxiliary snapshots are exactly equal.
- First gate difference is page 25: four glyph-position differences
  (`a`, `d`, `d`, `e`), each x-origin displacement
  **-0.01092529296875 bp**, zero y displacement. Page glyph counts are 2,714
  on both sides; `visual_exact=true` (144 dpi raster equal).
- First target difference is page 25 (6,866 reference tokens vs 6,868
  native tokens).
- The strict 0.001 bp tolerance remains unchanged; this is still a failure.
- The candidate PDF bytes are identical to the old pilot's 14140 output.

## Actual first blockers, ranked

These are first observed differences, not proven shared roots.

1. **Pagination/auxiliary class, 14492 (and 14468).** 14492 still has a
   paragraph page number in the TOC/auxiliary (`18` reference vs `17`
   native) with destination-coordinate and page-4 target differences.
   14468 isolates the auxiliary side: PDF gate and target pass exactly, but
   `cleveref` records page `28` reference vs `27` native on passes 2-3.
2. **Document-destination/position class, 14511 and 14514.** Destination y
   offsets remain (e.g. `476.562` vs `477.342`; `242.286` vs `243.453`),
   with target first differing on p4 and p2 respectively. 14511/14514
   auxiliary snapshots are exactly equal.
3. **Four sub-quantum glyph origins, 14140 (p25).** Same four glyphs and the
   same `-0.01092529296875 bp` x displacement as the old pilot; raster is
   exactly equal, but the strict 0.001 bp gate still fails.

No class is asserted to explain another. The old passing stage-3 cases and
the old 14032 crash were not used to rank these.

## Bounded diagnostic (14468 only)

One cheap diagnostic was extracted for the highest-isolation remaining class
(PDF gate+target pass, auxiliary-only difference). It reused the retained
auxiliary bytes; it did not rerun the engine or instrument counters.

- Exact first differing record: pass 2,
  `BIPs_for_SIS-arXiv-v3-4.aux` line 445,
  `app:implementation@cref` page `28` reference vs `27` native.
- Source context: `BIPs_for_SIS-arXiv-v3-4.tex:2144`,
  `\section{Details of numerical experiments}\label{app:implementation}`.
  Earlier source references to `app:implementation` are at lines 198, 1809
  and 2142.
- Only the first differing auxiliary text and the matching source label are
  recorded. No counter/write trace was captured; the root cause remains
  unknown and no same-root claim is made.

## Comparison with the old pilot

The old pilot (`f39f7c5`, pre-partial binary `3b0d9e81`) measured 5/11 full
passes, five differences and one 14032 crash. This recheck did not rerun the
five old passes or 14032. For the five differences:

- 14492, 14468, 14511 and 14140 produced byte-identical candidate PDFs to the
  old pilot; their first-difference classes and recorded values are unchanged.
- 14514 produced a different candidate PDF under the current engine (two
  bytes smaller), but the first destination/target differences remain in the
  same class.
- 14468 is still the cleanest residual: PDF gate and target pass, only
  auxiliary page numbers differ.

## Artifacts

Committed report artifacts:

- `docs/trial/STAGE3-RESIDUAL-RECHECK-2026-11-13.md`
- `docs/trial/stage3-residual-recheck-2026-11-13/run_residual_recheck.py`
- `docs/trial/stage3-residual-recheck-2026-11-13/run-lock.json`
- `docs/trial/stage3-residual-recheck-2026-11-13/preflight.json`
- `docs/trial/stage3-residual-recheck-2026-11-13/postflight.json`
- `docs/trial/stage3-residual-recheck-2026-11-13/results.json`
- `docs/trial/stage3-residual-recheck-2026-11-13/commands.sh`
- `docs/trial/stage3-residual-recheck-2026-11-13/SHA256SUMS` (excludes itself)

Raw evidence (outside git, 581 files, manifest excludes itself):

- `/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-residual-recheck-2026-11-13/`
- Per-case candidate/reference pass auxiliary bytes, logs, PDFs, compare
  reports, `diagnostic.json` for 14468, `run-lock.json`, `results.json`,
  `preflight.json`, `postflight.json`, `run.log`, `raw-sha256.txt`.

## Not claimed

- Not a 49-native-pass result, not a 100-document milestone, not a
  full-combined-corpus result and not a fresh staged acceptance.
- Not a reacceptance of the five old stage-3 passes; they were not rerun.
- Not a 14032 result; that case and its separate gate/aux/target status were
  left untouched.
- Not a performance measurement; campaign walltimes are not speed data.
- Not whole-PDF byte identity; `byte_equal` is informational only.
- No engine fix, comparer change, tolerance relaxation, counter
  instrumentation, source patch, package edit, forced break or format
  rebuild. No assumed same-root claim for the remaining classes.

## Hand-off

Branch: `t3/stage3-current-engine-recheck`, based at
`76a9802c9d20b61a46e88086c72116b4b8a4ce0a`. Author:
`Philip Howard <161447541+philip-how@users.noreply.github.com>`. This
report-only feature branch is committed and pushed to the own feature ref
only; no PR was created.
