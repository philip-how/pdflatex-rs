# M2 ResNet alignment repair (2026-11-13)

Status: **bounded source fix implemented; actual ResNet now exits 0 with no
TeX errors and equal every-pass `.aux`.**  The strict paper gate still
differs on pages 1 and 11 for a separate pre-existing spacing cause; not a
paper acceptance.

## Inputs

- Branch `t3/fix-resnet-alignment` from `8aa3eeb`, merged directly:
  - `origin/t3/repair-utf8-token-handling` = `443bfc3d569f8a746575df6a52443f32635c8afa`
  - `origin/t3/fix-nfss-font-selection` = `80a94765d70044fe1e711959eb14fc6613c5743c`
  - (the second head contains the Type1 grammar `515f1d6` and high-font-ID fixes)
- Format: fresh schema-32
  `/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt`,
  11,326,128 B, SHA256 `32e8133c…707744d`.
- Canonical source: `.spec/pdftex.web` SHA
  `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6`.
- Raw source, traces and reports:
  `/home/philip/Developer/latex-rs-artifacts/resnet-alignment-2026-11-13/`.

## Root cause

`array.sty`'s `\@arraycr` expands through `\@ifnextchar`/`\@ifnch`; its
`\cr` fires while the surrounding macro/parameter list has an open `{`
(`\def\reserved@a{#2}` around the parameter list that performs the row
end).  When a cell is empty, the next `<u_j>` template is started from that
same expansion, with `align_state == 1_000_001` instead of `1_000_000`.
`tex.web` §768 `end_token_list` zeroed the whole value, discarding the one
pending brace; the matching `}` then decremented to `-1`, so the next `\cr`
was dispatched as `CAR_RET` instead of firing the `<v_j>` template.  In
ResNet this appears as four `Misplaced \cr`/`Extra alignment tab` groups at
`residual_v1_arxiv_release.tex:249`.

Minimal repro (plain article + `array`, no float needed):

```latex
\documentclass{article}
\usepackage{array}
\begin{document}
\begin{tabular}{c|c}
A & B \\
 & \\
\end{tabular}
\end{document}
```

Candidate before the fix: `Missing { inserted` / `Missing } inserted` at
`\end{tabular}`; pdfLaTeX clean.  Any token in the empty cell (`{}`,
`\relax`) makes both engines clean.  Files `.../min/e1_array.tex` and the
clean control `.../min/k2_emptygroup.tex`; engine trace
`.../min/e1.trace6.err` shows `end_u_template state=1000001` then
`car_ret_tab state=-1`, while the control reaches `end_u_template
state=1000000` and `insert_v_template state=0`.

## Fix

`crates/lrs-vm/src/lib.rs`, `input.rs`, `dump.rs`:

- `Vm::u_template_debt` records `align_state - 1_000_000` when a
  `<u_j>` template starts (runtime only; reset on format load).
- §768 `end_token_list` now subtracts the sentinel and restores only that
  entry debt.  Braces opened while the template itself ran are still
  discarded, preserving the source behavior exercised by ordinary
  `\halign`/display alignments.
- Unit test `input::tests::u_template_end_keeps_only_entry_brace_debt`
  covers the normal, empty-cell-debt and open-during-template cases.

## Verification

- `cargo test -j1 -p lrs-vm --test trace`: 2 passed, all 335 gated traces
  and format reload equivalence; no trace changed
  (`.../debt-trace-test.log`).
- `cargo test -j1 -p lrs-vm -p lrs-kpse` at the fix head: **488 passed,
  0 failed, 17 ignored** (union 487 plus the new unit test), all 335 gated
  traces and format reload equivalence (`.../debt-full-suite.log`).
- texbench `--candidate vm --cases resnet`, unmodified cached source,
  frozen epoch, 30 s passes: **candidate exit 0, three passes, 0 TeX
  errors, every-pass `.aux` equal**, 12 pages
  (`.../debt-pass1/report.json`).
- Minimal pair against a frozen-epoch pinned pdfLaTeX PDF:
  **gate 1/1, target 1/1, near 1/1** (media, fonts/CMap, streams and
  144 dpi raster; `.../min/pair-e1/report.json`).
- The full `table*` extraction also compiles clean (`.../min/min.tex`).

## Paper status and limits

- Gate/target still differ on pages 1 and 11.  First genuine cause is
  line breaking, not alignment: page 1 keeps `and` plus `http:` on the
  footnote line where the reference starts the URL on the next line, and
  page 11 hyphenates `sub-mitted` where the reference keeps `submitted`
  whole.  The resulting text/glyph displacements are `~13.7 bp` and
  `227 bp`; near-raster passes.  No paper acceptance claim.
- No float/tabular policy rewrite, package/source patches, new format
  schema or paper-specific handling.  Schema 32 and legacy 31 loading are
  unchanged.
- Parent-test union: UTF-8 head 482 passed/17 ignored/335 gates, NFSS head
  483 passed/16 ignored; union counts come from the full run, not forced.
