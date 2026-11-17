External-source negative control
================================

The production refusal is exact and typed:
- aggregate: NeedsClean
- candidate: ReadsetChanged(EditMismatch { category: "ExternalSourceChanged" })
- head 1 -> 1; request epoch 1 -> 2
- aux/log/pdf bytes identical; owner Current; C fingerprint identical

The driver's aggregate `durable_outputs_unchanged` boolean is false because its
output inventory excluded only `main.tex`; the control deliberately changed
`repeat-seed.tex` as well. `durable-before.tsv` and `durable-after.tsv` show the
only changed files are the two intentionally changed inputs
(`main.tex`, `repeat-seed.tex`). All durable outputs (aux/log/pdf) are unchanged.
The independent checker recomputes this corrected fact in
`corrected-check.txt`. This is a driver predicate wording issue, not a
production publication or a waiver.
