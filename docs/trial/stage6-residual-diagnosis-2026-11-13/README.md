# Stage-6 residual diagnosis artifacts (2026-11-13)

Read-only diagnosis support for `docs/trial/STAGE6-RESIDUAL-DIAGNOSIS-2026-11-13.md`.
No engine, harness, Cargo, vendor, format, package, golden, normalizer, PLAN or
MANAGER-NOTES change; no build, format rebuild, full-paper/reference/corpus
rerun or comparer-budget change.

- `minimal/2301.05280-reduced.tex` — one-page reduced input, byte-identical to
  both engine inputs. It keeps the actual article class, 12pt/a4paper, T1,
  geometry 1in, ams*/hyperref preamble and the exact
  `\begin{thebibliography}{9}` / `\bibitem{Chen-WarpedProd1}` paragraph.
  `\tracingparagraphs=1` is the only diagnostic addition.
- `probes/glyph_origins_05280.py` — PyMuPDF rawdict glyph origins/advances on
  retained page 18; no PDF modification.
- `probes/form_graph_targeted.py` — pikepdf parse-only per-page top-level
  `Do`/form instruction counts for 2301.08149; no form expansion and no
  semantic comparison.
- `probes/form_call_tree.py` — checker-equivalent recursive form accounting
  (same `Do` resolution, recursion guard, `(identity, nested.objgen)` cache and
  direct-resource behavior) but counts instead of raising; records cycles,
  repeated calls and inherited resources.
- `commands.sh` — exact commands and frozen environment used.
- `results.json` — key measured values and provenance.
- `SHA256SUMS` — self-excluded hashes of the files in this directory.

The raw logs, PDFs, probe JSON/stdout and manifest checks live outside git at
`/home/philip/.cache/latex-rs-build-tmp/stage6-residual-diagnosis-2026-11-13/`.
The retained reference intake and pilot caches were verified before and after:
827/827 and 403/403 manifest entries OK, no overwrite.

Scope: the 2301.05280 difference remains a gate/target failure; no root is
asserted beyond its measured first wrong line-break scalar. The 2301.08149
case remains **no verdict**, never a pass; the unchanged public guard is
correctly hit by a genuine 946,523-instruction figure form on page 2 and by
three later pages. The known 14505 nested-destination gap remains RED and the
font6 gap remains in its established scope; neither is used as a waiver here.
