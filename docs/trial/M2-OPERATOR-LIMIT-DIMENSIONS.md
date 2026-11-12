# M2 operator limits in math dimensions (2026-11-13)

Status: corrected. The ordinary math-build path now includes a
display-limits op's height and depth in the first-pass maxima that size a
following `\left`/`\right` extensible delimiter. The actual `shor` paper at
three passes now matches pinned pdfLaTeX at the strict gate, target stream
and per-pass auxiliary levels on all 28 pages, with zero TeX errors. This is
not a claim of byte-identical PDFs or of broader-corpus parity.

## Source identity

| Item | Value |
| --- | --- |
| branch | `t3/operator-limits-dimensions` |
| trial base | `ac5efbc2c2ae5155b7802fd62c8ae2c311c89655` (`origin/tex-engine-trial`, unchanged at hand-off) |
| merged candidate | `b8e71feb99755cf7bb0e2aba20eff4464ac4b6ae` (`t3/fix-quoted-word-hyphenation`, includes array `e58a716`) |
| source fix + tests | `af026e2e17088192343045fb9631f74093a6018c` |
| schema | **31**, unchanged; no layout, primitive or serialized state changed |
| retained format | `/tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt`, 11,325,970 bytes, SHA-256 `5e75f05c7ddcf8d2e262593baac2a9ffee505264849fa134e4002306fd51f769` (reused, no format rebuild) |
| release binary | `target/release/lrs-vm`, 3,977,704 bytes, SHA-256 `4b3b0122f7a3ee5be2f238c5fe6ec08a8b9e8fd3e59587e8cc3dcb539375ec69` |
| oracle | pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026, TinyTeX) |
| canonical WEB | `/home/philip/.t3/worktrees/latex-rs/t3-43e156a8/.spec/pdftex.web`, SHA-256 `a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6` |

This report commit is docs-only on top of the tested source and test head.
`origin/t3/fix-quoted-word-hyphenation` was merged exactly once before the
correction; its array and quoted-word evidence is unchanged.

## Root cause and source contract

`pdftex.web` 22542-22544:

```text
op_noad: begin delta:=make_op(q);
  if subtype(q)=limits then goto check_dimensions;
  end;
```

`make_op` translates a displayed-limits op into a vlist in `new_hlist(q)`;
the WEB then jumps directly to `check_dimensions`, which packs that hlist and
updates `max_h`/`max_d`. Our `OP_NOAD` branch called `make_op`, then set
`done_with_noad = true` for `NOAD_LIMITS`. That suppressed the later
`check_dimensions` call (only `FRACTION_NOAD` had an explicit exception), so
the limits never contributed to the maxima. A subsequent `\left`/`\right`
extensible delimiter was sized from the smaller body and came out too short,
which changed the display's box height/depth and page baseline.

The fix at `crates/lrs-vm/src/mathmode.rs:2651-2666` calls
`check_dimensions` immediately in the `NOAD_LIMITS` branch, then completes the
noad as before. It deliberately does **not** call
`convert_nucleus_and_scripts` a second time: `make_op` already constructed the
proper limits vlist. Fraction, left/right, ordinary op, explicit `\nolimits`
and text-style side-script paths keep their existing source flow. No
dimension padding, extra segments, font-size exception or paper special case
was added.

## Red repros and corrected geometry

Red evidence was taken before the correction with the then-current binary on
the exact paper extracts:

- `/home/philip/Developer/latex-rs-artifacts/quoted-hyphenation-2026-11-12/display-extract/p17seq.tex`
  (paper `main.tex:1214-1304`, equations 5.4-5.10);
- `.../p20b.tex` (exact equation 6.4, `main.tex:1746-1753`).

Before the fix, `scripts/pdf-verify.py` reported normalized-stream and 144 dpi
raster differences on both extracts; the tall `\vert` stack was one segment
short and the p20 display was displaced by 8.966 pt. Artifacts:
`/home/philip/Developer/latex-rs-artifacts/operator-limits-2026-11-13/red/`
(`before-pdf-verify.txt`, both before-fix PDFs, and the old-binary trace diff
`trace-old.diff`). The trace diff shows the old
`\hbox(15.86108+7.91666)x14.625` and one `\tensy j` where pdfTeX has
`\hbox(17.50015+12.50015)x15.73608` and the five-segment cmex stack.

After the fix, both extracts match pinned pdfLaTeX exactly for page count,
MediaBox, decompressed normalized streams, 144 dpi RGB rasters and the font
gate (identity, widths, Differences, ToUnicode CMap), and every one of three
auxiliary passes is byte-equal. Evidence:
`.../operator-limits-2026-11-13/green/extract-checks.txt` and `.../green/aux-runs/`.

## Regression tests

- `crates/lrs-vm/tests/trace/13-math-op-limit-dimensions.tex` plus live
  normalized `.log`, gated in `PASSING` (332 gated trace names). It covers
  explicit and default display limits under an extensible `\left\vert...
  \right\vert`, text-style side scripts, explicit `\nolimits`, nested
  limits/fractions, fraction limits, and an ordinary op. `scripts/vm-oracle.sh`
  generated the pdfTeX log; `scripts/vm-diff.sh` is exact with the fixed
  binary and fails with the pre-fix binary.
- `crates/lrs-vm/tests/pdf/s3-op-limits-dimensions.tex` plus committed oracle
  `tests/pdf/oracle/s3-op-limits-dimensions.pdf`, run by
  `operator_limits_size_extensible_delimiters_like_pdftex` in
  `tests/pdf_shipout.rs`. It checks media boxes, normalized content streams,
  144 dpi raster and fonts/CMap on a page that actually paints the tall
  delimiter and nested cases. The pre-fix binary fails the stream and raster;
  the fixed binary passes.
- Existing array and quoted-word trace/PDF oracle bytes were not modified.

## Actual Shor run

Command (from `bench/texbench`):

```text
./run.sh run --candidate vm \
  --format /tmp/lrs-vm-latex-fmt.YDbBZp/ours/pdflatex.lfmt \
  --suite all --cases shor --output <dir>
```

Result: 1/1 gate pass, 1/1 target match, 1/1 auxiliary pass. Reference and
candidate each ran exactly 3 passes; the 28 pages have equal glyph counts and
paint data, zero changed raster pixels, all media boxes equal, and the final
aux hash is `3fb89421f23e5f4b3e51c414e1fbf6a08519e55ff253b9c1ee5a0dcb7b860cbb`
for both. Auxiliary files are equal after pass 1, pass 2 and pass 3; candidate
exit status is 0 with no `!` diagnostics. The report's candidate
`converged: false` is the harness's forced-pass-count marker, not a mismatch;
the reference converged on pass 3. Evidence:
`.../operator-limits-2026-11-13/shor/report.json` and `oplimit-shor.log`.

## Full suite

`cargo test -j1 -p lrs-vm -p lrs-kpse` at the tested source head:
**462 passed, 0 failed, 16 ignored**; 173 library tests, 243 PDF tests and
332/333 trace names (the one unrun trace is the pre-existing LaTeX-format
skip). Format dump/reload equivalence is green. Log:
`.../operator-limits-2026-11-13/tests/oplimit-full-suite.log`.

## Remaining limits

- `shor` no longer has a known page, glyph, rule, font, raster or auxiliary
  mismatch; no other paper or corpus case was rerun for this slice.
- Whole-file byte identity is not claimed: candidate 480,075 bytes vs
  reference 450,252 bytes, with object/compression differences outside the
  gate and target contracts.
- Schema 31 and all existing normalizers/goldens are unchanged. No primitive
  was added and no format rebuild was required.
