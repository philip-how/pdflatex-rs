# Corpus expansion, stage 2 (2026-11-13)

Status: **reference-only intake.  Not milestone-4 acceptance and not a native
comparison.**  This stage downloads distinct official arXiv sources, pins
their bytes/trees, and reference-compiles the pristine main input with the
pinned pdfLaTeX.  The native engine is not run: every new case has
`native_status = not_run`.  No engine, harness, Cargo, vendor, normalizer,
golden, PLAN, MANAGER-NOTES or published-paper file is changed.

## Actual result

- **12 new distinct real documents are reference-ready and locked** (zero
  reference errors, PDF written, auxiliary files converged, per-pass aux
  hashes and external-tool outputs recorded).
- **20 new distinct arXiv IDs were downloaded and pinned.**  Three declare
  XeLaTeX in their official `00README.json` and are excluded from the
  pdfLaTeX target; 17 declared pdfLaTeX sources were attempted.
- Of the 17 pdfLaTeX attempts: **12 ready, 5 reference-unavailable** with
  recorded reasons.  No source was patched, no class/package was installed,
  and no document was forced to pass.
- Together with the existing 21 ready real documents (8 old papers + 13
  stage-1 additions), the distinct reference-ready real-document total is
  **33**, not 100.  The five generated smoke fixtures remain separate.

| stage | actual count |
|---|---:|
| stage-1 metadata inventory pool | 80 |
| new arXiv IDs downloaded + archive/tree pinned | 20 |
| declared `pdflatex` in official `00README.json` | 17 |
| pdfLaTeX reference attempts | 17 |
| **reference-ready (compiled, PDF, converged, aux pass)** | **12** |
| reference-unavailable (recorded, deferred) | 5 |
| excluded: declared XeLaTeX, not pdfLaTeX | 3 |
| inventory-only, prepared/compiled | 0 in this batch (60 of the 80 stage-1 metadata entries remain untouched) |
| native `not_run` | 20 |
| distinct reference-ready including the existing 21 | **33** |

Selection used only the stage-1 metadata inventory, not native outcomes: 20
distinct, version-stripped arXiv IDs from the five catalogued subject groups,
balanced across math.NT/math.CO/math.GR/math.CV, stat.ME/stat.ML,
eess.AS, cs.LG/cs.CV and cs.CL/cs.HC before compilation.  All stage-1
ready/attempted IDs were excluded regardless of version; no duplicate arXiv
ID, generated variant, minimal probe or synthetic source is counted.

## New reference-ready documents (12)

All are official arXiv source archives at the pinned revision, compiled with
the pristine main input (`variant = unmodified`; prepared tree hash equals
the source tree hash).

| id (arXiv) | subject | class | pages | passes | external | title |
|---|---|---:|---:|---:|---|---|
| 2611.14517v1 | math.CV | amsart | 80 | 3 | none | The closure of the nonreal roots of bounded-height polynomials is connected exactly at pronic heights |
| 2611.14465v1 | stat.ME | article | 19 | 3 | upstream `.bbl` | One Curve, Different Weights: AUC, the Brier Score, Decision-Weighted AUC, and the Policy Youden Index |
| 2611.14469v1 | cs.CV | article | 27 | 2 | upstream `.bbl` | C^2-Routing: Complementary Cropping and Compression for Efficient Vision-Language Inference |
| 2611.14480v1 | cs.CL | article | 6 | 4 | BibTeX | Pterodactyl: Pushing the Limits of Efficient Automated Translation Evaluation |
| 2611.14043v1 | eess.AS | article | 5 | 3 | BibTeX | ESDCodec: Ultra-Low Bitrate Speech Codec with Enhanced Semantic Disentanglement and Subband Decoding |
| 2611.14464v1 | math.GR | amsart | 14 | 2 | none | Progression-free sets in class 2 and arbitrary finite groups |
| 2611.14333v1 | cs.HC | article | 23 | 4 | BibTeX | AI Isn't Getting Dumber, We're Getting Pickier: Rising Standards in Human Evaluation of Large Language Models |
| 2611.14123v1 | math.NT | article | 24 | 3 | upstream `.bbl` | A generalized Vojta-Rémond inequality over adelic curves |
| 2611.14248v1 | math.CO | amsart | 30 | 2 | none | The zero-sum constant s_p* and inverse problem |
| 2611.14483v1 | cs.CL | article | 10 | 4 | BibTeX | Mechanistic Interpretability Needs a Logic of Inference |
| 2611.14125v1 | math.NT | article | 26 | 4 | BibTeX | Asymptotically good codes from Siegel modular varieties |
| 2611.14515v1 | cs.LG | article | 25 | 4 | BibTeX | AutoScaffold: AI-Guided Scaffolding for Reinforcement Learning of Language Models |

- **289 pages, 38 reference passes, 12 PDFs (8,302,345 bytes).**
- Six cases ran BibTeX; three used an upstream `.bbl` supplied by the
  archive; three need no bibliography tool.
- Dependency/style breadth includes `amsart`, `article`, official local
  styles (`cvpr`, `acl`, `PRIMEarxiv`, `neurips_2026`), `amsmath`/
  `mathtools`/`amsthm`, `booktabs`, `tabularx`/`longtable`, `algorithm2e`,
  `algpseudocode`, `hyperref`, `graphicx`, `microtype` and `natbib`.
- Source archives total **32,608,630 bytes**; largest archive **17,548,287
  bytes**.  Full cache including prepared/evidence trees is **153 MB**.
- This batch's ready classes are `article`/`amsart`; the recent-metadata
  sample was chosen before source inspection, so class breadth is narrower
  than its subject/dependency breadth.  The stage-1 book, beamer and
  elsarticle additions remain part of the 33-document total.  A later batch
  should add more classes if the inventory supports them; no new CTAN
  example was added here.

## Reference protocol and exact provenance

- Reference: **pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)**,
  kpathsea 6.4.2; `tlmgr` revision 80687 (2026-10-18).  Binary:
  `/home/philip/.TinyTeX/bin/x86_64-linux/pdflatex`; real path
  `/home/philip/.TinyTeX/bin/x86_64-linux/pdftex`; **SHA-256
  `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`**.
- Command: `pdflatex -no-shell-escape -interaction=nonstopmode
  -halt-on-error -file-line-error -recorder -synctex=1 {main}`.
- Effective environment on every invocation (set by the existing public
  `texbench.build.environment()`): `SOURCE_DATE_EPOCH=946684800`,
  `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `openin_any=p`,
  `openout_any=p`; `TMPDIR=/var/tmp`.
- Two to four passes, 120 s timeout, no `--shell-escape`.  BibTeX 0.99e /
  makeindex (TeX Live 2026) were available and used only when the document
  asked.  `biber` is not installed; no selected ready case required it.
- Existing public harness APIs were used unchanged:
  `texbench.prepare.prepare(..., variant="unmodified")` followed by
  `texbench.build.build(REFERENCE, ...)`.  No API, runner, gate or golden
  file changed.  Only the small report-local driver
  `reference_inventory.py` was added.
- All 12 prepared-tree hashes equal their pinned source-tree hashes.  No
  `lmodern` injection, no `--prepared` variant, no compile fix, no EPS
  staging and no source edit was applied.
- Independent audit on all 12: no `!`/fatal log lines, an
  `Output written on ...` line, matching PDF SHA-256, and
  `prepared_tree_sha256 == source_tree_sha256`.
- Cheap replay of `arxiv-2611.14043` (5 pages, 3 passes, BibTeX) in a fresh
  directory reproduced pass count, final aux SHA-256 and PDF SHA-256
  exactly: `7bd91105eddfd5539bc3197acd4281011a2343d472a28d64b83fe82fd8f81736`.

## Reference-unavailable (5, not native failures)

Pristine pinned sources failed in the reference; each is deferred without a
document patch.  These are availability/protocol findings, not engine bugs.

| id | class | reason | exact first failure |
|---|---|---|---|
| 2611.14486v1 | amsart | `missing_babel_french_language` | `Package babel Error: Unknown option 'french'` (babel-french locale absent) |
| 2611.14440v1 | article | `bibliography_style_conflict` | `Package natbib Error: Bibliography not compatible with author-year citations` |
| 2611.14003v1 | ieeeconf | `missing_bibtex_style` | BibTeX: `I couldn't open style file IEEEtran.bst` |
| 2611.14011v1 | article | `missing_package_bbm` | `LaTeX Error: File 'bbm.sty' not found` |
| 2611.13485v1 | article | `missing_package_bbm` | `LaTeX Error: File 'bbm.sty' not found` |

No broad TinyTeX install was attempted and the stage-1 ten
reference-unavailable cases were not revisited.

## Excluded from the pdfLaTeX target (3)

These are pinned/downloaded distinct real documents, but their official
`00README.json` declares **XeLaTeX**, so they were not prepared or compiled
for this pdfLaTeX corpus and are not counted ready or unavailable:

| id | class | declared compiler |
|---|---|---|
| 2611.14369v1 | article | xelatex |
| 2611.14399v1 | article | xelatex |
| 2611.14477v1 | article | xelatex |

## Immutable existing manifests and scope proof

- Branch `t3/expand-reference-corpus-stage2`, worktree
  `/home/philip/.t3/worktrees/latex-rs/t3-b8198a67`; author Philip Howard.
- Stage-1 `candidates.json`, `sources.lock.json`, `pilot.json`,
  `run_pilot.py` and report are unchanged; the 21 existing ready documents
  and five smoke fixtures were not rerun.
- Starting branch head: `38ee84253bc32d6e37cb6c47a728d28b64df3c79`.
  `git diff 38ee842..HEAD -- crates Cargo.toml Cargo.lock vendor scripts
  bench/texbench` is empty.  This branch adds only
  `docs/trial/CORPUS-EXPANSION-STAGE2-2026-11-13.md` and the small
  stage-2 manifest/helper directory.
- No native binary, format or engine runtime was used.  **No fresh engine
  SHA or runtime claim is made**; the stage-2 work is reference-only.
- Source/evidence cache (outside git):
  `/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13/`
  with `downloads/`, `sources/`, `reference-work/<id>/{prepared,work}/`,
  and `logs/`.

## Hash manifest

| artifact | SHA-256 |
|---|---|
| `source-lock.json` | `1ebae35c7f3a2e2d017c6c58636afbfddf446f784ff34064267b6034f8c34e14` |
| `reference-results.json` | `f691c42e360f584e3638fe7df965496bd4e50f54690a52227758661b50218d88` |
| `commands.sh` | `588d55d41f8e0270422999d8327fb7875c90c9abf145d65f6954ade1d47feeda` |
| `reference_inventory.py` | `392b2c0a1d428b5b932a83439d4ebe83610ba5e9275e95db87cce2f994fb4d48` |
| raw evidence manifest (`logs/raw-sha256.txt`, 1,125 files; manifest excludes itself) | `5572122262427e86d3c5799638bb6e0ab5dc00ce03d44492508ec07e73fa31c3` |

`source-lock.json` pins, per item: official source URL, arXiv ID/revision,
archive SHA-256 and byte count, source-tree SHA-256, main TeX path and
SHA-256, official license URL/identifier, primary subject, declared
compiler, class, dependencies, features, reference status/reason, pass
count, convergence, pages, PDF SHA-256, final aux SHA-256, per-pass aux
hashes, external commands/output hashes, and `native_status = not_run`.
`reference-results.json` retains the exact pass artifacts needed to replay
a future candidate.  All 20 archives and 20 source trees were re-verified
after processing.

## First dependency/protocol issues (not engine bugs)

1. TinyTeX here lacks `bbm.sty` (two sources) and `IEEEtran.bst` (one);
   both are recorded as reference-unavailable, not installed.
2. The installed Babel lacks the `french` option/locale used by one source.
3. One source combines author-year `natbib` expectations with a numerical
   `.bbl`/style; the reference stops on the mismatch.
4. `biber` is absent, so any future Biber-only source is reference-unavailable
   under this profile unless the tool is added deliberately.
5. Three of the twenty recent sources are XeLaTeX-only by official metadata;
   they are outside the pdfLaTeX target and were not counted.

## Not claimed

- Not a 100-document milestone, gate change, TRIP/e-TRIP result, performance
  result or native-vs-reference comparison.
- No native pilot, benchmark, Rust test/build or format rebuild was run.
- No document patch, synthetic example, variant, duplicate or metadata-only
  entry is counted ready.
- Of the 80 stage-1 metadata entries, 20 were downloaded here (12 became
  ready, 5 were reference-unavailable, 3 were declared XeLaTeX); the other
  60 remain untouched inventory.  This batch adds 12, for 33 distinct ready
  real documents total.

Manager verification: all 20 archive hashes and 1,125 raw artifact hashes
checked. Removed the manifest's self-entry and corrected the replay command
to exclude it; no source/reference output changed.
