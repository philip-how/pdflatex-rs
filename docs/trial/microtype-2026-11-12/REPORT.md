# microtype default-expansion package gate (2026-11-12)

Source: unmodified `docs/trial/package-probes-2026-11-12/cases/case09-microtype.tex`
(`\usepackage{microtype}`, no options, so expansion is enabled).

Fresh genuine format built by the final engine source:

```sh
LRS_VM=$PWD/target/release/lrs-vm KEEP=1 scripts/vm-latex-fmt.sh none
```

- format: `/tmp/lrs-vm-latex-fmt.5i0lgT/ours/pdflatex.lfmt`,
  11,325,429 bytes (SHA-256
  `da4497d44648ed6cdeb3330ce4618bd98eb16b8305f012dc0d5de5316a12baae`) (schema 29; includes the `\pdffontexpand` primitive)
- build time: 8.32 s (pdfTeX 4.82 s); exit 0.  The only normalized log
  difference is the existing dump-statistics tail, first at line 1399.

Run:

```sh
cd /tmp/opencode/mtcase09-final2/native
lrs-vm -fmt=/tmp/lrs-vm-latex-fmt.5i0lgT/ours/pdflatex.lfmt \
  -progname=pdflatex -interaction=nonstopmode -file-line-error \
  case09-microtype.tex
```

Result: exit 0, no `!`/`pdfTeX error`/`Undefined control`/`Emergency stop`
lines, one page, PDF 27,875 B.  Reference pdflatex is 26,648 B (whole-file
bytes are not a gate).

Gates against the pinned pdflatex reference
(`/tmp/opencode/mtcase09-final2/ref/case09-microtype.pdf`):

- `scripts/pdf-verify.py`: page count, MediaBox, normalized content streams
  and 144 dpi RGB raster match.
- `scripts/pdf-fonts.py`: font resource identity, BaseFont, descriptor,
  widths, encoding and ToUnicode/CMap match.
- `.aux` bytes match: SHA-256
  `cd99f4bb78d86a0c0108630112ff1c2ba924d8f2d0869a386b00cf03e159f8cf`.

The page content actually uses microtype expansion (`Tm` `a` values
`0.987`, `1.02`, `1.006`, reset to `1`) and protrusion.  Our PDF SHA-256 is
`ba91e45739b6546ca711005b437851e4cfabf495e566c44658b670c9a0711c14`;
the reference is
`af02a4d5289d100ae855c7809558ed2f3ee588d3b645c0c5e7c7c31c0bb819fc`.

The previous `[expansion=false]` profile was rechecked against the same fresh
format: exit 0, identical page/media/normalized streams/144 dpi raster,
font/CMap identity and `.aux` bytes.  This proves the default microtype path
for this package probe.  It is not a claim for every microtype option:
letterspacing and `\pdfcopyfont` remain outside the implemented expansion
slice.
