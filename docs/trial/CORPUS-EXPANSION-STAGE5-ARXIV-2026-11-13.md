# Corpus expansion stage 5: real arXiv reference intake (2026-11-13)

Reference-only intake of the exact final 20 metadata-only IDs from the original
100-entry arXiv catalogue.  No native engine, format build, engine test, corpus
gate, target comparison or performance run was performed.  `native_status` is
`not_run` for all 20 selected IDs.  The current trial engine was background only
and was not used.

## Scope and provenance

- Actual UTC at start of this intake: `2026-11-13T15:09:30Z` (Friday, paid
  window open).  The initial stage-5 selection lock was written at
  `2026-11-13T15:14:12Z`; the final lock/results were written at
  `2026-11-13T15:24:28Z`; the last reference evidence write was at
  `2026-11-13T15:19:03Z`.
- Manager notes record the one-time pause at
  `2026-11-16T00:55:00.000Z`, scheduled task
  `75b3d8e5-e3ff-45ee-bf56-ee5278c612be`, bound to manager thread
  `c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47`.  The launch was outside the blocked
  paid windows.  No polling or manager wake was used.
- Worktree/feature: `/home/philip/.t3/worktrees/latex-rs/t3-ad438aa6`,
  branch `t3/stage5-arxiv-reference-corpus`, base `0def384`.
- Pinned reference: pdfLaTeX `3.141592653-2.6-1.40.29` (TeX Live 2026),
  binary `~/.TinyTeX/bin/x86_64-linux/pdftex`; measured SHA-256
  `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`,
  measured SHA-1 `2b535a32eafbb3c8f257dae63a74bd1335cecb25`.
- Reference command:
  `pdflatex -no-shell-escape -interaction=nonstopmode -halt-on-error
  -file-line-error -recorder -synctex=1 {main}`.
- Frozen environment: `SOURCE_DATE_EPOCH=946684800`,
  `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `openin_any=p`,
  `openout_any=p`, `TMPDIR=/var/tmp`.  Timeout 120 s, at least 2 and at most
  4 passes, convergence required.  BibTeX/makeindex only when the source
  requests them; no shell escape and no package install.
- Only report-local helper code was added.  No harness, engine, Cargo, vendor,
  normalizer, golden, script, package, source, PLAN or MANAGER-NOTES file was
  edited.  The harness surface (`crates`, `Cargo.toml`, `Cargo.lock`, `vendor`,
  `scripts`, `bench/texbench`) has zero diff from `0def384`.

## Selection and de-duplication

The original catalogue contains 100 arXiv metadata entries.  Stage 2, stage 3
and stage 4 each consumed 20 of the 80 metadata-only entries, leaving exactly
20 untouched IDs.  Stage 5 selects **all 20 of those remaining IDs**, before
any stage-5 source download or compilation.  This is an exhaustive remainder,
not a new catalogue search and not a subject subset.

Deduplication was checked against 91 previously locked IDs (stage 1, stage 2,
stage 3, stage 4 and class breadth), all 80 previously attempted arXiv IDs
(20 stage-1 classic, 20 stage-2, 20 stage-3, 20 stage-4), and the eight
original papers (`adam`, `attention`, `bert`, `gan`, `higgs`, `resnet`,
`ricci`, `shor`).  The stage-5 selection has zero overlap.

The exact selected IDs are:

`2611.13327`, `2611.13400`, `2611.13423`, `2611.13433`, `2611.13451`,
`2611.13460`, `2611.14244`, `2611.14252`, `2611.14309`, `2611.14325`,
`2611.14387`, `2611.14424`, `2611.14425`, `2611.14462`, `2611.14467`,
`2611.14491`, `2611.14493`, `2611.14504`, `2611.14505`, `2611.14508`.

Metadata-only remainder after this batch: **0**.  That statement is valid only
because all 20 selected IDs were actually consumed with an outcome: 11 ready,
7 unavailable and 2 excluded.  It does not mean 20 were ready, does not mean
the 100-entry catalogue is reference-ready, and is not a 100-document
milestone.

## Intake limits and source pinning

- Official source archives only: `https://arxiv.org/src/<revision>`; official
  metadata pages `https://arxiv.org/abs/<revision>`.
- Per-archive limit 20 MiB; aggregate compressed limit 100 MiB.
- Actual aggregate: **24,199,238 bytes** (23.08 MiB).  Largest archive:
  `2611.14504` at **9,822,039 bytes**.  No archive was skipped for either
  limit.
- 20 archives pinned; 19 TeX source trees extracted and tree-hashed.
  `2611.14252`'s official `/src` response is a PDF document, not a TeX archive
  (explicit `source_is_pdf_only_not_tex`, no source tree).
- `2611.13451` and `2611.13460` declare `xelatex` in `00README.json`; excluded
  plainly as `excluded_not_pdflatex` before any pdfLaTeX attempt.
- No source had an ambiguous multiple-main declaration, so no alternate main
  was invented.  Every prepared tree is byte/hash identical to its pristine
  source tree; no compile fixes, EPS conversions, Latin Modern injection or
  package installation occurred.

## Results

Status counts:

- selected: **20**
- downloaded: **20**
- archive pinned: **20**
- source tree pinned: **19**
- declared pdfLaTeX: **17**
- declared XeLaTeX/LuaLaTeX: **2** (`2611.13451`, `2611.13460`)
- reference-ready: **11**
- reference-unavailable: **7**
- excluded-not-pdflatex: **2**
- not-downloaded / limit-skipped: **0**
- reference compile not attempted: **3** (2 declared XeLaTeX, 1 PDF-only)
- native run: **0** (`native_status=not_run` for all 20)
- existing distinct reference-ready: **65** (8 original + 13 stage 1 +
  12 stage 2 + 5 class + 11 stage 3 + 16 stage 4); the five generated smoke
  fixtures remain separate and are not part of this count
- distinct reference-ready after this batch: **76** (65 + 11 new only; this is
  not 76 native passes, not a fresh combined corpus run and not a 100-document
  claim)

Ready cases cover **302 pages**, **33 reference passes**, **5 external-tool
invocations** and **184 warnings**; no ready case has a fatal log line.
Two cases needed 2 passes, seven needed 3 and two needed 4.  All converged
auxiliary files were captured; actual schedules are recorded, never assumed.

| ID / version | primary | date | archive B | main | declared | status | pages | passes | tools |
|---|---|---|---|---|---|---|---:|---:|---|
| `2611.13327v1` | stat.ME | 2026-11-09 | 961038 | main.tex | pdflatex | unavailable: missing_package | - | - | - |
| `2611.13400v1` | stat.AP | 2026-11-10 | 814803 | p31_paper2.tex | pdflatex | ready | 38 | 2 | - |
| `2611.13423v1` | stat.ME | 2026-11-10 | 218648 | main.tex | pdflatex | ready | 28 | 4 | bibtex |
| `2611.13433v1` | stat.ME | 2026-11-10 | 27054 | biv-glm.tex | pdflatex | ready | 25 | 4 | bibtex |
| `2611.13451v1` | stat.ME | 2026-11-10 | 432406 | wsc26threeflavorsNEWTemplate.tex | xelatex | excluded_not_pdflatex | - | - | - |
| `2611.13460v1` | stat.ME | 2026-11-10 | 146315 | templateArxiv.tex | xelatex | excluded_not_pdflatex | - | - | - |
| `2611.14244v1` | cs.CL | 2026-11-10 | 410049 | main.tex | pdflatex | unavailable: missing_font_encoding | - | - | - |
| `2611.14252v1` | cs.CL | 2026-11-10 | 601115 | - | none | unavailable: source_is_pdf_only_not_tex | - | - | - |
| `2611.14309v1` | cs.LG | 2026-11-10 | 881503 | acl_latex.tex | pdflatex | ready | 43 | 3 | - |
| `2611.14325v1` | cs.CL | 2026-11-10 | 104569 | main.tex | pdflatex | unavailable: missing_class | - | - | - |
| `2611.14387v1` | cs.CL | 2026-11-10 | 786009 | acl_latex.tex | pdflatex | ready | 22 | 3 | - |
| `2611.14424v1` | cs.LG | 2026-11-10 | 258185 | neurips_2026.tex | pdflatex | ready | 20 | 3 | bibtex |
| `2611.14425v1` | cs.LG | 2026-11-10 | 2016059 | Revised_Template.tex | pdflatex | ready | 5 | 3 | bibtex |
| `2611.14462v1` | cs.LG | 2026-11-10 | 243258 | main.tex | pdflatex | unavailable: missing_package | - | - | - |
| `2611.14467v1` | cs.LG | 2026-11-10 | 2051206 | paper.tex | pdflatex | unavailable: missing_package | - | - | - |
| `2611.14491v1` | cs.LG | 2026-11-10 | 1214292 | TimeSeek_TPAMI_arxiv.tex | pdflatex | unavailable: missing_class | - | - | - |
| `2611.14493v1` | cs.AI | 2026-11-10 | 289567 | main.tex | pdflatex | ready | 10 | 3 | - |
| `2611.14504v1` | cs.LG | 2026-11-10 | 9822039 | paper.tex | pdflatex | ready | 37 | 3 | bibtex |
| `2611.14505v1` | cs.LG | 2026-11-10 | 1120819 | main.tex | pdflatex | ready | 51 | 3 | - |
| `2611.14508v1` | cs.LG | 2026-11-10 | 1800304 | main.tex | pdflatex | ready | 23 | 2 | - |

### Unavailable / excluded details

- `2611.13327`: first actual error
  `! LaTeX Error: File 'stix.sty' not found.`  Classified `missing_package`;
  no installation or source fix.
- `2611.14244`: first actual error
  `Package fontenc Error: Encoding file 't2aenc.def' not found.`  Classified
  `missing_font_encoding`; no T2A package install or encoding substitution.
- `2611.14325`: first actual error
  `! LaTeX Error: File 'IEEEtran.cls' not found.`  Classified `missing_class`.
- `2611.14462`: first actual error
  `! LaTeX Error: File 'bbm.sty' not found.`  Classified `missing_package`.
- `2611.14467`: first actual error
  `! LaTeX Error: File 'bbm.sty' not found.`  Classified `missing_package`.
- `2611.14491`: first actual error
  `! LaTeX Error: File 'IEEEtran.cls' not found.`  Classified `missing_class`.
- `2611.14252`: official `/src` is a 31-page PDF (601,115 bytes), not a TeX
  archive.  No source tree exists to pin or compile; classified
  `source_is_pdf_only_not_tex`.
- `2611.13451` and `2611.13460`: declared `xelatex`, excluded plainly; no
  pdfLaTeX fallback and no compiler-failure claim.

No missing bibliography database, missing image or package-definition conflict
occurred in this batch.  The unavailable labels above are from the first
actual engine error, not from a pre-compile guess.

## Per-pass and external evidence

For every ready case the raw evidence contains:

- per-pass auxiliary files with exact bytes and SHA-256, plus a suffix-presence
  map (`.aux`, `.toc`, `.lof`, `.lot`, `.out`, `.bbl`, `.idx`, `.ind`,
  `.bcf`, `.nav`, `.snm`);
- the exact engine log per pass with bytes/SHA-256 and actual wall-clock
  start/finish timings;
- every BibTeX/makeindex invocation with argv, pass number, log bytes/hash and
  duration;
- external output bytes/hash snapshots after each pass (`.bbl`/`.ind`).

95 auxiliary-file records and 33 engine-pass logs were retained for the 11
ready cases.  All 5 external invocations were BibTeX at pass 1; durations
ranged 0.015730–0.016475 s.  No makeindex or Biber invocation was requested by
these sources.  Example (`2611.13433`): pass 1 `biv-glm.aux` 10,879 B, pass 2
13,139 B, pass 3–4 13,141 B; `biv-glm.bbl` 12,549 B in every snapshot, SHA-256
`9ad85e41bf0ddd9a3897d830dd99f1f12fba70d3cd1cd50829ee3854a3cd16ac`;
BibTeX log 156 B SHA-256
`748081cffd810dc6ac9ded95944affb3196fe359255678bb1c1300ccf5ecbfb6`; final PDF 462,522 B SHA-256
`b0ea9ce28b9c126d9d897f5da6b2c8f9035ecdd6d1e2e9fc92791a94c456060a`.

## Replay

The cheapest ready case `arxiv-2611.13433` was replayed once in a fresh cache
directory, not as a batch repeat:

- exact match: **true**
- schedule: 4 passes, all reproduced
- PDF: 462,522 B, SHA-256
  `b0ea9ce28b9c126d9d897f5da6b2c8f9035ecdd6d1e2e9fc92791a94c456060a`
- auxiliary hash map reproduced exactly (`biv-glm.aux`, `biv-glm.bbl`,
  `biv-glm.out`)
- external-output map and prepared-tree hash reproduced exactly
- replay record: raw cache
  `replay-20261113T151900Z/arxiv-2611.13433/replay.json`, SHA-256
  `7ffbd5ac563ba3cce75398d9de485448cc60ff53d27f989f1db00fcb08522da1`

## Evidence locations and hashes

- Report: `docs/trial/CORPUS-EXPANSION-STAGE5-ARXIV-2026-11-13.md`
- Lock/results/helper/commands:
  `docs/trial/corpus-expansion-stage5-arxiv-2026-11-13/`
  - `source-lock.json` SHA-256
    `82b11fbf6d5908bff81da28215b89e3631619d0613c29d74334ea403a0719ae2`
  - `reference-results.json` SHA-256
    `6591336a217442f36480609c9751296add962170fe30f8dda0a9834e84346bb6`
  - `commands.sh` SHA-256
    `fd4db3d0bae3c97e06e17225e67dc914a44a5ea4c27c87f94757f4163c88366b`
  - `reference_inventory.py` SHA-256
    `0ecb5317c8c4a9b00fc69c8052735179da656edb25ea15f06a361dd52c2fa3d2`
- Raw HOME cache:
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13/`
  (187 MiB, 1,577 files including the manifest).
- Raw manifest: `logs/raw-sha256.txt`, 1,576 entries, excludes itself.
  SHA-256 **`bd18bd90eeabfe5ebde44a797470dd4221bde0985d2bb359103a75eb6f4e782e`**.
  `sha256sum -c logs/raw-sha256.txt` passed after the final write.
- Previous stage-3 and stage-4 inventory bytes/locks/results/helpers were not
  modified.  Stage-4 hashes still match its report:
  `source-lock.json` `380f7d49dbde3faaf66653516adcff12273e1768b8791f2a244e21d6019dc04e`,
  `reference-results.json`
  `cacf732e865d0a0b8c67e9b685d27610ebc4f1f1b47efcc94e4c44126ad2ee48`,
  `reference_inventory.py`
  `3a0c051a515eb2cafe995b62770971c431d7dc949c510b18a721ce1805a144b0`.
  Stage-3 files also remain
  `cc331f384821d0fff714ca1f6330e3afb06faa2172f356f80f744357e7337f51`,
  `f3c9011d48c97abe6b166cf387a5dea67eb0ab16ea7fd8392af96c9c76f76732`,
  `f04ceb8ff1fe1f64acf0bb36155dc6934dd89f203d0f094a77f8e29279dffda5`.
- MANAGER-NOTES/PLAN, normalizer/golden data, package files and legacy trees
  were not touched.

## Appendix: full source pins

All source URLs are `https://arxiv.org/src/<revision>`; metadata URLs are
`https://arxiv.org/abs/<revision>`.  Tree hashes use the harness
`tree_digest` (names and bytes, symlink-free).  Prepared-tree hashes are
present only where a prepared copy was made; every such copy equals its
pristine source tree.

| revision | archive SHA-256 | source tree SHA-256 | prepared tree SHA-256 | main SHA-256 |
|---|---|---|---|---|
| 2611.13327v1 | 7714553e0e252ebad1c5a02a49686054b4609a7836afe8027739c4a8ff047df7 | 0d6d67d3ea52168bb121f3ee2d4f0eb7669ad0db6b4a5ab4ca48d71c5b6f3662 | 0d6d67d3ea52168bb121f3ee2d4f0eb7669ad0db6b4a5ab4ca48d71c5b6f3662 | 98e855a08496dff5035073307471b0bf36635f4a97e3bd95329bedd71dc0d152 |
| 2611.13400v1 | f99044a77e52da6540ff52bb9e4c382eafb5cdf3fc5f00ec06227430eda9e9e1 | 59cae0f49dbf6064f38addf954e57b8c86fb1276f26d9f965e9129b029454af7 | 59cae0f49dbf6064f38addf954e57b8c86fb1276f26d9f965e9129b029454af7 | da58cd4eea3957e3a529176b57135a7cdb40bfe493b14a92fe7dd398e409c802 |
| 2611.13423v1 | b0b18bbcde09b5bedc59cf0a2d260cbd5039535cdd9d59f5e3b2100caf7a6741 | 02b405139c2a96cea328877f83d594fad1b26613130430deb7fb6487308cd1a6 | 02b405139c2a96cea328877f83d594fad1b26613130430deb7fb6487308cd1a6 | eb92345c52f3c45345a0663d6ff80c21cb013782f927df896cf0d35479ed4db5 |
| 2611.13433v1 | 7b1a537d1bb6adc64b78ee81b3a6795c301d03a45b7128111a864d02176c3bac | 08792202c44111052d3e8c1eb4261452e2518c2d2c37cd4f3aefeff2094f7424 | 08792202c44111052d3e8c1eb4261452e2518c2d2c37cd4f3aefeff2094f7424 | d27af9993d77b2977027bc4e65f349df55d60ff91897305b6130c6f561e915ed |
| 2611.13451v1 | b8a8ff51e2d750e067b9b917d154de10a8d3a8c1089a9044cf7922ccc2c992be | 1d44a9c22c49cba13f9d7ec65c55cdc8a410c9820dbaee453f28f19918c34446 | - | ede8a99176ca14ccf03944c4675e253d080ec90279354db9cda13e50ac8b9342 |
| 2611.13460v1 | 55246dbcba4d8fd48149a057000e618dd0d3c535d0480a20f2ce0dd84c8830a3 | 7e44ae0e51e3b13c7d4868dc25e898cfbc28b8d4be12d68656bd1901e9482bf7 | - | 6f5629b3ac5cf88173cba0133c121f6cd78136c24a91e9ca2f6dccc2b00ec266 |
| 2611.14244v1 | 9d292154c1293726554fe1aac2345606ce15127effeab98121b32e5b61b963da | 76e352113cc5c6eb243dff5a70aedf2a9210488d875f5401d56939caceefc7e5 | 76e352113cc5c6eb243dff5a70aedf2a9210488d875f5401d56939caceefc7e5 | 1e20432f82ab87d86a9f9c6ba4ae5ffc708026e6098a7397450ce28a66b1d5b0 |
| 2611.14252v1 | 077d44d84e1927ade390a8b05029f8eb171303139a4371773637ea9e97fe925c | - | - | - |
| 2611.14309v1 | a7f991ccd97ecccb6346d4e46802d597da617db9b6118afc6107af984a7a45e1 | db6af300642abdcf2d14d6eaf45fc0d50beb7197acd4557e915a0301e6b18d1a | db6af300642abdcf2d14d6eaf45fc0d50beb7197acd4557e915a0301e6b18d1a | 51de3e90d1260335a69fa4b47f4c5604bcf11b744ede9d58e3102524486547fe |
| 2611.14325v1 | ff4dac07c2c2600d873ffb07c40a19aff507da17fe16927edbf92f0fa56e76e7 | dd321f2da2f3fedd41193bb11352a5eedad8c8aba090b6df81daee24b107d0a1 | dd321f2da2f3fedd41193bb11352a5eedad8c8aba090b6df81daee24b107d0a1 | 5e420fd26d37e4f7849847c497777601da1049454d6f9756bd39b46fe9b2e66b |
| 2611.14387v1 | e88baeff75d03241b0997e0c73281ddf288d31d2ff462c3744e34e973858098e | e507b87bb9b17cd515a96cba52a6f57050bb5a8dc4fca786102cafe4daa254df | e507b87bb9b17cd515a96cba52a6f57050bb5a8dc4fca786102cafe4daa254df | c557da35ebc3913674deede866c7146611455b2c3c58666a0b8d30405735f9c8 |
| 2611.14424v1 | 6fcb925651d94461d2da4112e8ce9487dda14d07bd8475e9d9025de8b8c1d83c | daa1d11ce3f38524f5a12d7b4332a88613937c9b8786a040be0a7bdbda59f4cc | daa1d11ce3f38524f5a12d7b4332a88613937c9b8786a040be0a7bdbda59f4cc | 7daa7440db796603804d5ec009d041a5944d77d79dbffcfbbca30da04653427f |
| 2611.14425v1 | 612541658261232e5da00e635c29aa00093e57eb26fd3b958f209cc24073fa0b | 822bac2637098f8251c317c947d09f94ef5f8f4814c2e9d4ad3b0a694a273fd0 | 822bac2637098f8251c317c947d09f94ef5f8f4814c2e9d4ad3b0a694a273fd0 | 3b5e48481670a6b4cd0a2df7eea68f3e0c2d464f4e595705f9b529ae23694b7a |
| 2611.14462v1 | 57222f801c9045e8565a52b33a6e4db4911dde80de19a19e5b6d12fa164f3386 | 228e810432418c6451709dfa358774709ef232b9b01845f5006f6be4f0c2ec12 | 228e810432418c6451709dfa358774709ef232b9b01845f5006f6be4f0c2ec12 | 7ebbb3e3a03a8a08ea0b10184a2444c5aed27a6e6a27e31d9262ee59521974fc |
| 2611.14467v1 | 65d337a3431bfeac1caa3b330a1f30087fcfaf485c8f6ea58632d373cd7c8f0a | a62b1b564a7bbba086068c21a3463bc497d0ff683c08045b1ddfacffb6d9ef4c | a62b1b564a7bbba086068c21a3463bc497d0ff683c08045b1ddfacffb6d9ef4c | 6303f3995bd24727e274fa28c83bb0f6fc4e947af413cfc2596c8c509420d49b |
| 2611.14491v1 | 09d9c88878aff2501723498bd6ed848a4647248df3f9b849f0a240af46f40449 | 3473e16d7503cb266f97697bc93e73c018ab3bedf9e6b796c3ccdf5e42e4d113 | 3473e16d7503cb266f97697bc93e73c018ab3bedf9e6b796c3ccdf5e42e4d113 | e9cc65f93952d5195f1677d2e0a6a9227730487d49b9976dc28c3481c257c15d |
| 2611.14493v1 | a9fd6419d5abc217fed56128a1837415cb8506cbbabb3f1af90807c4512579b5 | 4dee498adac68ab3481df45aa123437c86b5911edaf1153c72b6f71c8289ebaf | 4dee498adac68ab3481df45aa123437c86b5911edaf1153c72b6f71c8289ebaf | 420d00778d8595f9b287f65e72d6ccb866aa57bfa1c9d9958e06f14e4625c7c1 |
| 2611.14504v1 | 7d996ccd30dbc552fbb9e831c583f3d63739f1d7fc253ccde554a7831dc7368f | dd63a6481120cd49f8b77ef1c63bf66cdf0969d2ebf38e4ff4f320aec5cac251 | dd63a6481120cd49f8b77ef1c63bf66cdf0969d2ebf38e4ff4f320aec5cac251 | ed8f91595fd25587c97868c15dbd4f0ef18214ab66ccbf7c28ad0542106d37c5 |
| 2611.14505v1 | 1216bc67f44047a30e6f777c7c47ca61862dfdeb99a08fdf82be7f2140d00a3f | a0021ece75ceeaabf368c2947bfea8eef6c1f42fa95d9761f8356c37c0d1afdf | a0021ece75ceeaabf368c2947bfea8eef6c1f42fa95d9761f8356c37c0d1afdf | 2cebe0c265c40bf38236d3428297867f2f3b786e8ab21d94f84ed5bf24fcc67e |
| 2611.14508v1 | f4d21fa492541aa2c84688d035b42ff7d78b7372fa125e34a032fb137a692a46 | 0fc963274e094d19f2d5045530643b02e7a3fede5192c76578b01cebfc902152 | 0fc963274e094d19f2d5045530643b02e7a3fede5192c76578b01cebfc902152 | 6ab628f82f9abb01fbfce24d4578193abeba6dae31d646bf833b37a2415c413b |

Ready-case PDF and final-auxiliary hashes are in `reference-results.json` under
`cases[].pdf_sha256`, `cases[].auxiliary_final` and
`cases[].passes_detail[].auxiliary`; every one was re-verified after replay.

## Limits

This is a reference corpus intake, not a native conformance result.  The 11
new cases are reference-ready under the pinned pdfLaTeX only.  No claim is
made about native gate/target/aux equality, 100-document completion, or
performance.  The seven unavailable cases are source/package/encoding
limitations reported with their first actual error, not forced through with
patches, alternative fonts, installed packages or alternate main files.  The
two XeLaTeX-declared papers were not retried under pdfLaTeX.  All 20 selected
IDs have `native_status=not_run`.
