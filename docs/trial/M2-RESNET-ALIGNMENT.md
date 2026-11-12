# Protected alignment lookahead (2026-11-13)

The original `u_template_debt` patch was rejected by independent HIGH
review. It changed the canonical template-exit state and masked an earlier
scanner divergence. That runtime field and its restoration heuristic are
removed; ending a U template above 500000 always sets `align_state` to zero
(pinned WEB8258-8260).

The source-compatible correction is in alignment lookahead. `fin_col` and
`align_peek` use e-TeX `get_x_or_protected` (WEB23758-23762,23644-23646),
which returns protected macros without expanding them (WEB38763-38775).
Our shared nonblank lookahead called `get_x_token`, prematurely expanding
array.sty's protected row-end macro and exposing its argument braces before
the next U template. The new helper follows the canonical get-token / test
protected / expand loop; ordinary unprotected macros still expand.

A protected macro choosing a branch from a count assigned by the column
prefix now reports CHOICE=B, exactly like pdfTeX, rather than CHOICE=A.
The new gated `12-align-protected-lookahead` trace covers direct protected
lookahead, an unprotected wrapper around it and an ordinary unprotected
control. The canonical-exit unit checks entries1000000/1000001/1000002 all
exit at zero. Twelve low-level and six ordinary LaTeX alignment controls
from the review were rerun on the corrected binary: all compile cleanly;
the protected-entry semantic ordering now matches too. These controls are
not a claim of broad PDF equivalence.

The actual unmodified ResNet run still completes all three passes without
TeX errors, with12pages and every-pass auxiliary equality. The remaining
PDF differences are the same page1 footnote and page11 hyphenation line
breaks, not alignment failures; no paper gate pass is claimed.

Evidence: /home/philip/Developer/latex-rs-artifacts/
core-review-corrections-2026-11-13/. Original review:
/home/philip/.cache/latex-rs-build-tmp/review-75f8474/REPORT.md.
Schema32 and explicit legacy31 loading remain unchanged. No package or
paper source changes, new primitive, node layout or format rebuild.
