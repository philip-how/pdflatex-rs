# Baseline: old engine, unmodified sources

First baseline run of the vendored harness on branch `vm-texbench`,
2026-11-07.

- Reference: pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026 / TinyTeX),
  `pdflatex -no-shell-escape -interaction=nonstopmode -halt-on-error
  -file-line-error -recorder -synctex=1 {main}`
- Candidate: `--candidate old`, i.e. `target/release/lrs build {main} -o {pdf}`
  built with `cargo build --release -p lrs-cli`
- Variant: `unmodified` (default; no lmodern injection, no source edits, no EPS
  conversion)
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
| gan | papers | - | - | fail | fail | fail | fail | no | reference_error |
| bert | papers | 3 | 16 | fail | fail | fail | fail | no | different |
| higgs | papers | - | - | fail | fail | fail | fail | no | reference_error |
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

## Reference errors in unmodified mode

Two papers cannot be compiled by the pinned pdfLaTeX from their pristine
sources because the current TeX Live packages conflict with the 2014-era
source:

- **gan**: `adversarial.tex` unconditionally `\newcommand`s `\theHalgorithm`,
  which current `algorithm.sty` already defines.
- **higgs**: `preprintcover.sty` loads `graphicx` inside a group, which current
  LaTeX rejects.

Both are exactly the compatibility edits that the labelled `--prepared` variant
applies. In unmodified mode they remain `reference_error` in the denominator,
as required by the plan's default-unmodified rule.

## Supplementary prepared-variant run

To show that the `--prepared` path works and that the two reference errors are
source-staging issues rather than oracle failures:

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
