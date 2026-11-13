# Corpus expansion stage 4: real arXiv reference intake (2026-11-13)

Reference-only intake.  No native engine, format build, engine test, corpus
gate, target comparison or performance run was performed.  `native_status` is
`not_run` for all 20 selected IDs.  The current trial engine
(`ac86d4e`, schema 33, 538/0/21) is background only and was not used.

## Scope and provenance

- Actual UTC at launch: `2026-11-13T13:58:40Z` (Friday, paid window open).
- Manager notes record the one-time pause at
  `2026-11-16T00:55:00.000Z`, scheduled task
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound to manager thread
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`.  The launch was outside the blocked
  paid windows.  No polling or manager wake was used.
- Worktree/feature: `/home/philip/.t3/worktrees/latex-rs/t3-a2b7a1de`,
  branch `t3/stage4-arxiv-reference-intake`, base `ac86d4e`.
- Pinned reference: pdfLaTeX `3.141592653-2.6-1.40.29` (TeX Live 2026),
  binary `~/.TinyTeX/bin/x86_64-linux/pdftex`, SHA-256
  `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`.
- Reference command:
  `pdflatex -no-shell-escape -interaction=nonstopmode -halt-on-error
  -file-line-error -recorder -synctex=1 {main}`.
- Frozen environment: `SOURCE_DATE_EPOCH=946684800`,
  `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `openin_any=p`,
  `openout_any=p`, `TMPDIR=/var/tmp`.  Timeout 120 s, at least 2 and at most
  4 passes, convergence required.  BibTeX/makeindex only when the source
  requests them; no shell escape and no package install.
- Only report-local helper code was added.  No harness, engine, Cargo,
  vendor, normalizer, golden, script or legacy file was edited.

## Selection and de-duplication

The stage-1 catalogue contains 100 arXiv metadata entries.  Stage 2 locked 20
of the 80 metadata-only entries and stage 3 locked 20 more; exactly 40
untouched metadata IDs remained.  Stage 4 selected exactly 20 of those 40
before any stage-4 source download or compilation:

- 8 number theory / algebraic geometry / combinatorics papers:
  `2611.14481`, `2611.14316`, `2611.14290`, `2611.14198`, `2611.14167`,
  `2611.14162`, `2611.14161`, `2611.14073`.
- 6 statistics papers: `2611.14463`, `2611.14428`, `2611.13962`,
  `2611.13754`, `2611.13657`, `2611.13492`.
- 6 speech/language/learning papers: `2611.14443`, `2611.14241`,
  `2611.14421`, `2611.14236`, `2611.14413`, `2611.13464`.

Deduplication was checked against 71 previously locked IDs (stage 1, stage 2,
stage 3 and class breadth), all 60 previously attempted arXiv IDs (20
stage-1 classic, 20 stage-2, 20 stage-3), and the eight original papers
(`adam`, `attention`, `bert`, `gan`, `higgs`, `resnet`, `ricci`, `shor`).
The stage-4 selection has zero overlap.  The remaining 20 untouched
metadata-only IDs are listed at the end; they are not counted as ready,
attempted or unavailable.

## Intake limits and source pinning

- Official source archives only: `https://arxiv.org/src/<id>v1`; official
  metadata pages `https://arxiv.org/abs/<id>v1`.
- Per-archive limit 20 MiB; aggregate compressed limit 100 MiB.
- Actual aggregate: **8,552,006 bytes** (8.16 MiB).  Largest archive:
  `2611.13464` at 4,186,058 bytes.  No archive was skipped for either limit.
- 20 archives pinned; 19 TeX source trees extracted and tree-hashed.
  `2611.14413`'s official `/src` response is a PDF document, not a TeX
  archive (explicit `source_is_pdf_only_not_tex`, no source tree).
- `2611.14428` has two declared top-level files (`main.tex`,
  `supplement.tex`); `find_main` correctly reports
  `main_input_not_unique`, so no source was patched and no reference compile
  was attempted.
- `2611.14161` declares `xelatex` in `00README.json`; excluded plainly as
  `excluded_not_pdflatex` before compile.
- Every archive, extracted source tree, prepared tree, per-pass auxiliary
  file, external output, log and PDF was hash-verified before and after the
  one replay.  Source and prepared trees are byte/hash identical; no compile
  fixes, EPS conversions or Latin Modern injection occurred.

## Results

Status counts:

- selected: **20**
- archive pinned: **20**
- source tree pinned: **19**
- declared pdfLaTeX: **18**
- declared XeLaTeX/LuaLaTeX: **1** (`2611.14161`)
- reference-ready: **16**
- reference-unavailable: **3**
- excluded-not-pdflatex: **1**
- not-downloaded / limit-skipped: **0**
- native run: **0** (`native_status=not_run` for all 20)
- existing distinct reference-ready: **49** (8 original + 13 stage 1 + 12
  stage 2 + 5 class + 11 stage 3); the five generated smoke fixtures remain
  separate and are not part of this count
- distinct reference-ready after this batch: **65** (49 + 16 new only; this is
  not 65 native passes)

Ready cases cover 352 pages, 45 reference passes, 7 BibTeX invocations and
114 warnings; no ready case has a fatal log line.  Six cases needed 2 passes,
seven needed 3 and three needed 4.  All converged auxiliary files were
captured; actual schedules are recorded, never assumed.

| ID / version | primary | date | archive B | main | declared | status | pages | passes | tools |
|---|---|---|---:|---|---|---|---:|---:|---|
| arxiv-2611.14481 / v1 | math.NT | 2026-11-10 | 11397 | main.tex | pdflatex | ready | 9 | 2 | - |
| arxiv-2611.14316 / v1 | math.CO | 2026-11-10 | 18256 | main.tex | pdflatex | ready | 18 | 2 | - |
| arxiv-2611.14290 / v1 | math.CO | 2026-11-10 | 14429 | main.tex | pdflatex | ready | 13 | 2 | - |
| arxiv-2611.14198 / v1 | math.NT | 2026-11-10 | 17055 | maximal_chebyshev_curves.tex | pdflatex | ready | 11 | 2 | - |
| arxiv-2611.14167 / v1 | math.NT | 2026-11-10 | 51881 | erdos-straus-34-mathematika.tex | pdflatex | ready | 36 | 3 | - |
| arxiv-2611.14162 / v1 | math.NT | 2026-11-10 | 32657 | PB-2q-2_arX1v.tex | pdflatex | ready | 26 | 2 | - |
| arxiv-2611.14161 / v1 | math.NT | 2026-11-10 | 50115 | sun_conjecture_1.tex | xelatex | excluded_not_pdflatex | - | - | - |
| arxiv-2611.14073 / v1 | math.NT | 2026-11-10 | 13122 | Hermitian_sub.tex | pdflatex | ready | 10 | 3 | - |
| arxiv-2611.14463 / v1 | stat.ML | 2026-11-10 | 206652 | master.tex | pdflatex | ready | 84 | 4 | bibtex |
| arxiv-2611.14428 / v1 | stat.ME | 2026-11-10 | 102208 | - | pdflatex | unavailable: main_input_not_unique | - | - | - |
| arxiv-2611.13962 / v1 | stat.AP | 2026-11-10 | 197345 | ms.tex | pdflatex | ready | 25 | 3 | - |
| arxiv-2611.13754 / v1 | stat.ME | 2026-11-10 | 571409 | main.tex | pdflatex | ready | 22 | 4 | bibtex |
| arxiv-2611.13657 / v1 | stat.ME | 2026-11-10 | 47286 | main.tex | pdflatex | ready | 33 | 4 | bibtex |
| arxiv-2611.13492 / v1 | stat.ME | 2026-11-10 | 707243 | main.tex | pdflatex | ready | 35 | 3 | bibtex |
| arxiv-2611.14443 / v1 | cs.SD | 2026-11-10 | 47904 | main.tex | pdflatex | ready | 6 | 3 | bibtex |
| arxiv-2611.14241 / v1 | cs.CL | 2026-11-10 | 359706 | main.tex | pdflatex | ready | 5 | 3 | bibtex |
| arxiv-2611.14421 / v1 | cs.SD | 2026-11-10 | 15314 | main.tex | pdflatex | ready | 9 | 2 | - |
| arxiv-2611.14236 / v1 | cs.CL | 2026-11-10 | 116401 | main.tex | pdflatex | unavailable: missing_package_or_class | - | - | - |
| arxiv-2611.14413 / v1 | cs.AI | 2026-11-10 | 1785568 | - | none | unavailable: source_is_pdf_only_not_tex | - | - | - |
| arxiv-2611.13464 / v1 | stat.ME | 2026-11-10 | 4186058 | main.tex | pdflatex | ready | 10 | 3 | bibtex |

### Unavailable / excluded details

- `2611.14428`: `main_input_not_unique`; `00README.json` declares both
  `main.tex` and `supplement.tex` as top-level.  Pristine source was retained;
  no alternate main was invented and nothing was patched.
- `2611.14236`: first actual error
  `! LaTeX Error: File 'ccicons.sty' not found.`  Classified
  `missing_package_or_class`; no package installation or compile fix.
- `2611.14413`: official `/src` is an 8-page PDF (1,785,568 bytes), not a
  TeX archive.  No source exists to pin or compile.
- `2611.14161`: declared `xelatex`, excluded plainly; no pdfLaTeX fallback.

## Per-pass and external evidence

For every ready case the raw evidence contains:

- per-pass auxiliary files with exact bytes and SHA-256, plus a suffix-presence
  map (`.aux`, `.toc`, `.lof`, `.lot`, `.out`, `.bbl`, `.idx`, `.ind`,
  `.bcf`, `.nav`, `.snm`);
- the exact engine log per pass with bytes/SHA-256 and actual wall-clock
  start/finish timings;
- every BibTeX/makeindex invocation with argv, pass number, log bytes/hash
  and duration;
- external output bytes/hash snapshots after each pass (`.bbl`/`.ind`).

110 auxiliary-file records and 45 engine-pass logs were retained for the 16
ready cases.  All 7 external invocations were BibTeX at pass 1; durations
ranged 0.015754–0.031919 s.  No makeindex or Biber invocation was requested by
these sources.  Example (`2611.14241`): pass 1 `main.aux` 4158 B, pass 2
4904 B, pass 3 4904 B; `main.bbl` 5694 B in every snapshot, SHA-256
`6ff4eaa75c151979648f338865f3ce2f63b8df9b0afc3024c47da489fdd08146`;
BibTeX log 140 B SHA-256
`39ed74032d765891d44355eed0b1a0d194e1ecc5c2e843e410e0ea4d542cde87`;
final PDF 356,966 B SHA-256
`0e8039ab9e0b7bed9672288cbf031d2f3a08cad30a28bfafbe6a9c2fef828dfb`.

## Replay

Cheapest ready case `arxiv-2611.14421` was replayed once in a fresh cache
directory, not as a batch repeat:

- exact match: **true**
- schedule: 2 passes, both reproduced
- PDF: 194,714 B, SHA-256
  `726490ff592f904949575adb82e8c86b525fe0217636baa5c847ff1f0f94934d`
- auxiliary hash map reproduced exactly (`main.aux`, `main.bbl`, `main.out`)
- external-output map and prepared-tree hash reproduced exactly
- replay record: raw cache
  `replay-20261113T140710Z/arxiv-2611.14421/replay.json`, SHA-256
  `92e09323eac661b6b5adfa6e1f3bb8e96827d331b55109e8a0bd2f5d4f27d0f0`

## Evidence locations and hashes

- Report: `docs/trial/CORPUS-EXPANSION-STAGE4-ARXIV-2026-11-13.md`
- Lock/results/helper/commands:
  `docs/trial/corpus-expansion-stage4-arxiv-2026-11-13/`
  - `source-lock.json` SHA-256
    `380f7d49dbde3faaf66653516adcff12273e1768b8791f2a244e21d6019dc04e`
  - `reference-results.json` SHA-256
    `cacf732e865d0a0b8c67e9b685d27610ebc4f1f1b47efcc94e4c44126ad2ee48`
  - `commands.sh` SHA-256
    `1ee349a83d35ee913606c2990189202489a5cd8e3b5ac07a02662a41d2589863`
  - `reference_inventory.py` SHA-256
    `3a0c051a515eb2cafe995b62770971c431d7dc949c510b18a721ce1805a144b0`
- Raw HOME cache:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage4-arxiv-2026-11-13/`
  (58 MiB, 791 files).
- Raw manifest: `logs/raw-sha256.txt`, 790 entries, excludes itself.
  SHA-256 **`ba4534dd7df2f2a139122a939d7346fc7a8844e4aca3bb37656be5149ef0c561`**.
  `sha256sum -c logs/raw-sha256.txt` passed after the final write.
- Previous stage-3 inventory bytes/locks/results/helper were not modified.
  Their repository files are unchanged: stage-3 `source-lock.json`
  `cc331f384821d0fff714ca1f6330e3afb06faa2172f356f80f744357e7337f51`,
  `reference-results.json`
  `f3c9011d48c97abe6b166cf387a5dea67eb0ab16ea7fd8392af96c9c76f76732`,
  `reference_inventory.py`
  `f04ceb8ff1fe1f64acf0bb36155dc6934dd89f203d0f094a77f8e29279dffda5`.
- Harness surface (`crates`, `Cargo.toml`, `Cargo.lock`, `vendor`, `scripts`,
  `bench/texbench`) has zero diff from `ac86d4e`.  MANAGER-NOTES/PLAN,
  normalizer/golden data and legacy trees were not touched.

## Appendix: full source pins

All source URLs are `https://arxiv.org/src/<revision>`; metadata URLs are
`https://arxiv.org/abs/<revision>`.  Tree hashes use the harness
`tree_digest` (names and bytes, symlink-free).

| revision | archive SHA-256 | source tree SHA-256 | main SHA-256 |
|---|---|---|---|
| 2611.14481v1 | 8bcb10069d0d5640e2d920f71f336a754569db9071bda4f3042306f052885000 | 473d3edda7b4ffa9c06240cba44eeaca5cd68c0827cb9716d2a9c44ae645cd47 | c385697a76e1cf24937ea8413da488d2fa82e3704354deb230887daa6ea03770 |
| 2611.14316v1 | ec05bcc6239670e7df7cbd0014ec05dc52f3ce8ba8b67833473a40e9ad4dc8d4 | 7535ef97e3378d4406f87e6c5c350de8a142d3f0560a6c1c0e21ca446aea4ace | a9b1179912c15ea80472776772af7f0869c81f8b243365bbf100df9f42c3d47a |
| 2611.14290v1 | cbd8340d1d2aeb3580d417ca3a23dff8eae79f8e6ffac27ffe1aba073eb73842 | 0fbeff93faa3295fb179ee1e45b0e9abceca5604f0c42bf9fd6f255365e61cc7 | 3c7915ec36a87bdc905f148f542bc539111c92b5db4bf37741d16f9f345dba86 |
| 2611.14198v1 | 21d70fe09e8141484660025ab66f971ab54f360aa2eb86d2e0527958962f8290 | da338c05cd1e20c92e8beacc3dc1ec04cc56744745c844767fa64d80b2f1fe3a | 16b0c149a0f39ef048efa43aab9a040fc272776b5c09f258f20d4c5d8d8bb28b |
| 2611.14167v1 | 017d2b77b5d2fcede807c3914431da0a13abeb8648b23da227924e01291e0d22 | d19c66207d09becfd55f0377b57e2ccd825f8d4449d8e04bd2da8e562847d275 | f514e221e9c8c84e8d9566ea48c4761334ad79872cbc3de664492af588b9ca46 |
| 2611.14162v1 | 268150a1a32b94d7209951b3bd50cf828fe9ace27b395ff4144ea9cbd1513fd1 | 9160811241d885b915d6f19c60d20b290aeec6c84246f78c988e42e2cbe01d5f | 30c476b40701c72c059a91d1418e3b760f8aee19abd286649238a215535a717a |
| 2611.14161v1 | 9f99c7a60c690e575349091cdfd35717f828978db94eafbcf404ba958d0521a6 | 36b6b7b406aefdb712f4e377f9e78e340b5ea33a2f3aef07988aed29b9fc0431 | cd4b7a7e2c70b4c12bd995b4b78cfece7c8c2493527301f0479804039c0a6ce5 |
| 2611.14073v1 | b705eb7fb43a7ee77f336ab323af0db1a1303b765adf682f60f9b83eed086fa7 | f18def894f5538a0daada7650e8f9038c8b127f914c8161d1553cb0a142d4062 | f940a422f7cac96059c4593458a8f1dcc7257d09689c40a06d0dd418b4552274 |
| 2611.14463v1 | fe25be59c4447379d25a82803afdf36e76a0ebdaa0aa4615ffbd6f59474ddd76 | 1e39ae7ee1ada1ca6e858cf355b014d6dda381557dbafa2b10df80a66943d1e9 | da8f80b9db50616a9b8fb3d6893aa76ae3e529f12702a6f111ac0abfe5c7e6a5 |
| 2611.14428v1 | de22546b8e414cdf51c6ca1bfe461bdcb9f505c39ea0a023dec85b5fb5bbb677 | dc090f834610bc6e358320b20e802bfecf25207354b82cc9279c87754a5777f4 | - |
| 2611.13962v1 | 5ce1eb66d2144477edb6452eabab506e49734a6767d3b71dfee66967c5df02fa | d96b58606580775ae7147fda8b413f088f28721ce085e422ba0ce330b5142cce | 5cd121a5e16703c52756391e768e61b796e584c93284249e8ddfd9242b5c0f09 |
| 2611.13754v1 | 5526c9f618138fa69c98d7bc4352fc29b0158e3a5866de5c917912a3f61f0e6b | c9f11adffd16ccb1c098552b1c5b59fdf39b37e12663fad46bbaca6abb7540ab | 71312238f7cbd220498b35e1da651c63130b8404d4db56af173d94f39248ba48 |
| 2611.13657v1 | b858e14bff65c9ba3f3d53507ffaf1cbd8a3d74474117499ef3121fadcc8be1f | ceacfffff94a678c5eb8d8476d86a509640ec7e81baca6b4206125fc33abfc1e | 2687bdef5278126e6fa6d7a0137a853bedcf006adb7fdafbff347b424bbbec81 |
| 2611.13492v1 | 874b3f6f196d2ee72cd360a30e72885bf1432eb6a8de9306f7bb61d714fc39c4 | 02a3331821691117081a9a1ec53c32d1895937421c626792425866d119a1d1fe | 8bf30fb2fea5b0865f7865681d6b9fd6bc06344480e4670bcce9f9b2f165b74b |
| 2611.14443v1 | 8c142b1ba27d567c75c9a1b0d6a563f0370782515fba79a7d5f613fcbd5be1af | 7c273a06797a3be28fc9a68d982a120ed5a5bfbabfba296dea6eaae86955355a | 59e8462fff4d5b51d8915ad81d0954a449a9ea357208c390d4fc70dccea5c13b |
| 2611.14241v1 | ea927a7f329703551d7fde317fc1a03db264fff0ba60d8addc87617a4d68f162 | 9499586669bb9c03d8b0fd3fdba11098d1be236cd9f772d74b08a46c4cb3c390 | 317006edaa9cad2a6fbb88bd9509353a9e44e7ffbb44c72724488f105da0d8c6 |
| 2611.14421v1 | 4a673e310538901310baf515cfe155b8955dd54ff4a5eb17796414598d258a10 | 1e610af6f87f655c2dc7e7eb47a1f5b326282398eee81d04ba473ef0d6963a34 | cde996f91c50a405385608cc98b5062a6383708e9df3bc96c285e93c707a8b71 |
| 2611.14236v1 | 858693aae90c1db231f60897470997acd2e19a9b8f913419ac8d46f632eec9a8 | e2c31f19fb504da2b298922f463c6c3bba999b1531b5fa5e6bf927b09b4a8ec4 | 12af0e74e0172829dc8610ca8fb26e7bcdfbc544c6054ac4a03d41d7bf79effb |
| 2611.14413v1 | 32552249ee09a92ece305f292d46098f57d8876924ab13c0e89ec9f5ef30a81b | - | - |
| 2611.13464v1 | afe9e1984766b8428b5493d1de39840e32d113be1f81e170f0388458621f15ed | 092c4422656eeceb9f656d93f6c285a5bb6b53e9bdc1b5605f3be3f8bf7a2b7d | c69bbf3ca98dea6d9d57d32b0a7665953b67e397e4815260f51f24ebbdca53c5 |

Ready-case PDF and final-auxiliary hashes are in `reference-results.json`
under `cases[].pdf_sha256`, `cases[].auxiliary_final` and
`cases[].passes_detail[].auxiliary`; every one was re-verified after replay.

## Remaining metadata-only IDs (not attempted here)

`2611.14508`, `2611.14505`, `2611.14504`, `2611.14493`, `2611.14491`,
`2611.14467`, `2611.14462`, `2611.14425`, `2611.14424`, `2611.14387`,
`2611.14325`, `2611.14309`, `2611.14252`, `2611.14244`, `2611.13460`,
`2611.13451`, `2611.13433`, `2611.13423`, `2611.13400`, `2611.13327`.

These remain metadata-only.  They are not counted as ready, unavailable,
downloaded or attempted, and no status was reinterpreted.

## Limits

This is a reference corpus intake, not a native conformance result.  The 16
new cases are reference-ready under the pinned pdfLaTeX only.  No claim is
made about native gate/target/aux equality, 100-document completion, or
performance.  The three unavailable cases are source/package limitations
reported with their first actual error, not forced through with patches,
alternative fonts or installed packages.  The original GAN/Higgs compile-fix
labels were not used as permission to edit any paper.
