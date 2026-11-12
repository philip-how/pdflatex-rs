# Existing-13 corpus checkpoint: 13/13 gate+target (2026-11-13)

Read-only diagnostic snapshot on an own worktree at source `f1be957`, using
the supplied fresh schema-32 format and the default `unmodified` variants
(plus only the recorded GAN/Higgs compile fixes). No engine, Cargo, vendor,
golden, normalizer, harness, package, paper, `PLAN.md` or
`MANAGER-NOTES.md` change was made. This is evidence for the existing
13-case harness, **not** the 100-document milestone, TRIP, whole-engine
conformance, or PDF-byte equality.

The earlier full-13 baseline was 4 gate passes. This campaign establishes
the current aggregate after the reviewed arithmetic/paragraph corrections.

## Source and environment identity

| Item | Value |
| --- | --- |
| runtime source | `f1be9576ade2ca5ba2aba64f4f5df52ee8cb86cd` — `merge: reviewed emergency-pass background and signed division corrections` |
| reviewed source parent | `170eddf83741ba6eceb14f371773e0c49fa224f1` — arithmetic/paragraph candidate previously reviewed GO |
| delta vs reviewed source | fixture comment in `crates/lrs-vm/tests/pdf/s1c-negative-divide.tex` plus docs only; no TeX-semantic code change |
| `origin/tex-engine-trial` | `f1be9576ade2ca5ba2aba64f4f5df52ee8cb86cd` (GitHub and local-origin via `git ls-remote`); equal to HEAD, descendant check clean |
| candidate binary | `target/release/lrs-vm`, 4,029,056 bytes, SHA-256 `1be3215aa5cc47af5e6c15e9cc11c4362ad5d33b7e66c2b15b4f388269f657e6` |
| format | `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`, 11,326,128 bytes, SHA-256 `32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d` (supplied fresh schema-32; not rebuilt) |
| reference | pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026), kpathsea 6.4.2 |
| harness | `bench/texbench` at `f1be957`, clean and unmodified; candidate adapter `vm` |
| Python stack | Python 3.13.7, PyMuPDF 1.26.7, Pillow 12.0.0, pikepdf 10.0.0, fontTools 4.60.1 |
| absent tools | `biber` and `synctex` are not installed; no selected case needs Biber or SyncTeX |
| frozen environment | `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`, `openin_any=p`, `openout_any=p` |

Build (one uninstrumented release build, `-j1`, artifacts on `/home`):

```sh
export PATH=$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH
TMPDIR=/home/philip/.cache/latex-rs-build-tmp cargo build --release -p lrs-vm -j1
```

The runtime tree and the built binary/format were unchanged before and after
the run; `git status` is clean apart from this report's tracked files.

## Pinned inputs

`bench/texbench` source extraction was verified offline with
`python3 -m texbench fetch`; no corpus or package download occurred.

```text
corpus/sources.lock.json   98feb5d0722631b237ea5299f45745058efdfadebf6a280dee462f3ffc9b22d8
corpus/compile-fixes.json  2a7c326751521bc6038bbaf6f7b5327416067497a5f25fe3c24520daccc4b3a0
corpus/papers.json         ca7d5e8f9ebf261b59d1e7dd8a16b5803eaa109f73e0c538fb1ee0eca68951ba

smoke fixtures (all five)  9f1ddbc68ba63a62f045669a5d3ffcace6458bd326a9823d4c7a2e2d43b54e24
attention                  9a62777186a9e618d6062e8f9c87db5830923a3e180b0b648384094a8e5ed77b
resnet                     3d64278cc81f0eb403fd42e4f55fecf2764184cd2ec022e298f13dc7f77d02c9
adam                       26dd6faf5d8ee1b39d0d313ce6605d5da53d0765fe10947d00ba70af2774dac5
gan (prepared tree)        8de81dec373bd96722247a9996ef030e458e82bab8b768e643dda45d05c839bf
bert                       da0df8f29d9f1487d870e5f4bbe9858c04a5c9cfb35f7a1467c0b9e775c615aa
higgs (prepared tree)      b47866bf2717814e119636475fea1fb95f6fe37a90c88f4ae4a9e22a6d68d933
shor                       9db3a95ff71fda579fb58d2dcda97e777b5286efdc060f57c8e5124247a8fbc1
ricci                      81399ddf3a13dad1fbaecb0b62ef799460da649b0aa1d8263384f8e55ee12246
```

The paper lock values are the committed `arxiv`/`tree_sha256` entries; the
`gan`/`higgs` prepared-tree hashes include their recorded compile fixes, and
Higgs includes the 15 staged EPS→PDF conversions applied identically to both
engines. No `--prepared` variant or `lmodern` injection was used.

## Campaign command and raw evidence

```sh
cd bench/texbench
PYTHONPATH=. python3 -m texbench run \
  --candidate vm --suite all \
  --format=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt \
  --output=/home/philip/Developer/latex-rs-artifacts/corpus-checkpoint-2026-11-13/raw/all \
  --timeout=120
```

Runs were sequential; no benchmark timing or profiling claim is made. The
reference determined the pass count and produced external outputs; the
candidate ran exactly the same pass count and received the same BibTeX bytes.
The gate used 144 dpi and the 0.001 bp pdfTeX position quantum.

Raw evidence (outside git):
`/home/philip/Developer/latex-rs-artifacts/corpus-checkpoint-2026-11-13/raw/`
with `all/report.json`, `report.html`, `junit.xml`, per-case
`reference/`, `candidate/`, `diff/`, `prepared/`, `all-run.log`, `build.log`,
and `all-attempt1-tmphome/` retained for the environment note below.

Key hashes:

```text
report.json  fa10e10bb6cc5009ee184800959c2479b6bc6dc65141054d33af6a6e213c8fa0
report.html  9058d1cd3bfa5b0943d5cf0e07d78c19b76a8074fc0584034a20326f290bdce0
junit.xml    63af9fdec695a38125b7a53dac1af47bdd8874e448610514f5635bd644d3d3e9
all-run.log  06b93b8f44934dac57fa4bf19b528f67fdce29f7fbd8f95c483a78b24f961bc5
build.log    b039666fe746172b5d48d26d15a0b257304c9e553e56bbc599f5425b06a3c27f
```

The tracked `artifact-manifest.sha256` hashes the report, logs, all 26 main
PDFs and all 62 per-pass engine logs (93 entries).

## Result matrix

`pages` is reference/candidate. `aux` is pass count / byte differences;
every pass was compared. `glyphs` and `tokens` are the paired reference and
candidate counts (they were equal on every page).

| Case | Suite | Variant | Passes | Pages | Gate | Target | Aux | Glyphs | Target tokens | Ref bytes | Cand bytes |
| --- | --- | --- | ---: | ---: | --- | --- | --- | ---: | ---: | ---: | ---: |
| text | smoke | unmodified | 2 | 1/1 | pass | pass | 2/0 | 511 | 341 | 115,302 | 121,608 |
| math | smoke | unmodified | 2 | 1/1 | pass | pass | 2/0 | 245 | 1,387 | 97,042 | 103,765 |
| layout | smoke | unmodified | 2 | 2/2 | pass | pass | 2/0 | 486 | 653 | 89,951 | 94,989 |
| graphics | smoke | unmodified | 2 | 1/1 | pass | pass | 2/0 | 143 | 554 | 33,687 | 36,804 |
| bibliography | smoke | unmodified | 3 | 1/1 | pass | pass | 3/0 | 324 | 212 | 43,016 | 44,992 |
| attention | papers | unmodified | 2 | 15/15 | pass | pass | 2/0 | 38,412 | 30,974 | 1,808,285 | 2,169,973 |
| resnet | papers | unmodified | 3 | 12/12 | pass | pass | 3/0 | 57,750 | 52,129 | 721,965 | 803,572 |
| adam | papers | unmodified | 2 | 15/15 | pass | pass | 2/0 | 40,439 | 649 | 535,005 | 572,565 |
| gan | papers | unmodified+compile-fix | 2 | 9/9 | pass | pass | 2/0 | 28,490 | 26,105 | 515,795 | 541,752 |
| bert | papers | unmodified | 3 | 16/16 | pass | pass | 3/0 | 62,169 | 45,925 | 678,779 | 770,285 |
| higgs | papers | unmodified+compile-fix | 3 | 41/41 | pass | pass | 3/0 | 179,921 | 198,463 | 607,099 | 764,770 |
| shor | papers | unmodified | 3 | 28/28 | pass | pass | 3/0 | 81,072 | 87,235 | 450,252 | 480,075 |
| ricci | papers | unmodified | 2 | 39/39 | pass | pass | 2/0 | 80,600 | 136,858 | 368,962 | 395,016 |

Totals: **31/31 reference passes**; **181/181 pages**; **13/13 gate**;
**13/13 target**; **31/31 auxiliary pass comparisons with 0 differences**;
**570,562 paired glyphs** and **581,485 paired normalized target tokens**.
`report.json` reports `complete: true`, `failed: 0`, `byte_identical_cases:
0`, and every case status `passed`. `junit.xml` has 0 failures. No invalid
PDF, missing PDF, non-zero engine exit, `!` error line, or fatal engine error
was accepted or observed; all 26 PDFs open with matching page counts.

Gate and target were evaluated independently: all document-level
`issues` lists are empty; every page has empty gate `details`/`counts`,
equal glyph counts, and `visual_exact`/`structure_exact` true at 144 dpi;
every target page is `identical` after decompression and whitespace
normalization. This covers page/media geometry, fonts, glyphs, paths/rules,
images/resources, annotations/links/widgets, outlines/catalog/Info,
labels and rasters. The only external tool invocation was BibTeX on pass 1
of `bibliography`; the candidate had no external tool invocations and
consumed the captured bytes.

All 26 PDFs have `CreationDate`/`ModDate` `D:20000101000000Z`, and layout/
ricci print `January 1, 2000` on both sides (source-date reset is correct).
Whole-file equality was 0/13 and sizes differ (candidate generally larger);
this is informational only, per PLAN (object numbering, compression,
subset tags and IDs are not goals).

### Environment note

The first launch used `TMPDIR=$HOME/.cache/latex-rs-build-tmp`, as in earlier
campaigns. Higgs EPS staging then failed inside `epstopdf`/Ghostscript:
Ubuntu's AppArmor `gs` profile permits temporary files in `/tmp` and
`/var/tmp` but denies extensionless temp names under `$HOME`
(`openat(... gs_XXXXXX, O_CREAT|O_EXCL) = EACCES`). No case result was
accepted from that attempt. The complete campaign was rerun with
`TMPDIR=/var/tmp`; no harness, source or case-specific change was made. The
first output is retained as `all-attempt1-tmphome/` for audit.

## Remaining boundaries

- This is the existing 13-case harness, not the PLAN milestone-4 100-document
  corpus. Whole-engine, TRIP, broad conformance and arbitrary-viewer equality
  are not claimed.
- PDF inspection is finite; the gate is strong but not a proof of equality.
- Target compares top-level page content streams. Nested form XObject streams
  (for example Adam's imported `pdfpages` pages, whose 15-page wrapper totals
  only 649 tokens) are covered by gate form/image resource checks and exact
  144 dpi rasters, not by recursive token equality.
- TeX warning text is not part of the gate. Candidate `converged` is false by
  design because the harness forces the reference pass count and does not run
  an extra candidate convergence pass.
- GAN/Higgs use recorded compile fixes; Higgs also needs staged EPS PDFs and a
  Ghostscript-writable `TMPDIR`.
- No timing or performance claim; the run was bounded at 120 s per engine
  invocation.

## Ranked next work

1. Use this exact source/format/checkpoint as the regression baseline for the
   next reviewed change; rerun only this campaign when engine semantics change.
2. For the real milestone exit, extend the corpus toward 100 documents with
   locked sources and identically applied compile fixes; breadth, not these 13
   cases, is the remaining gap.
3. If non-gated fidelity is prioritized, investigate nested-form recursive
   target comparison and warning parity; whole-file/compression differences
   remain explicitly informational and need no engine fix.
4. Keep `TMPDIR=/var/tmp` in the corpus runbook for Ghostscript/AppArmor
   reproducibility; no source change is indicated by this campaign.

## Reproducible helpers

- `docs/trial/CORPUS-CHECKPOINT-2026-11-13/commands.sh` — build and campaign
  commands.
- `docs/trial/CORPUS-CHECKPOINT-2026-11-13/artifact-manifest.sha256` — 93
  raw-artifact hashes. Verify from the raw root:
  `cd /home/philip/Developer/latex-rs-artifacts/corpus-checkpoint-2026-11-13/raw && sha256sum -c <absolute manifest path>`.
