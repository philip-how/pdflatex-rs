# hpack expand-ratio minimal reproduction

**NOT acceptance evidence.** This directory reproduces the pdfTeX
`cal_expand_ratio` zero-ratio early return described in
`../HPACK-EXPAND-RATIO-2026-11-13.md`.

`run.sh` generates five 11 pt `article` + microtype paragraphs
(`stretch=20, shrink=20, step=1`) and compares two `\pdfsavepos` markers
between a reference pdfTeX and an `lrs-vm` candidate:

- `tie-on`: tied line at natural width −55 sp;
- `tie-protrusion-off`: same tie, protrusion disabled;
- `tie-expansion-off`: same tie, expansion disabled;
- `tie-both-off`: same tie, both disabled;
- `natural-line-control`: ordinary line, no tie.

The pre-fix candidate reports `SP2` 55 sp below the reference in both tied
cases; the fixed candidate matches exactly, and all controls match in both.
