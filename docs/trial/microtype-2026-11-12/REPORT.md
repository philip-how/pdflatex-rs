# microtype default-expansion package gate (2026-11-12)

Source: unmodified `docs/trial/package-probes-2026-11-12/cases/case09-microtype.tex`
(`\usepackage{microtype}`, no options, so expansion is enabled).

Fresh genuine format built by the final engine source:

```sh
LRS_VM=$PWD/target/release/lrs-vm KEEP=1 scripts/vm-latex-fmt.sh none
```

- format: `/tmp/lrs-vm-latex-fmt.8zJYeP/ours/pdflatex.lfmt`,
  11,325,429 bytes (schema 29; includes the `\pdffontexpand` primitive)
- build time: 8.22 s (pdfTeX 4.71 s); exit 0.  The only normalized log
  difference is the existing dump-statistics tail, first at line 1399.

Run:

```sh
cd /tmp/opencode/mtcase09/native
lrs-vm -fmt=/tmp/lrs-vm-latex-fmt.8zJYeP/ours/pdflatex.lfmt \
  -progname=pdflatex -interaction=nonstopmode -file-line-error \
  case09-microtype.tex
```

Result: exit 0, no `!`/`pdfTeX error`/`Undefined control`/`Emergency stop`
lines, one page, PDF 27,875 B.  Reference pdflatex is 26,648 B (whole-file
bytes are not a gate).

Gates against the pinned pdflatex reference
(`/tmp/opencode/mtcase09/ref/case09-microtype.pdf`):

- `scripts/pdf-verify.py`: page count, MediaBox, normalized content streams
  and 144 dpi RGB raster match.
- `scripts/pdf-fonts.py`: font resource identity, BaseFont, descriptor,
  widths, encoding and ToUnicode/CMap match.
- `.aux` bytes match: SHA-256
  `cd99f4bb78d86a0c0108630112ff1c2ba924d8f2d0869a386b00cf03e159f8cf`.

The page content actually uses microtype expansion (`Tm` `a` values
`0.987`, `1.02`, `1.006`, reset to `1`) and protrusion.  Our PDF SHA-256 is
`a0552f805029bd638a661c11b76bb79ce9e6ae01f2c49d85e3c86460bc722992`;
the reference is
`334acdd2e0afe1d98ceb4c8d2abf5c7a6b2232eab8f6a66ca48b7ec6f56e45dd`.

This proves the default microtype path for this package probe.  It is not a
claim for every microtype option: letterspacing and `\pdfcopyfont` remain
outside the implemented expansion slice.
