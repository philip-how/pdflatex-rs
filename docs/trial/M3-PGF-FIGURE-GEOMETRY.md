# M3 PGF figure geometry: negative-divisor division sign

Status: source fix, pinned trace and PDF regressions, current-paper
evidence, 2026-11-13.  Branch `t3/fix-bert-figure-geometry`, base
`a7eac4d` (paragraph emergency-stretch correction merged).

## Root

`tex.web` §454 `x_over_n` says: if `n < 0`, negate `x` and `n` and set
`negative`; divide; then negate `remainder` only.  Negating the dividend
is what keeps the quotient's sign.  `crates/lrs-vm/src/arith.rs` instead
made only the divisor positive and negated the remainder, so every
negative-divisor `\divide` produced the positive quotient.

The BERT page-16 figure is a `pgfplots` axis.  PGF's
`\pgfmathreciprocal@` calls `\divide` with a negative integer when the
axis normal or matrix element is negative; PGF then solves the
two-equation border-anchor system in `\pgfutilsolvetwotwoleq`.  The wrong
sign flipped that system's root, so the rotated ylabel was anchored on
the wrong side and the picture's bounding box grew 11.22688 pt too little
on the left.

## First divergence (TeX, before shipout)

Minimal pair `bert-fig-min.tex` + `steps_ablation_fig.tex`
(`/home/philip/Developer/latex-rs-artifacts/linebreak-emergency-2026-11-13/residual/`),
one `\showbox` of the tikzpicture hbox:

    reference: \hbox(133.25493+0.0)x202.63788, first \glue 26.69833
    candidate: \hbox(133.25493+0.0)x191.411,   first \glue 15.47145

The first differing intermediate value is the PGF border-anchor solve
for the y axis:

    matrix {{0.0}{1.00017}{-1.0}{0.0}}, rhs {{0.0}{-6.94531}}
    reference result {6.94531}{0.0}  -> anchor y -5.36504pt
    candidate result {-6.94531}{0.0} -> anchor y  8.52559pt

The next level down is `\pgfmathreciprocal@{ -1.0 }`: pdfTeX `-1.0`,
candidate `1.0`.  Direct primitive probe: `1pt \divide -1` is `-1.0pt`
in pdfTeX and `1.0pt` in the candidate.  So the first divergence is
`x_over_n`, not a PDF literal, `set_origin`, graphics state or text
transform bug.

## Fix

`x_over_n` now follows §454 exactly: negate the dividend and divisor
when the divisor is negative, keep the quotient, and negate only the
final remainder.  All engine callers that divide by positive constants
are unchanged; `\divide` uses this routine for integers, dimensions,
glue and muskip components.  No PDF-backend change, no new
primitive, no schema/DTO change.

## Regressions

- `crates/lrs-vm/tests/trace/19-arithmetic-negative-divide.tex/.log`
  (oracle, added to `PASSING`): negative divisor on count, dimen and skip
  values, with ordinary positive-divisor neighbours.  Pre-fix
  it differs exactly on the negative-divisor quotients.
- `crates/lrs-vm/tests/pdf/s1c-negative-divide.tex` +
  `tests/pdf/oracle/s1c-negative-divide.pdf`, tested by
  `negative_divisor_keeps_quotient_sign_in_page_geometry`: painted rules
  at `-10pt`, `+10pt` and `+4.5pt` positions derived from `\divide`.
  Pre-fix the negative-quotient rule lands at `+10pt` and the PDF gate
  fails.

Existing fixtures and oracles are unchanged.

## Paper evidence (fixed binary, pinned unmodified sources, schema 32)

- BERT `1810.04805v2`: 16/16 pages strict gate and target streams,
  3 passes, every-pass aux byte-identical, zero TeX errors.  The
  page-16 figure-5 picture and rotated ylabel now match exactly.
- ResNet `1512.03385v1`: 12/12 pages strict gate and target, 3 passes,
  every-pass aux byte-identical, zero errors.
- Attention `1706.03762v7`: 15/15 pages strict gate and target, 2
  passes, every-pass aux byte-identical, zero errors.

Reports: `/home/philip/.cache/latex-rs-build-tmp/bertfig-fixed/` and
`bertfig-controls/`.  Minimal pair gate/target match is
`/home/philip/.cache/latex-rs-build-tmp/bertfig-fixed` plus
`/tmp/opencode/bertfig/cmp2`.

Full `cargo test -j1 -p lrs-vm -p lrs-kpse` at source head `7327f05`:
493 passed, 0 failed, 17 ignored; 338 gated traces including the new one
and format reload.  The current head `f91a350` is a docs-only delta
(this file) after that run.  Log
`/home/philip/.cache/latex-rs-build-tmp/bertfig-full.log`.

## Limits

This fixes the generic §454 sign path and the observed BERT figure.  It
is not a claim of all-graphics or whole-PGF parity: no other figure class
or paper was re-baselined, and the ResNet/Attention runs are the existing
selected controls only.  No schema change; the fresh schema-32 format
`.../lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt` (11326128 B, SHA-256
`32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`)
is reused unchanged.

## Focused independent review

Completed HIGH GO for170eddf: both source corrections agree with WEB.
Four fresh trace comparisons, arithmetic/pass controls, a unit and PDF test,
and freshly regenerated oracle verification pass. Independent muskip control
covers that register family; the committed trace itself does not.
Report: /home/philip/.cache/latex-rs-build-tmp/review-170eddf/REPORT.md.
The pre-existing nonfinite-margin parameter-conversion/packing limitation is
recorded there and remains separate from the emergency-background fix.
