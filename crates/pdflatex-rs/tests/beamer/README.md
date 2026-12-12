# Beamer/PGF transparency oracle

`pgf-transparency-title.tex` is the official CTAN beamer example's title page
with the Darmstadt theme plus one declared PGF fading reused twice on page 2.
`tests/beamer.rs` runs it through a real `pdflatex-rs` format and compares against
`oracle/pgf-transparency-title.pdf` and `oracle/pgf-transparency-title.aux`.

The source starts with `\pdfobjcompresslevel=0` before `\documentclass` so the
pinned pdfTeX oracle and `pdflatex-rs` assign the same source object numbers.  PGF
names transparency masks `/pgfsmask<last form object number>`; with pdfTeX's
default object streams those numbers are aliases of `pdflatex-rs`'s conventional
xref numbers.  See `docs/trial/M3-BEAMER-TRANSPARENCY.md` for the full
diagnosis.  The oracle therefore pins the mask lifecycle and rendered result,
not the compressed object-number alias.

Regenerate the oracle with the pinned TinyTeX pdfLaTeX:

```sh
export PATH=$HOME/.TinyTeX/bin/x86_64-linux:$PATH
SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C \
  pdflatex -no-shell-escape -interaction=nonstopmode -halt-on-error \
  -file-line-error pgf-transparency-title.tex
cp pgf-transparency-title.pdf pgf-transparency-title.aux oracle/
```

Run the test explicitly:

```sh
LRS_REAL_FORMAT="$HOME/.cache/latex-rs-build-tmp/schema34/pdflatex.lfmt" \
  cargo test -p pdflatex-rs --test beamer -- --ignored --nocapture
```
