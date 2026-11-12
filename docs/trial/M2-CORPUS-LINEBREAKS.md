# M2 corpus line breaking: emergency-stretch background

Status: source fix, pinned oracle trace and current-paper evidence,
2026-11-13.  Base `aae6c4e`; fixes `5d8a69c` and `0948661` on
`t3/fix-paragraph-linebreaking`.

## Root

`tex.web` §816 `<Get ready to start>` measures the `\leftskip`/`\rightskip`
background once per paragraph, before the pass loop.  The emergency pass
then executes `background[2]:=background[2]+emergency_stretch`
(`pdftex.web`, `<Find optimal breakpoints>`), and later passes reuse that
array.

`LineBreaker::create_initial_active` used to rebuild the background from
`\leftskip`/`\rightskip` at the start of every pass.  That silently
discarded the emergency stretch before the final pass.  With
`\tolerance=9999`, a line whose badness is exactly 10000 is infeasible, so
affected paragraphs fell through to the final pass's artificial
(overfull) break instead of the emergency-stretch solution, then re-broke
the rest of the paragraph.

The fix splits initialization: `init_background` runs once in `run`,
before the pass loop; `create_initial_active` only copies the stored
background into `active_width` and resets per-pass state.  The
infinite-shrinkage check moves with the one-time background measurement.
No node, font, paragraph-language or protrusion/expansion input changed.

## Impact

- BERT `1810.04805v2`, `experiment.tex:29` (page 6):
  before, the candidate's first line kept
  `The Stanford Question Answering Dataset (SQuAD` and the log reported
  `Overfull \hbox (5.40846pt too wide)`; pdfTeX breaks after `Dataset` and
  the remainder of the paragraph follows the reference.  After the fix
  page 6 and pages 1-15 are glyph/raster/target-identical; the aux matches
  on all 3 passes.
- ResNet `1512.03385v1`: the page 1 footnote URL line (`and http:` no
  longer left on the first line) and page 11 `submitted` (no spurious
  hyphenation) now match.  All 12 pages pass the strict gate and target
  streams, every-pass aux is byte-identical, and the candidate has zero
  TeX errors on all 3 passes.
- Attention control (`1706.03762v7`, fresh schema-32 format): 15 pages
  still pass the strict gate and target, every-pass aux byte-identical,
  zero candidate errors on both passes.

## Regression

`crates/lrs-vm/tests/trace/12-paragraphs-emergency-background.tex` pins a
paragraph that needs `\emergencystretch` (the oracle trace shows the
emergency-pass breaks) and a neighbouring paragraph whose normal first
pass succeeds.  Before the fix the same trace produces one-word artificial
lines; after it, the oracle log is byte-identical.  The existing
`12-paragraphs-emergency` trace is unchanged.

## Remaining, outside this root

BERT page 16 still differs, but not in a line break: the figure-5
`pgfplots` picture is placed 11.185 pt left (reference content stream
`1 0 0 1 98.599 161.311 cm`, candidate
`1 0 0 1 87.414 161.311 cm`), and the rotated ylabel is 2.65 pt right
relative to the same picture.  The caption, body text and all other pages
are identical.  A minimal reproduction is
`bert-fig-min.tex` plus `steps_ablation_fig.tex` in the evidence directory;
it does not depend on paragraph line breaking and is not claimed fixed
here.  BERT is therefore 15/16 pages gate/target exact, 3 passes, aux
equal, zero errors, not a whole-paper pass.

Full suite at source `0948661`: `cargo test -j1 -p lrs-vm -p lrs-kpse`
491 passed, 0 failed, 17 ignored; 337 gated traces (the new trace
included), format reload included.  Evidence:
`/home/philip/Developer/latex-rs-artifacts/linebreak-emergency-2026-11-13/`.

No schema change: current schema 32, fresh format
`/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`
11326128 B, SHA-256
`32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d`.
The legacy schema-31 path and all old trace/PDF fixtures are untouched.
