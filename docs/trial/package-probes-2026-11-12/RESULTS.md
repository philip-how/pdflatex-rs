# Package/class differential probes (read-only diagnostic, 2026-11-12)

**NOT** the milestone-4 corpus or acceptance run.  These are 15 compact
generated probes built to expose practical remaining compatibility blockers
in ordinary class/package use.  No engine, format, normalizer, or input package
source was changed.  Raw PDFs/logs remain under
`/tmp/lrs-pkg-probes-20261112/` (not committed).

## Identities

- Source revision: `7dca5c75813ba6137a38a9d589e36471a85599e5`; `git diff
  881a90b..HEAD -- crates` is empty, so the runtime crates equal reviewed
  `881a90b`.
- Binary: `/home/philip/.t3/worktrees/latex-rs/t3-0e51e309/target/debug/lrs-vm`
  SHA-256 `5ebbfcec4e2f413515c8ac14ca1a0a3eb8ca40928eab9ef7d67de3b479eddbfc`
  (worktree HEAD `881a90b`).
- Retained genuine format:
  `/tmp/lrs-vm-latex-fmt.dtYYSY/ours/pdflatex.lfmt`
  SHA-256 `0b64d3b23217efb780d3a17fcae93acc424efd841aa354abc24d8e54b34ead64`,
  11,325,103 bytes; it includes the runtime map primitives.
- Reference: TinyTeX pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026).
- Smoke `article` document: reference/native exit 0; PDF, normalized streams,
  144 dpi raster and font gates pass.

## Method

`run_case.sh NAME PASSES` runs pinned `pdflatex` and the native debug binary
on byte-identical sources in separate directories, with the same pass count
(2 only for TOC cases), `timeout 120/180`, nonstop mode, then
`scripts/pdf-verify.py` and `scripts/pdf-fonts.py` compare final PDFs.
`.aux`/`.toc`/`.out` are byte-compared when present.  Logs were bounded
(largest pass-1 family log total 63 KB; failures stop naturally, no re-run
cascade).  Ten extra `diag-*` sources isolate primitive meanings, direct
`\overline` rendering, plain kernel `eqnarray`, plain/HFil-in-hbox moves,
multicol/fancyhdr alone, and the large-move text flush threshold;
`MANIFEST.tsv` lists all 25 cases.

## Readiness matrix

| Case (source purpose) | Reference | Native actual status | PDF gate / fonts / aux |
|---|---|---|---|
| case01 book + front/mainmatter + TOC + amsmath | 2 passes, exit 0/0, 7 pp | exit 1/1, 7 pp; amsmath `\@@overline` error | PASS / PASS / aux+toc match |
| case02 report twocolumn + align | exit 0, 3 pp | exit 1, 3 pp; overline + display-math alignment unimplemented | **FAIL** p2 stream+raster / PASS / aux match |
| case03 article amsmath align/gather/cases/matrix | exit 0, 1 p | exit 1, 1 p; overline + display-math alignment | **FAIL** p0 stream+raster / PASS / aux match |
| case04 amsthm theorem/proof | exit 0, 1 p | exit 1, 1 p; overline | PASS / PASS / aux match |
| case05 longtable+array+tabularx+booktabs+multirow | exit 0, 1 p | exit 1, 1 p; `\special` undefined at `\end{longtable}` | PASS / PASS / aux match |
| case06 geometry+fancyhdr+multicol | exit 0, 1 p | exit 0, 1 p | **FAIL** p0 stream (raster PASS) / PASS / aux match |
| case07 listings (C/Python) | exit 0, 1 p | exit 0, 1 p | PASS / PASS / aux match |
| case08 babel english+ngerman | **unavailable**: ngerman.ldf not installed; ref exit 1 | exit 1, 1 p; same unknown-option error | not compared |
| case08b babel english | exit 0, 1 p | exit 0, 1 p | PASS / PASS / aux match |
| case09 microtype | exit 0, 1 p | exit 1, **no PDF**; `\pdfmatch` undefined during package load | not gated |
| case10 KOMA scrbook + TOC | 2 passes, exit 0/0, 5 pp | exit 0/0, 5 pp | **FAIL** p0 stream+raster / PASS / aux+toc match |
| case11 memoir + TOC | 2 passes, exit 0/0, 5 pp | exit 1/1, 5 pp; `\special` undefined on `\chapter` | PASS / PASS / aux+toc match |
| case12 beamer frame+math | exit 0, 1 p | exit 1, 1 p; overline | PASS / PASS / aux+toc+out match |
| min-amsmath (just `\usepackage{amsmath}`) | exit 0, 1 p | exit 1, 1 p; same overline error | PASS / PASS / aux match |
| min-align (one 2-row `align`) | exit 0, 1 p | exit 1, 1 p; align falls back to inline rows | **FAIL** p0 stream+raster; font LastChar 102 vs 61 / aux match |

Passing gates above are scoped to these small documents; they are not a
whole-corpus parity claim.  Native nonzero exits with matching PDFs are real
diagnostic/exit-status divergences, not counted as passes for milestone
acceptance.

## First divergences (evidence)

1. **Display-math alignment is unimplemented.**  `min-align` and
   `case03` first hit:
   `! lrs-vm: unimplemented in this milestone: alignment inside display math (display math builder)`,
   then `Misplaced \span` / alignment-tab errors.  Native typesets `align`
   rows as ordinary inline lines: `min-align` text lacks the second equation
   number.  First stream difference:
   native `283.753 692.181 Td [(a)]... [(d)-333(=)-334(e-f.)]...`
   vs reference `283.86 685.207 Td [(a)]...` with two aligned rows and
   `(1)`/`(2)`.  Plain LaTeX `eqnarray` reproduces the same failure with no
   package loaded (`diag-eqnarray`, first token `to` vs `a`; reference has
   two aligned rows).
2. **Every amsmath/amsthm/beamer load raises a LaTeX error.**  At
   `amsmath.sty:397 \@saveprimitive\overline\@@overline`:
   `! LaTeX Error: Unable to properly define \@@overline; primitive \overline no longer primitive.`
   `min-amsmath` reproduces with no math content; PDF gates still pass, but
   exit status is 1.
3. **`\special` is undefined in a kernel whatsit path.**  `case05`
   (`\end{longtable}`) and `case11` (`\chapter`) raise
   `! Undefined control sequence. \@kernel@whatsit ->\special {}`.
   The empty special leaves PDF gates unchanged, but exit status is 1; a
   non-empty special would not be written.
4. **microtype cannot load.**  `case09` stops at
   `! Undefined control sequence. \MT@ifdimen ... \ifcase \pdfmatch`,
   followed by 103 errors and no PDF.  `\pdfmatch` is absent.
5. **Large horizontal moves stay inside the TJ array instead of starting a new
   text line.**  This is not a general `\hfill` failure: `Left text\hfill
   Right text` matches exactly, and `\hbox to 13cm{Left text\hfil 1}` matches.
   `\hbox to 15cm` diverges (reference flushes with `Td`; native keeps a
   `-38332` TJ kern).  `case06` shows the same at 448.562 bp:
   native `[(Left)-333(header)-40036(1)]TJ`
   vs reference `[(Left)-333(header)]TJ 448.562 0 Td [(1)]TJ`.
   `case10` TOC page number: native `[(1)-950(Sta)31(rt)-33861(3)]TJ`
   vs reference `[(1)-950(Sta)31(rt)]TJ 410.693 0 Td [(3)]TJ`.
   The empirical switch lies between the 13 cm and 15 cm probes.  A narrow
   `fancyhdr` page passes, while the same header with A4/2.5 cm geometry
   (`diag-fancyhdr-wide`) reproduces the 448.562 bp case exactly, so case06
   is a wide-headwidth trigger, not a fancyhdr bug; multicol alone passes.
   Raster also differs for case10 (p0), so this is not only operator
   spelling.

## Diagnostic primitive meanings

`cases/diag-primitives.tex` (no packages) compares `\meaning` directly:

| Query | Native | Reference |
|---|---|---|
| `\meaning\overline` | `\mathinner` | `\overline` |
| `\meaning\underline` | macro (`\protect \underline`) | same macro |
| `\meaning\radical` | `\radical` | `\radical` |
| `\ifdefined\special` | no | yes |
| `\ifdefined\pdfmatch` | no | yes |

`cases/diag-overline.tex` confirms that actual `$\overline{AB}$` typesetting
still matches the reference (PDF, stream, raster and fonts), so only the
primitive's printed meaning is wrong.  Exact source pointer:
`crates/lrs-vm/src/mathmode.rs:3069` registers `overline` as
`MATH_COMP`/`OVER_NOAD` (11), while
`crates/lrs-vm/src/print.rs:848-857` maps `MATH_COMP` only for 0..6 and falls
through to `mathinner` for 7..15.  `INNER_NOAD` (7) is correctly `mathinner`
by accident; `OVER_NOAD` must print `overline` (and the mapping should cover
the full math-comp range rather than a catch-all).

## Ranked next blockers

1. **Display-math alignment builder (`\halign` inside display math).**
   Common amsmath `align`/`gather`; wrong PDF and nonzero exit.  Minimal
   repro: `cases/diag-eqnarray.tex` (6 lines, plain LaTeX, no amsmath) or
   `cases/min-align.tex` (7 content lines).  Source pointer: `\halign` in
   display math (amsmath `\align@` and kernel `eqnarray` both reach it);
   engine reports the explicit unimplemented display-math alignment guard.
2. **Fix `MATH_COMP` primitive-meaning printing for `\overline`.**  This is
   the cause of the LaTeX error and exit 1 in every amsmath/amsthm/beamer
   probe; PDFs otherwise pass.  Minimal repro: `cases/min-amsmath.tex`
   (5 lines) or `cases/diag-primitives.tex`, which prints
   `\meaning\overline` as `\mathinner`.  Source pointer:
   `crates/lrs-vm/src/print.rs:848-857` with registration at
   `crates/lrs-vm/src/mathmode.rs:3069`; `amsmath.sty:397` compares
   `\meaning`/`\string` via `\@saveprimitive`.
3. **Implement `\special`**, then `\pdfmatch`/microtype.  `\special` is
   confirmed absent and breaks longtable (`case05`) and memoir (`case11`)
   with exit 1 (empty specials happen not to change these PDFs).  microtype
   stops at `\pdfmatch` before any PDF (`case09`).  Both are missing
   primitives, not package-specific hacks; `\special` is the smaller and
   core-kernel-facing prerequisite.

Secondary: TJ-vs-Td grouping above the large-move threshold (strict stream
and some raster mismatches); optional Babel languages/patterns are not
installed in this TinyTeX tree (english only tested; ngerman is
reference-unavailable).

## Reproduction

```
cd /tmp/lrs-pkg-probes-20261112
./run_case.sh case07-listings 1      # or any case name/pass count
python3 /path/to/latex-rs/scripts/pdf-verify.py \
  native/CASE/CASE.pdf ref/CASE/CASE.pdf
python3 /path/to/latex-rs/scripts/pdf-fonts.py \
  native/CASE/CASE.pdf ref/CASE/CASE.pdf
```

Raw evidence layout: `native/CASE/`, `ref/CASE/`, `gates/` under
`/tmp/lrs-pkg-probes-20261112/`.  Committed inputs are under `cases/` with
SHA-256 in `MANIFEST.tsv`.

## Follow-up: primitive meaning correction

The matrix above remains the measured `7dca5c7` snapshot. The manager then
corrected `MATH_COMP` printing for underline/overline (no typesetting change).
The new `13-math-primitive-meaning` live trace matches pinned pdfTeX. With the
same retained format and unmodified `case04-amsthm.tex`, native exit status
is now 0 and PDF media, streams, 144 dpi raster and font/CMap gates still
match. Evidence: `/tmp/lrs-overline-meaning-proof/`. Other reported blockers
remain open; no blanket case acceptance is inferred from this correction.

## Follow-up: displayed-math alignment (2026-11-12)

The engine now executes display-mode `\halign` through tex.web §768
`init_align`/`fin_align` and `<Finish an alignment in a display>` instead of
reporting the display builder as unimplemented.  With the retained format
`/tmp/lrs-vm-latex-fmt.dtYYSY/ours/pdflatex.lfmt`, the minimal `eqnarray`
and amsmath `align` sources plus `case02-report-twocol.tex` and
`case03-amsmath.tex` now exit 0 with no TeX errors, and their final PDFs match
live pdfLaTeX at the media, normalized stream, 144 dpi raster, font/CMap and
aux gates (evidence under `/tmp/opencode/alignwork/`; trace/PDF oracles are
committed in `crates/lrs-vm/tests/trace/13-math-display-halign-*` and
`crates/lrs-vm/tests/pdf/s3-align-*`).  This does **not** close the remaining
probe matrix: `\special`, `\pdfmatch`/microtype, and the wide horizontal
TJ-vs-Td text-positioning difference are separate, unrelated gaps.  No
package/document special case was added; unmodified amsmath drives the same
engine path.

### Combined integration status (2026-11-12)

The two follow-ups above were integrated on `t3/integrate-display-math-pdf-text`
(source head `8761494407628f922dfda159d5c5adee8de9973b`).  At that combined
head the live minimal `eqnarray`/`min-align`, `case02-report-twocol`,
`case03-amsmath`, `case06-layout` and five-page `case10-scrbook` probes, plus
one combined KOMA + geometry + fancyhdr document containing
align/gather/eqnarray/cases/matrix and 13/15/18 cm output, all exit 0 with no
TeX errors, byte-identical aux/toc files and the strict
media/decompressed-stream/144 dpi raster/font/CMap gates against live
pdfLaTeX.  Full suite at that source head: 424 passed/0 failed/12 ignored,
228 PDF tests and 313 gated traces.  The matrix above is unchanged; the
measured wide TJ-vs-Td threshold row is corrected by `4a6281f`, while
`\special`, microtype/`\pdfmatch` and the other rows remain open.  Evidence:
`docs/trial/DISPLAY-PDF-INTEGRATION-2026-11-12.md` and
`/tmp/opencode/integration-display-pdf-20261112/`.
