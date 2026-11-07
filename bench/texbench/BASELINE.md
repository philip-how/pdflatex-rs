# Baseline: old engine, unmodified sources

First baseline run of the vendored harness on branch `vm-texbench`,
2026-11-07.

- Reference: pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026 / TinyTeX),
  `pdflatex -no-shell-escape -interaction=nonstopmode -halt-on-error
  -file-line-error -recorder -synctex=1 {main}`
- Candidate: `--candidate old`, i.e. `target/release/lrs build {main} -o {pdf}`
  built with `cargo build --release -p lrs-cli`
- Variant: `unmodified` (default; no lmodern injection).  Papers whose pristine
  sources cannot compile under the pinned pdfLaTeX get the recorded compile
  fixes from `corpus/compile-fixes.json` and are labelled
  `unmodified+compile-fix`; see below.
- Passes: reference-driven, stabilise at most 4; candidate forced to the
  reference count
- Gate raster: 144 dpi; position tolerance 0.001 bp (one `\pdfdecimaldigits=3`
  quantum)
- Command: `./run.sh run --candidate old --suite all --output
  results/baseline-unmodified-old`

## Results

| Case | Suite | Passes | Pages | Gate | Target | Near | Aux | Bytes | Status |
| --- | --- | ---: | ---: | --- | --- | --- | --- | --- | --- |
| text | smoke | 2 | 1 | fail | fail | pass | fail | no | different |
| math | smoke | 2 | 1 | fail | fail | pass | fail | no | different |
| layout | smoke | 2 | 2 | fail | fail | pass | fail | no | different |
| graphics | smoke | 2 | 1 | fail | fail | pass | fail | no | different |
| bibliography | smoke | 3 | 1 | fail | fail | pass | fail | no | different |
| attention | papers | 2 | 15 | fail | fail | fail | fail | no | different |
| resnet | papers | 3 | 12 | fail | fail | fail | fail | no | different |
| adam | papers | 2 | 15 | fail | fail | pass | fail | no | different |
| gan | papers | 2 | 9 | fail | fail | fail | fail | no | different |
| bert | papers | 3 | 16 | fail | fail | fail | fail | no | different |
| higgs | papers | 3 | 45 | fail | fail | fail | fail | no | different |
| shor | papers | 3 | 28 | fail | fail | fail | fail | no | different |
| ricci | papers | 2 | 39 | fail | fail | fail | fail | no | different |

Summary: **0/13 gate**, **0/13 target**, **6/13 near**, **0/13 auxiliary**,
**0/13 byte-identical**. `summary.perfect: false`.

This is the expected starting point, not a harness defect: the old pipeline is
a different typesetting model, so it fails glyph/font/position and page-content
comparison almost everywhere. The five smoke fixtures plus Adam are visually
near-identical at the 3/255 mean-error, 5 % changed-pixel level; the other
papers are not. The old engine does not emit `.aux`/`.toc`/`.out` files at all,
so the auxiliary gate fails on every case by construction.

## Compile fixes for source incompatibilities

Two papers cannot be compiled by the pinned pdfLaTeX from their pristine
sources because the current TeX Live packages conflict with the 2014-era
source.  Each gets the smallest recorded source fix that makes it compile,
applied identically to the reference and candidate trees and recorded in the
case result as `variant: unmodified+compile-fix` with the edit under
`preparation.compile_fixes`:

- **gan**: `adversarial.tex` unconditionally `\newcommand`s `\theHalgorithm`,
  which current `algorithm.sty` already defines.  The fix changes it to
  `\providecommand` so the package definition is kept.
- **higgs**: `preprintcover.sty` loads `graphicx` inside a group, which current
  LaTeX rejects.  The fix removes that redundant line; the main file already
  loads `graphicx`.
- **higgs assets**: the reference runs with `-no-shell-escape`, so `epstopdf`
  cannot convert the paper's 15 EPS figures.  The compile fix also stages the
  PDFs `epstopdf` would produce, identically for both engines.

Neither fix injects Latin Modern or changes the paper otherwise.  With them the
reference builds (gan 2 passes/9 pages, higgs 3 passes/45 pages); the old
candidate still fails the gate, as expected.  The old candidate baseline rows
for these two cases changed from `reference_error` to `different`.

A follow-up run produced these two rows, with the same candidate and settings:

`./run.sh run --candidate old --suite papers --cases gan higgs
--output results/compile-fix-old`

## Supplementary prepared-variant run

To show that the separate `--prepared` path still works independently of the
compile-fix mechanism:

`./run.sh run --candidate old --prepared --suite papers --cases gan higgs
--output results/baseline-prepared-old`

| Case | Passes | Pages | Gate | Target | Near | Aux | Bytes | Status |
| --- | ---: | ---: | --- | --- | --- | --- | --- | --- |
| gan | 2 | 9 | fail | fail | fail | fail | no | different |
| higgs | 3 | 45 | fail | fail | fail | fail | no | different |

The variant is recorded as `prepared` in both reports; it is never mixed with
the unmodified baseline.

## Evidence

The full reports (JSON/HTML/JUnit), per-pass aux snapshots, reference and
candidate build trees, and page artifacts are in
`bench/texbench/results/baseline-unmodified-old/` and
`bench/texbench/results/baseline-prepared-old/`. `results*/` is gitignored;
this file records the summary.
