# Corpus expansion stage 7: new real arXiv reference intake (2026-11-13)

Reference-only intake of **30 new SOURCE-intake IDs** selected before any
download or compile.  The batch combines the 10 untouched metadata-only
entries left unselected in stage 6's pinned official catalogue with 20 new
IDs from one fixed official arXiv API query.  No native engine, format build,
engine test, corpus gate, target comparison, performance run or review was
performed.  `native_status` is `not_run` for all 30 selected IDs.  The current
trial engine, format pins, other worktrees and delegates were not inspected or
used.

This report labels only a **reference-ready document count**.  It does not
claim 100-document engine acceptance, milestone parity, a fresh combined
corpus run, native pass counts or performance.  Existing `14505` remains RED,
`08149` remains NOVERDICT, and the font-6 scope exception is unchanged.

## Provenance and paid window

- Actual UTC at launch: **`2026-11-13T21:10:25Z`** (Friday; paid window open).
  `docs/trial/MANAGER-NOTES.md` and `docs/trial/PLAN.md` were read first.
  MANAGER-NOTES records the one-time pause at
  `2026-11-16T00:55:00.000Z`, scheduled task
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound to manager thread
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`.  The brief supplied that pause as
  freshly verified enabled/bound; no launch occurred inside a blocked paid
  window and the Monday hard stop remains in force.
- Worktree/feature: `/home/philip/.t3/worktrees/latex-rs/t3-a32e7d41`,
  branch `t3/stage7-arxiv-reference-intake`, base
  `5b8d6b4ca1b30d4506222410cf4e9c63fe5732d7` (current main).
- Pinned reference: pdfLaTeX `3.141592653-2.6-1.40.29` (TeX Live 2026),
  resolved binary `~/.TinyTeX/bin/x86_64-linux/pdftex`; measured SHA-256
  **`1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`**,
  measured SHA-1 `2b535a32eafbb3c8f257dae63a74bd1335cecb25`.
- Reference command:
  `pdflatex -no-shell-escape -interaction=nonstopmode -halt-on-error
  -file-line-error -recorder -synctex=1 {main}`.
- Frozen environment: `SOURCE_DATE_EPOCH=946684800`,
  `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `openin_any=p`,
  `openout_any=p`, `TMPDIR=/var/tmp`.  Timeout 120 s, 2–4 serial passes,
  convergence required.  BibTeX/makeindex/biber only if actually requested
  and already installed; no shell escape and no package install.
- Only report-local helper code was added.  `crates`, `Cargo.toml`,
  `Cargo.lock`, `vendor`, `scripts`, `bench/texbench`, normalizers, goldens,
  PASSING, packages, PLAN, MANAGER-NOTES and all prior locks/raw intakes have
  zero diff from this work.  The unchanged public
  `texbench.prepare.prepare(variant="unmodified")` and
  `texbench.build.build` APIs were used; no engine, harness or vendor code was
  edited.
- Only the 30 selected official `/src` archives and their official `/abs`
  metadata pages were downloaded.  There was no vendor/release download, no
  TeX Live upgrade and no package/tool install.

### Actual timeline and checkpoints

| UTC | event |
|---|---|
| `21:10:25Z` | launch, read manager notes/PLAN, confirmed branch/base |
| `21:14:57Z` | stage-7 30-ID metadata selection written |
| `21:15:12Z` | `source-lock.json` pre-registered before download |
| `21:15:17Z`–`21:15:40Z` | first fetch invocation, 9 IDs processed |
| `21:16:28Z`–`21:17:03Z` | remaining 21 IDs fetched |
| `21:17:09Z`–`21:17:44Z` | official abs metadata fetch + reclassify |
| `21:17:51Z`–`21:18:16Z` | 30-case reference compile run |
| `21:20:28Z` | one-case replay |
| `21:21:56Z` | final source-lock/results write |
| `21:22:31Z` | raw cache manifest generated and verified |
| report complete | `2026-11-13T21:25:27Z` (15 min 2 s elapsed) |

The first fetch invocation stopped on an unhandled HTTP 404 after 9 selected
IDs.  The report-local driver was then fixed to record HTTP/network failures
per selected ID and continue.  The first 9 selected statuses were
preserved; the remaining 21 IDs were fetched in a second bounded run.  The
one selected ID whose final official `/src` status is HTTP 404
(`2302.12767`) is recorded as `source_unavailable_official_src_http_404`; an
earlier 404 on `2401.00643` was transient and succeeded on the bounded retry.
No archive was invented.

## New catalogue and de-duplication

This is a **new source-intake batch**, not a recount of the original 100
records and not a recount of stage 6's 13 ready cases.  Selection was fixed
before any source download or compile and was metadata-only.

### Part A: 10 reused metadata-only entries

Stage 6's pinned official catalogue contains 40 metadata entries: 30 were
selected and 10 were left `selected=false`.  All 10 unselected entries are
reused here as part A.  This is an intentional overlap with **prior metadata
inventory**, not new metadata and not a prior source attempt.

Exact revisions:

`2304.10473v1`, `2302.02494v4`, `2302.06585v1`, `2302.04674v1`,
`2303.10207v1`, `2302.07105v1`, `2302.07641v1`, `2302.14852v5`,
`2302.08786v1`, `2302.12767v2`.

Stage-6 catalogue SHA-256:
`af9a7597581c270efea82e83d1ef5ace220db2811addba3faffd0ef7c6362cdd`.

### Part B: 20 new fixed-query entries

- Query: `cat:math.DG AND submittedDate:[202401010000 TO 202403312359]`
- Sort: `submittedDate` ascending; `start=0`; `max_results=60`
- Official endpoint:
  `http://export.arxiv.org/api/query?search_query=cat%3Amath.DG+AND+submittedDate%3A%5B202401010000+TO+202403312359%5D&start=0&max_results=60&sortBy=submittedDate&sortOrder=ascending`
- Pinned API response: **95,860 bytes**, SHA-256
  **`9fc53c55750bb2cd9cc9abef6e29b30f792865c5c1c89195bc8939a5966d58c8`**
  (API `updated` `2026-11-13T21:14:57Z`), 60 metadata entries returned.
- The first 20 new-distinct entries were selected once, before any source
  download.  No source inspection, archive size, availability, generated
  variant or compile outcome was used; no failure was replaced.

Exact revisions:

`2401.00643v1`, `2401.00709v2`, `2401.00720v2`, `2401.00780v2`,
`2401.00791v3`, `2401.00838v1`, `2401.00937v1`, `2401.00946v2`,
`2401.01034v1`, `2401.01129v2`, `2401.01153v1`, `2401.01338v2`,
`2401.01492v3`, `2401.01535v3`, `2401.01688v1`, `2401.01700v1`,
`2401.02003v1`, `2401.02010v2`, `2401.02060v1`, `2401.02087v3`.

The API query is category-scoped; official primary categories in this
selection include `math.DG`, `math-ph`, `gr-qc`, `math.AP`, `math.OC` and
`math.AG` as returned by arXiv.  No category was rewritten.

### De-duplication basis

De-duplication normalized every `arxiv-IDvN` to its version-stripped document
key and used every prior source lock/inventory, not only the 89 ready
documents:

- stage-1 lock: 23 items
- stage-2 lock: 20 items
- stage-3 lock: 20 items
- stage-4 lock: 20 items
- stage-5 lock: 20 items
- stage-6 lock: 30 items
- class-breadth lock: 8 official-class examples (4 distinct arXiv IDs)
- original 100-entry metadata catalogue (103 entries, 100 arXiv IDs)
- stage-6 full 40-entry metadata catalogue (including the 10 reused entries)
- original eight papers

Counts and hashes:

- prior **source-attempt** arXiv documents: **145**,
  set SHA-256 `7e43a40e2d71e4fde866b600bf9c2a27df137f17bcf39d5f022f7be2db6c62c0`
- prior **metadata-inventory** arXiv documents: **140**,
  set SHA-256 `487b3c45c7b87d80e3e330b6e1feb055dcd3ee790da31fbb354ef20abe3c8b54`
- prior **all-inventory** union: **155**,
  set SHA-256 `6496efcb5b1d7e5ce7f301c142fe7c391d3c01d56a9bfb08b58f8a23378a72fd`
- selected 30 set SHA-256:
  `cf5711be30b91308a567d50e679e4f7bcc83641b8dbcf500ffb7857fc7db980e`

Honest overlap accounting:

- selected overlap with prior **SOURCE attempts**: **0**.
- selected overlap with prior **metadata inventory**: **10** (all part A,
  intentional; these are not new metadata).
- selected overlap with prior all-inventory union: **10**.
- part B overlap with prior source attempts: **0**.
- part B overlap with prior metadata inventory: **0**.

The original 100-entry catalogue remains consumed/unchanged and is not
recounted.  Stage 6's 13 successful cases and its 827 raw reference hashes
are not recounted or rewritten.  The five generated smoke fixtures remain
separate and are not part of this count.

## Intake limits and source pinning

- 30 selected IDs; **29 archives pinned**; **27 TeX source trees extracted**.
- Compressed total: **5,581,772 bytes** (**5.32 MiB**, below the 100 MiB
  aggregate cap).  Largest archive: `2302.02494` at **2,172,901 bytes**
  (**2.07 MiB**, below the 20 MiB per-archive cap).
- Extracted total: **9,299,088 bytes** (**8.87 MiB**, far below the 2 GiB
  extracted-cache cap).
- Caps were enforced before download/extract; **0** selected IDs were
  limit-skipped.  No cap was forced or evaded.
- 30 official `/src` final statuses: 29 returned an archive, one returned HTTP
  404 (`2302.12767`); two of the 29 responses are PDF documents rather than TeX
  archives (`2304.10473`, `2302.02494`).  An earlier 404 on `2401.00643` was
  transient and succeeded on the bounded retry; it is not counted as a final
  unavailable source.
- 30 official `/abs` metadata pages were fetched; bytes/SHA-256, category
  and license are recorded per item in `source-lock.json`.
- 3 sources declared `pdflatex` in `00README.json` (`2401.01129`,
  `2401.01338`, `2401.01492`); no source declared XeLaTeX/LuaLaTeX, so no
  compiler exclusion was needed.  All other source trees had no README
  compiler declaration and were attempted with pdfLaTeX because they had a
  unique TeX toplevel.
- Every prepared tree is byte/hash identical to its pristine source tree
  (`variant=unmodified`); no compile fixes, replacements, EPS conversion,
  Latin Modern injection, source patch or alternate forced main.  Official
  source-owned `.bbl` files were allowed and are recorded separately.
- `texbench.build` runs the engine pass, then any requested external tool,
  then takes the auxiliary snapshot.  A generated `.bbl` is therefore not
  pretended to exist on pass 1; it appears only after the tool's associated
  pass and before that pass's snapshot.  No generated reference `.bbl` is
  used to seed a final reference aux/PDF.

## Results

Status accounting for all 30 selected IDs:

- selected: **30**
- downloaded / archive pinned: **29 / 29**
- source tree pinned: **27**
- declared pdfLaTeX: **3**
- declared XeLaTeX/LuaLaTeX: **0**
- reference compile attempted: **26**
- reference compile not attempted: **4** (2 PDF-only, 1 ambiguous main,
  1 official `/src` HTTP 404)
- reference-ready: **19**
- reference-unavailable: **11**
- excluded-not-pdflatex: **0**
- limit-skipped: **0**
- not-run: **0**
- native run: **0** (`native_status=not_run` for all 30)

Unavailable reasons (first actual reason; no retry, source fix or replacement):

| reason | count |
|---|---:|
| `source_is_pdf_only_not_tex` | 2 |
| `main_input_not_unique` | 1 |
| `source_unavailable_official_src_http_404` | 1 |
| `missing_package` | 6 |
| `source_compile_error` | 1 |

Distinct reference-ready count:

- existing real reference-ready before this batch: **89** (prior 76 plus
  stage-6 new 13; the five generated smoke fixtures remain separate).
- new distinct ready in this batch: **19**.
- distinct reference-ready after this batch: **108**.
- This reaches the **100 reference-ready document count** only.  It is
  **not** 100-document engine acceptance, not a native pass count, not a
  fresh combined corpus run and not a milestone/parity claim.  The raw
  reference PDFs total **510 pages**; that page count is not a native gate.
- No arbitrary 11-success target was forced.  All 19 ready cases came from
  the fixed 30-ID selection; the 11 unavailable cases were not replaced.

## Ready cases

All 19 ready cases have a nonempty valid PDF, zero `!`/`Fatal error` lines in
the final engine log, an `Output written on` line, and converged auxiliary
files.  Exit code alone was not used.

| ID / version | pages | passes | tools | warnings | source-owned .bbl |
|---|---:|---:|---:|---:|---|
| `2302.06585v1` | 14 | 2 | 0 | 93 | no |
| `2302.04674v1` | 22 | 3 | 0 | 9 | yes, `TEquation.bbl` |
| `2302.07105v1` | 5 | 2 | 0 | 0 | no |
| `2302.07641v1` | 12 | 2 | 0 | 3 | yes, `main.bbl` |
| `2302.14852v5` | 10 | 2 | 0 | 7 | no |
| `2302.08786v1` | 21 | 2 | 0 | 10 | no |
| `2401.00709v2` | 25 | 2 | 0 | 80 | no |
| `2401.00720v2` | 11 | 2 | 0 | 2 | no |
| `2401.00937v1` | 28 | 2 | 0 | 10 | yes, `precorn.bbl` |
| `2401.00946v2` | 17 | 3 | 0 | 11 | no |
| `2401.01034v1` | 15 | 3 | 0 | 1 | no |
| `2401.01129v2` | 22 | 3 | 1 | 3 | no (BibTeX-generated) |
| `2401.01153v1` | 21 | 3 | 0 | 6 | no |
| `2401.01338v2` | 45 | 3 | 0 | 76 | no |
| `2401.01535v3` | 44 | 3 | 0 | 12 | no |
| `2401.01700v1` | 28 | 2 | 0 | 1 | no |
| `2401.02003v1` | 90 | 2 | 0 | 90 | no |
| `2401.02010v2` | 27 | 3 | 0 | 12 | no |
| `2401.02060v1` | 53 | 3 | 0 | 34 | no |

Ready totals: **510 pages**, **47 reference passes**, **1 external tool
invocation**, **460 recorded warnings**.  Nine ready cases needed 3 passes;
the other ten needed 2.  No ready case requested makeindex or Biber.

The three source-owned `.bbl` hashes are:

- `2302.04674`: `TEquation.bbl`, 10,162 B,
  `f365aa073d278c0485fe792d2063fe6c3381e6340a905512f52e0c44f811d022`
- `2302.07641`: `main.bbl`, 9,376 B,
  `eef3da236769a89de47e9e5510414971e9b4b3c0ad956eb1806c42506b56e91f`
- `2401.00937`: `precorn.bbl`, 5,755 B,
  `a4f03be3c88215b36b9ce47faae0694aca1e1d364e13e57d681bc73caafae9ab`

`2401.01129` legitimately requested BibTeX.  The tool ran after pass 1 and
before the pass-1 auxiliary snapshot.  The generated `arXiv_version.bbl` is
**4,481 B**, SHA-256
`afc8d674ea3b8e9cffe8e1ef9cf44270a49dd39682207b2cd6a38d568e3ec629`,
and is present in the pass-1, pass-2 and pass-3 external-output snapshots.
It was never seeded into an earlier aux snapshot or the final PDF.

Warnings are recorded separately per case in `reference-results.json`
(`warnings_count` plus up to 20 exact warning lines).  They include Overfull
boxes, Underfull boxes, hyperref Unicode-string warnings and epstopdf
"shell escape not enabled" notices; none is a TeX error and none was hidden.

## Unavailable / excluded first reasons

| ID / version | status / reason | first actual reason |
|---|---|---|
| `2304.10473v1` | unavailable: `source_is_pdf_only_not_tex` | official `/src` is a 25-page PDF, not a TeX archive |
| `2302.02494v4` | unavailable: `source_is_pdf_only_not_tex` | official `/src` is a 21-page PDF, not a TeX archive |
| `2303.10207v1` | unavailable: `main_input_not_unique` | two toplevel candidates: `annalMathematics.tex` and `AnnalMathematics (Copy) (1)/annalMathematics.tex`; no alternate main invented |
| `2302.12767v2` | unavailable: `source_unavailable_official_src_http_404` | official arXiv `/src` returned HTTP 404 Not Found; no archive bytes written |
| `2401.00643v1` | unavailable: `missing_package` | `! LaTeX Error: File 'dsfont.sty' not found.` |
| `2401.00780v2` | unavailable: `source_compile_error` | `./sigma24-078.tex:260: Undefined control sequence.` (fatal; no output PDF) |
| `2401.00791v3` | unavailable: `missing_package` | `! LaTeX Error: File 'bbm.sty' not found.` |
| `2401.00838v1` | unavailable: `missing_package` | `! LaTeX Error: File 'mathabx.sty' not found.` |
| `2401.01492v3` | unavailable: `missing_package` | `! LaTeX Error: File 'dsfont.sty' not found.` |
| `2401.01688v1` | unavailable: `missing_package` | `! LaTeX Error: File 'dsfont.sty' not found.` |
| `2401.02087v3` | unavailable: `missing_package` | `! LaTeX Error: File 'dsfont.sty' not found.` |

No missing bibliography database, missing image, missing class, missing font
encoding, EPS-conversion requirement, package-definition conflict, XeLaTeX or
LuaLaTeX exclusion, or unresolved-reference failure occurred.  Unavailable
labels come from the first actual stored error, not a pre-compile guess.  No
package/tool was installed, no class/source was changed, no shell escape or
EPS conversion was enabled, and no alternate main was chosen.

## Per-pass and replay evidence

For every ready case the raw evidence retains:

- every pass's **all 11 auxiliary suffixes** (`.aux`, `.toc`, `.lof`, `.lot`,
  `.out`, `.bbl`, `.idx`, `.ind`, `.bcf`, `.nav`, `.snm`) as a presence map,
  plus exact bytes and SHA-256 for every present file;
- every engine log (bytes, SHA-256) and the exact wall-clock start, finish and
  duration of every engine invocation;
- every external-tool invocation with argv, pass number, log bytes/hash and
  duration, plus external-output snapshots keyed by pass number;
- source-owned `.bbl` provenance recorded separately;
- archive, extracted-tree, prepared-tree, main-input and PDF SHA-256 values.

Ready-case totals in the raw evidence: **47 engine-pass logs**, **87
auxiliary-file records**, **517 suffix-presence entries** (47 passes × 11
suffixes), **3 external-output snapshots** and **460 warnings**.  The exact
pass/tool schedule is in `reference-results.json` under
`cases[].passes_detail` and `cases[].external_commands`.

The first pass-artifact writer used the final work directory for the
presence booleans, which is not per-pass.  The presence maps were recomputed
from each stored per-pass auxiliary file set; only the booleans were
corrected, and all bytes/hashes were already per-pass and remained unchanged.
The independent audit then checked all 517 entries against the stored files.

Runtime proof: the selection was written at `21:14:57Z`; archive
fetch/extract ran `21:15:17Z`–`21:17:03Z`; abs metadata ran from `21:17:09Z`;
reference compilation ran `21:17:51Z`–`21:18:16Z`; the one-case replay ran at
`21:20:28Z`.  All timings are actual wall-clock values in the results JSON,
not estimates.

### One-case replay

The cheapest newly ready case in this batch, `arxiv-2302.07105`, was replayed
once in a fresh cache directory; the whole batch was not repeated and no old
stage case was rerun.

- exact match: **true**
- passes: **2**, tools: **0**
- archive match: true; source-tree match: true; prepared-tree match: true;
  pass schedule match: true; every auxiliary file's bytes/hash and all 11
  suffix-presence entries identical; external-output map identical; tool
  count/schedule identical.
- PDF: **204,423 B**, SHA-256
  `b67466d2bbdd1b1047a0515852c480cbf2dea3e2e2a41f46513e1ae49bf4fc69`
- Replay record:
  `replay-20261113T212028Z/arxiv-2302.07105/replay.json` in the raw cache,
  SHA-256
  `838e2e65cf4dee7878456b931264ecae3c705a385e521220bbd4f4388c8041c0`.

## Evidence locations and hashes

- Report: `docs/trial/CORPUS-EXPANSION-STAGE7-ARXIV-2026-11-13.md`
- Committed stage-7 directory:
  `docs/trial/corpus-expansion-stage7-arxiv-2026-11-13/`
  - `source-lock.json` SHA-256
    **`59ef57a1a57ca80e28fe8eee6e829804114266eaa9fd3d2705fea590413b227c`**
  - `reference-results.json` SHA-256
    **`dd0e0663166e4c26c4eda836be377b345b58abade22c6a1be4d19e5b962bded1`**
  - `commands.sh` SHA-256
    **`832e3b5c977fcb0104509a1f6948484b11b86f1cdf7dcd09ab39d3f6f9ac4273`**
  - `reference_inventory.py` SHA-256
    **`81682cde356883888a80dcba38274746450c408514e6793504806238f7c16f77`**
  - `new-catalogue-metadata.json` SHA-256
    **`f4c9b81a1751ef06d27b99d9db40da82ee23dd5491ae8cd1ec86e4116cd5d1b9`**
- Raw HOME cache:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage7-arxiv-2026-11-13/`
  (38 MiB, 611 files including the manifest).
- Raw manifest: `logs/raw-sha256.txt`, **610 entries**, excludes itself,
  SHA-256 **`ace2f5a2d2b38c0881465637abeeda0ab881375cb9b3b469cafbba7da97f49ac`**.
  `sha256sum -c logs/raw-sha256.txt` passed after the final write.
- Prior stage-1–6, class-breadth and original-catalogue locks/results/helpers
  were not modified.  Verified stage-6 committed hashes remain exactly:
  `source-lock.json` `d386771e...`, `reference-results.json` `c4269de3...`,
  `commands.sh` `893ac46b...`, `reference_inventory.py` `e4dab523...`,
  `new-catalogue-metadata.json` `af9a7597...`.  Stage-6 raw manifest remains
  `6ff26fec...` and stage-6 native-pilot raw manifest `ef944cb7...`.
- All 19 ready cases are recorded for a later native pilot with archive,
  source-tree, prepared-tree, main-input, PDF, per-pass aux/log and tool
  hashes.  Their `native_status` is `not_run`; no native gate is implied.

## Limits

This is a reference-only intake.  The 19 new cases are reference-ready under
the pinned pdfLaTeX only.  No claim is made about native gate/target/aux
equality, 100-document completion, 100-document engine acceptance, milestone
parity, performance, TRIP, allocator/matrix destinations, GitHub attribution
or any scope waiver.  The five generated smoke fixtures remain separate.
Existing `14505` remains RED; `08149` retains its inspection-budget NOVERDICT;
the font-6 exception is unchanged and applies only to font 6.  The 11
unavailable cases are source/package/encoding/HTTP limitations reported with
their first actual reason, not forced through with patches, alternative
fonts, installed packages or alternate main files.  Out-of-scope items named
in the brief (current engine 548/format pins, other worktrees/delegates,
manager closing case aux proof) were deliberately not inspected or used.

## Appendix: ready source pins

All source URLs are `https://arxiv.org/src/<revision>`; metadata URLs are
`https://arxiv.org/abs/<revision>`.  Tree hashes use the harness
`tree_digest` (names and bytes, symlink-free).  Prepared-tree hashes equal the
pristine tree hashes for every ready case and are recorded in
`reference-results.json`.

| revision | archive SHA-256 | source tree SHA-256 | PDF SHA-256 |
|---|---|---|---|
| `2302.06585v1` | 73c53352d28cdf46816951221a02024fe9de690b3da2c8133422683fc8d68a33 | db73b8d69728a31ed0daed105cb75bb5f7e99ec220f0e5ece33485458b6f9700 | 24e9aa249ab9fb3e656b136cb06a77ca2b82710b1c1c2d638bce5f133503b9c2 |
| `2302.04674v1` | 6110b9a7b5f87c88de328fa78aad217419fa646ac533571639cefea9dd4e2ea4 | 95bfba604d966d609883b18da6227b243af716e4891f842b375e1f5798a8e6e3 | 398345593bbd9ace2d908b1bc7f7cdbaa5d36b9f579b4da048a9ef87b9a3fc46 |
| `2302.07105v1` | 7fc3b5e734dce83e366f144f71f6204b9ad4ae64349d60152153f38bbfd3b904 | 62a2c331cb2fdb93e0738b78147a6851ba124a018c71fa1220d66c51a12796d9 | b67466d2bbdd1b1047a0515852c480cbf2dea3e2e2a41f46513e1ae49bf4fc69 |
| `2302.07641v1` | dd817008c89521b7f74991c7d8e7e971a7365653a8e97cf4cb27ba96d2d5b47c | fc9f1908b67eac189bb269bc55106d120a25e2bf50bc71cbeec7bf806d01085f | b5d8386d88aef7b21ec28bde0e82f719309ff98a6ce1c0f593e9995d7a57b213 |
| `2302.14852v5` | 03ea16c6b1a2831fb68fe3cc590bc11b3a0c04f5b110ad4c9b961806f0c44f87 | 5c94467ba83dc601f33a7fffe7fe97b0c67d3f973ba9b3671f92ca14f3b142d4 | b55bba1e04b8c4523a8887cc45849078de4c3f6b482dcef66006c8cc890809bd |
| `2302.08786v1` | b4ca034bdb47e0edfe44cf8ff2b0acdcc9daa8e9dda13f3b1661135f5ca64b98 | 7d67e371c3b7bbd0d5cdfbf0f39fc84efad8fba3d4d6b33d652e000ed3beaac5 | 66da2f08889cdf290e3bad194fd460e72a1173a7733098ac86be1397262489b2 |
| `2401.00709v2` | 701e8d186991c6489ad2a9db051e7d0d9ac88632bc78c7550b760d40362f62e4 | bab2b0248ec76079348832e77e249de836909cc66003ddd916628b8b501d437c | 7c1c9bde216d688f6a1a7c784f080e6825c1d89253b62905a7e5efc1ea4fde4d |
| `2401.00720v2` | e56c579c12d4ba767bc5dcc5299d06e6fb674c84dea343ca99a238c0432a72b0 | 34bf6cf94f60487711d010f610907422e432fe3d3838c3b8316956d956903bf7 | 996de8848ec3253f915c6d8acfab0c3c57cd25b144df1ee36514381921b5ab8f |
| `2401.00937v1` | 945b49219ff694f76fa94324d9b19566d1ea1f5e873c62d484ebd428c161057a | fb8ecdb287d5e8371f3feb210dbd8e66ccc881e598db4a55d769f4bf94e8cf12 | 2415ce018997c0bdf1cdc434489a40d9244af9cff193d3a833aca4df55a111a6 |
| `2401.00946v2` | a24d219c797bd9ab8b94eedcf3ffd6226a5a552c0286e7dee845d1f875e2ba91 | 3a9b2204deb235103f1d71697fa85dc6041de46ec5f74a2fd8afd2d9fe20f724 | 97e8485bcb37ab77a8e39b10914f6455764824fa481d5bc64d9bf4de6c1cf537 |
| `2401.01034v1` | df5d6f4637fa58843033a82edb8e07acd0162d9a14d6150c817fe2e09dd0fa24 | bdb7d6fc4aa2b2712c5cf92d36c884a95c6dc98db3c185983313354408d55d20 | 95d935a17814814406a5eb21581fe61b4cbe6169ad23233fc1f390043fbe2cd1 |
| `2401.01129v2` | 5c814fd478f74c4a7846538d23b2f7e3534afdda8bf3dbefae43d3e4334e7e36 | 7a78de524c898a7a965245ddc28f8e117d7b99d50533ff2188807ebf90c841a1 | a06d957550fb582b5f701ebe5ee378b163aa436d27fbc907cd5637f73ae25bb8 |
| `2401.01153v1` | 2cd58949ce5f68610f014ba0bce3837f09bf9938b96527e99d5fe0e1a0e424f2 | 084c8a7ba51715c22bbbb032d44f8478377032bf963a98dc55da76613bd54605 | 88012ecd51e22ce10d8f651a0b8ea1d716130fa8a0fdab46d805586cd3eb40d4 |
| `2401.01338v2` | 75b1013d9ccf8ebfd5e4d8f5a10469fc8c139d6f6165a74c62d135b3d6c14630 | 812ea65e10d4b8dab4ae16d76bd6845f892ba9568462d22a5bcfbfe683529df4 | 765ae1a88d273a93fa192499897f3c24deb1c47896f2e849580d7286ebc2e302 |
| `2401.01535v3` | 9813a8efb2e1271d1cde55de2724c116771243dd1f2d69b750abf0d3bc0b564d | 87a30728781094641bf3cc9d4132057d7cdce55c5cdb476f0308a0e0d944dd9a | eced22bfcb08758af3af9e657c9023f97893c12f76762d649563bd688f1b8249 |
| `2401.01700v1` | 0d742eccfd344fbb098bb0b51837a4d59db5f49fc99c395fb244f3bb63bbd223 | d68cb0b59872d81bc4a9536f68487f2b3b59b9ca3e60056f2e81638f8f98d2cb | 60f69ff7c13dbeee35c869ddb870dce80e7246d80a9cc87df376b56b4b36e0c8 |
| `2401.02003v1` | e06e9f247257e8dfcdc4c30840ee7fe63dd7a8320c3e2487c8ed9d67db3280ce | 868a65e6629270e452c12a17e5e81cb9737c4045bf677bf47613ea32884d6cc3 | feecf6516997f26b25474d0a06e642134a01da142465caa8a49f9bae4b550f4e |
| `2401.02010v2` | 44c0a505f8853ee1c6dc91778ad490d5dbbc825abfceb2dedf68dcf9ecde7dea | 026053404d290d5b094eb37baa60ac6e4e1a1f9055ea03780d01b69c3047e41a | 7d66687a4a648faada7fea62f18704ed3874ec707ac16574768255c8ff99bf4c |
| `2401.02060v1` | 58b9a51fa536ffba4c71bbdfe12ada5accdc3b2112f5ab8aff18d95586a8c534 | cc9cd7b7a1fdbd03bf1b7a398271ccc0cad27feeaa1e4ef7f9fb291f54100bf2 | 2ebc4dd2f859e426bfd24da6c56f2f4a1e351b116d992a1f3f2b89c4d88b1ee1 |

Archive/tree hashes for the 11 unavailable cases are in `source-lock.json`
and `reference-results.json`; no absent source was invented.
