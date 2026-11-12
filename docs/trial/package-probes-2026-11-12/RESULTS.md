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
cascade).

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
   `(1)`/`(2)`.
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
5. **`\hfill`-separated text is emitted as TJ kerning, not a new text line.**
   `case06` first stream difference:
   native `[(Left)-333(header)-40036(1)]TJ`
   vs reference `[(Left)-333(header)]TJ 448.562 0 Td [(1)]TJ`.
   `case10` TOC page number: native `[(1)-950(Sta)31(rt)-33861(3)]TJ`
   vs reference `[(1)-950(Sta)31(rt)]TJ 410.693 0 Td [(3)]TJ`.
   Raster also differs for case10 (p0), so this is not only operator spelling.

## Ranked next blockers

1. **Display-math alignment builder (`\halign` inside display math).**
   Common amsmath `align`/`gather`; wrong PDF and nonzero exit.  Minimal
   repro: `cases/min-align.tex` (8 lines).  Source pointer: amsmath
   `\align@` / `\halign` path; engine reports the explicit unimplemented
   display-math alignment milestone guard.
2. **Preserve primitive `\overline` meaning for amsmath's
   `\@saveprimitive`.**  Hits nearly every amsmath-family document and makes
   otherwise-matching PDFs report failure/exit 1.  Minimal repro:
   `cases/min-amsmath.tex` (5 lines).  Source pointer: `amsmath.sty:397`,
   `latex.ltx` `\@saveprimitive` (meaning/`\ifx` test on a primitive).
3. **Implement `\special` (at minimum the kernel's empty whatsit) and then
   `\pdfmatch` for microtype.**  `\special` currently breaks longtable/memoir
   exit status (output happens to match for empty specials); `\pdfmatch`
   hard-fails microtype before any PDF.  Minimal microtype repro:
   `cases/case09-microtype.tex`.

Secondary: TJ-vs-Td grouping for `\hfill` text runs (strict stream and one
raster mismatch), and optional Babel languages/patterns are not installed in
this TinyTeX tree (english only tested; ngerman is reference-unavailable).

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
