# Corpus class-breadth intake (2026-11-13)

Status: **reference-only intake, not milestone-4 acceptance and not a native
comparison.**  Eight new official class examples were selected; five compile
cleanly with the pinned reference and three are honestly
reference-unavailable.  The native engine was not run (`native_status =
not_run` for every selected item).  No engine, harness, Cargo, vendor,
normalizer, golden, PLAN, MANAGER-NOTES, package or paper file was changed.

## Scope and provenance

- Branch `t3/class-breadth-intake`, starting from main at
  `6787433` (`docs: resume Friday window with verified Monday pricing pause`).
  Author is Philip Howard `<161447541+philip-how@users.noreply.github.com>`.
- Reference: `pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026)`, kpathsea
  6.4.2, binary
  `/home/philip/.TinyTeX/bin/x86_64-linux/pdftex`, SHA-256
  `1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b`.
- Existing harness APIs were used unchanged:
  `texbench.prepare.prepare(..., variant="unmodified")` then
  `texbench.build.build(REFERENCE, ..., max_passes=4, run_tools=True)`.
  Command: `pdflatex -no-shell-escape -interaction=nonstopmode
  -halt-on-error -file-line-error -recorder -synctex=1 {main}`.
  Environment: `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`,
  `TZ=UTC`, `LC_ALL=C`, `openin_any=p`, `openout_any=p`,
  `TMPDIR=/var/tmp`.  Timeout 120 s, 2–4 passes, sequential oracle jobs.
- Local TinyTeX doc examples were inspected first.  Only the KOMA-Script
  documentation tree has published `.tex` examples installed; the other
  candidate classes had only their run-time class files.  Official CTAN
  package archives were therefore used for their documented examples.
  Staging copies only the published example and its own assets; the
  installed TeX Live class/style files are used.  The KOMA letter source is
  the installed TeX Live doc file (the CTAN package zip contains the
  prebuilt example PDFs but not those `.tex` files), so its archive-member
  field is null and its installed-file hash is pinned instead.
- No arXiv source was used.  Existing stage-1 Beamer conference talk,
  KOMA book remark-box and elsarticle template content were excluded, as
  were cosmetic variants of those examples.

## Selected examples (8)

All are distinct complete official published examples.  “Selected” means
attempted under the pinned reference, not accepted.  `tufte-handout` and
`tufte-book` are different classes from the same official Tufte-LaTeX
package; they are not theme variants.

| id | class | document family | official package (version / revision) | status |
|---|---|---|---|---|
| `ctan-memoir-trims` | memoir | long-form/book | memoir 3.8.4b / 77682 | ready |
| `ctan-moderncv-template` | moderncv | curriculum vitae | moderncv 2.6.1 / 79618 | unavailable |
| `ctan-europecv-template` | europecv | curriculum vitae | europecv 2025-05-14 / 79618 | ready |
| `ctan-tufte-handout` | tufte-handout | handout | tufte-latex 3.5.2 / 77682 | ready |
| `ctan-tufte-book` | tufte-book | book | tufte-latex 3.5.2 / 77682 | ready |
| `ctan-koma-scrlttr2-letter` | scrlttr2 | letter | koma-script 3.49.2 / 80700 | ready |
| `ctan-dinbrief-example` | dinbrief | letter | dinbrief 2000/03/02 / 79618 | unavailable |
| `ctan-g-brief2-example` | g-brief2 | letter | g-brief 4.0.3 / 77050 (installed `g-brief2.cls` reports v4.0.2) | unavailable |

`exam` 2.704 was inspected but is **inventory-only**: its archive contains
only `examdoc.tex`, an 8,874-line / 135-page manual.  It was not compiled,
to avoid a budget gamble on an enormous manual.

`akletter` 1.5i was downloaded and inspected (its example is a complete
official letter document), but it was omitted from the eight-item selection:
it is a third German letter class, `german.sty` is absent, and the batch
already has the KOMA and dinbrief/g-brief letter coverage.  It is a
downloaded/inspected archive, not a selected or ready example.

## Ready cases (5)

Pristine main input, `variant = unmodified`; prepared tree hash equals the
pinned source tree hash for every ready case.  Auxiliary state converged on
the last two passes, every pass's auxiliary bytes were saved, and the final
PDF was checked as a valid nonempty PDF with pages.

| id | pages | passes | external | final aux state SHA-256 |
|---|---:|---:|---|---|
| `ctan-memoir-trims` | 4 | 2 | none | `35c8136f62677589b70de26bac23096d6b5877a7d0e6cd1f55ced49ca7f363ea` |
| `ctan-europecv-template` | 2 | 2 | none | `9b669cbf852e19e958d5f8aa40496aa30c9788f6d6b97f3f11741cb6b457be43` |
| `ctan-tufte-handout` | 5 | 3 | BibTeX | `73c08f2765762ef8186cbdb96d0ad79e0802d58b09acb95e6a3f9fe5b65a9ab4` |
| `ctan-tufte-book` | 42 | 3 | BibTeX + makeindex | `108f00ac8ed5587aa9becbadd84046a31e3a640e74a7e9702e4d96b1026b20e7` |
| `ctan-koma-scrlttr2-letter` | 1 | 2 | none | `829f3698d1b40edf91b7aa741dee5c09174d8cca8dcc0af383968a21b754dc13` |

Totals: **54 pages, 12 reference passes, 3 external-tool runs, 5 PDFs
(750,626 bytes)**.  Selected per-case values (a trailing `…` marks a
prefix; the full value is in `source-lock.json`/`reference-results.json`):

```
ctan-memoir-trims
  main  c3cb309b524c062e7a623011ad563d9df61c126dc87ef4d6c8aad9d03f98c4df
  tree  a97aa547629b4e10...
  pdf   0fc6cbf46f860f3a8fb9cced89bb4676036ba5557c3284aef6b09136d02efbf1  (29,697 B)
ctan-europecv-template
  main  961be704f587dff0...
  tree  9cdd999e0a0fd36a...
  pdf   ad1946d0d2a46efbb17d5b8a77338a4f1c3a727c606e64aef658951882df56a6  (33,845 B)
ctan-tufte-handout
  main  379804c5ccf507a7c028092e9dafbfa9cb9414c6c3b0ba1b05379ef7bc036711
  tree  c6cb763d42df1190...
  pdf   f9507dff15fda0cedd018d6f9958a33eeedb1fe586f86c1c78f4df714c15b779  (223,434 B)
ctan-tufte-book
  main  16d1cf67deeb5de985e4b9c12c87efa05c8ea5b5c58a2425851036e65b4b4ce7
  tree  a888f1cdde2cf87a...
  pdf   c69277a6e0174e8028a73e322c1279a63b7bc34f6b6913abff914201562a2ba3  (444,592 B)
ctan-koma-scrlttr2-letter
  main  648bcf579ef1bbef...
  tree  aaeb13ee9b469998...
  pdf   7bad47cb2b41d2785eb39b4e7df717e185cd83fcad1c623034763d40c9aea83f  (19,058 B)
```

Full main/tree hashes, per-pass auxiliary file bytes and SHA-256 values, and
external-output bytes/hashes are in `source-lock.json` and
`reference-results.json`.  Exact engine-pass and BibTeX/makeindex wall times
are in each case's `timings` array.

### External outputs

- `ctan-tufte-handout`: BibTeX produced `sample-handout.bbl`, 814 bytes,
  SHA-256 `ba775432f2cc611e8f5dec655beb11626b3ca8fc171a5f4ac3635d60fe57c490`
  on pass 1; the same bytes were presented on passes 2–3.
- `ctan-tufte-book`: BibTeX produced `sample-book.bbl`, 1,341 bytes,
  `a40e0ed8f906b10e871ec32fd5f981ca5765c03c5018fdec41efc77ec1bd5c99`;
  makeindex produced `sample-book.ind`, 8,820 bytes,
  `b40cc2774f8706460efec5b02e4107d44e7bd55278bb82621d981c08d2458457`.
  Both were unchanged on later passes.
- `BibTeX 0.99e` and `makeindex` (TeX Live 2026) were available and used.
  `biber` is not installed; no selected ready case required it.

## Reference-unavailable (3, not native failures)

| id | class | reason | exact first failure |
|---|---|---|---|
| `ctan-moderncv-template` | moderncv | `missing_package_fontawesome6` | `! LaTeX Error: File 'fontawesome6.sty' not found.` |
| `ctan-dinbrief-example` | dinbrief | `missing_german_package` | `! LaTeX Error: File 'german.sty' not found.` |
| `ctan-g-brief2-example` | g-brief2 | `missing_babel_german` | `Package babel Error: Unknown option 'ngerman'` |

These are availability findings under the pinned profile.  No package was
installed, no macro was stubbed, no class was copied into the tree, and no
document was edited to force readiness.

## Availability limits / exclusions

- **IEEEtran**: `IEEEtran.cls` and `IEEEtran.bst` are not installed.  It was
  not downloaded or attempted; a missing class is reference-unavailable, not
  a reason to install it.
- **acmart / LLNCS / REVTeX / AAS / MNRAS**: class files are not installed and
  were not fetched.  No breadth credit is claimed.
- **exam**: inventory-only as explained above (135-page official manual).
- **letter.cls**: installed, but no small self-contained official published
  example was available locally; the LaTeX base documentation bundle was not
  downloaded just to manufacture one.
- **akletter**: downloaded and inspected; not selected (see above).
- Existing Beamer/KOMA-book/elsarticle examples and all existing stage-1/
  stage-2 ready documents were not rerun or recounted.

## Actual counts (this batch only)

| category | count |
|---|---:|
| official package archives downloaded + pinned | 9 |
| download bytes | 15,854,267 |
| selected official examples attempted | 8 |
| **reference-ready** | **5** |
| reference-unavailable | 3 |
| inventory-only (exam manual, not compiled) | 1 |
| native `not_run` | 8 |
| distinct ready classes | 5 (`memoir`, `tufte-handout`, `tufte-book`, `scrlttr2`, `europecv`) |
| ready pages | 54 |
| reference passes | 12 |
| external-tool runs | 3 |

The nine archives are under the 10-package / 50 MB caps.  The prior 33
reference-ready real documents (8 old papers + 13 stage-1 + 12 stage-2) were
not rerun; this batch adds five distinct class examples if the parent
combines them.  Sibling batch counts are not assumed.

## Reproducibility and retained evidence

- Raw cache (outside git):
  `/home/philip/.cache/latex-rs-build-tmp/corpus-class-breadth-2026-11-13/`
  with `downloads/`, `sources/`, `reference-work/<id>/{prepared,work}/`,
  every-pass aux bytes under `reference-work/<id>/pass-aux/pass-N/`,
  external outputs under `reference-work/<id>/external-outputs/pass-N/`,
  engine/BibTeX/makeindex logs, PDFs, and the replay directory.
- Every archive SHA-256 and every staged source tree/main hash was
  re-verified **after** all runs; no archive or source tree changed.
- Cheap replay of `ctan-memoir-trims` (4 pages, 2 passes, no external tool)
  in a fresh directory reproduced the pass count, final aux state and PDF
  SHA-256 exactly:
  `0fc6cbf46f860f3a8fb9cced89bb4676036ba5557c3284aef6b09136d02efbf1`.
- Raw manifest `logs/raw-sha256.txt`: **409 files**, manifest excludes
  itself, SHA-256
  `07011a69667f15d45aae9537dd875d2daefed3838d06cf3abc9355da517fc213`.

## Committed artifact hashes

| artifact | SHA-256 |
|---|---|
| `source-lock.json` | `f480e4c8fcbae28ba494285ae09b457f73354e00353ab8d840eaeb83a0998912` |
| `reference-results.json` | `b64f2e99b26c2ea7eff3ed48b583a0f4726b760d2c66d18c7aac8dbf7e4dc299` |
| `commands.sh` | `769839937df8d4df041a6e0124c00ad8fccdf1fc8b61a859258b58826eac1c97` |
| `reference_inventory.py` | `7fb3c91155fe7c097d3ba8eec70c7b9cdb0dcec8aa016c365c84d17f7bc179db` |

`source-lock.json` pins, per item: official package/source URL, package
version/revision/license, archive bytes/SHA-256, staged file bytes/SHA-256,
source tree hash, main TeX path/SHA-256, class/family/dependencies/features,
reference status/reason, pass schedule, PDF bytes/SHA-256, per-pass aux
bytes/hashes, external outputs/timing, and `native_status = not_run`.
`reference-results.json` retains every pass snapshot and external-output
artifact path needed for a later native replay.

## Not claimed

- Not a 100-document milestone, gate change, TRIP/e-TRIP result, performance
  result, or native-vs-reference comparison.
- No native binary, format or engine runtime was used.  No Rust build.
- No source patch, synthetic example, duplicate, theme variant, metadata-only
  entry, or generated smoke is counted ready.
- The held ligature candidate `1acef17` was not touched or approved; the user
  decision remains pending.
