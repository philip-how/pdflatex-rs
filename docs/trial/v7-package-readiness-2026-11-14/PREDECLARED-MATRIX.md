# Predeclared V7 package-readiness matrix (2026-11-14)

Declared before any diagnostic outcome was observed (first actual UTC
`2026-11-14T15:33:40Z`).  The committed transcription below is the matrix that
was actually run; no row, fixture, pass count or acceptance rule was changed
after seeing a result.  These are **fixtures**, not new corpus documents and
not a broad supported-package claim.

## Fixed rows

| row | fixture | native schedule | purpose |
|---|---|---|---|
| 1 | `article` plain | one pass | existing reviewed V7 positive control |
| 2 | `article` + `geometry`, `amsmath`, `graphicx` | one pass | real text + inline/display math; no image |
| 3 | `article` + `hyperref` | one pass | label/reference, section, URL |
| 4 | `article` + `microtype` + `hyperref` | one pass | ordinary paragraph exercising package behavior |
| 5 | same plain article as row 1 | two genuine passes | pass 2 uses the pass-1 native `.aux`; resolved references |

## Fixed rules

- Native fixture confirmation uses the retained genuine schema-33 format
  `a527f09a...` (11,326,570 B), the retained exact-source build
  `/var/tmp/v7-f1-manager-target/debug/lrs-vm`, explicit `-no-shell-escape`,
  and a frozen environment (`env -i`; only `HOME`, `PATH`, `TMPDIR`,
  `SOURCE_DATE_EPOCH=1763000000`, `FORCE_SOURCE_DATE=1`).
- Rows 1--4 are one pass.  Row 5 is normal pass 1 then pass 2 with the pass-1
  `.aux` present; it is not a forced seed or a reference `.aux`.
- A native ordinary package failure is recorded as an ordinary compile
  failure, not as a V7 refusal.
- The measured boundary is the natural stable outer vertical mode after the
  first real paragraph is contributed and before the first `\shipout`:
  `mode=1`, empty nest/`cur_list`, input stack terminal + one main file,
  no groups/conditionals/parameters/alignment/scanner operation, page box
  present, `total_pages=0`.
- Marker runs are diagnostic copies only.  The marker block is
  `\catcode`\|=13 \let|=\relax` on one line, then `|` on the next.  It is
  checked for output neutrality against the unmarked fixture.
- For each row, current `loaded::validate_loaded_capture` is invoked without
  effects at the natural boundary, and `loaded_edit::capture_loaded_edit`
  is invoked separately in a fresh process.
- If a row is accepted, one fresh-process edited-suffix resume is allowed,
  compared with a clean edited build under the same initial `.aux` schedule.
  No support claim follows from capture alone.
- No full suite, full 108, performance, reference, format build or package
  installation is part of this matrix.
