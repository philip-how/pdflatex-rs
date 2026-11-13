# latex-rs — native TeX engine

`lrs-vm` is a from-scratch, source-faithful TeX82 + e-TeX + pdfTeX 1.40.29
interpreter.  It executes the real `latex.ltx`, class and package code, and
reads the installed TeX Live packages, fonts, metrics, encodings and maps
through `lrs-kpse`, a pure-Rust kpathsea-compatible resolver.  It builds a
genuine `pdflatex` format snapshot (`.lfmt`) and uses it to produce PDFs
without calling a TeX engine.

> **Status:** active trial engine.  Current reviewed integration union: 538
> tests passed, 0 failed, 21 ignored, and a reloaded genuine schema-33 format.
> Automatic Type 1 expansion now keeps
> a persistent typed font-parameter table identity across dump/load,
> separately from the runtime expansion/code bindings, and caches interword
> glue per font with source-exact `\fontdimen` 2..4 invalidation.  Default
> microtype is gated, but this is not a full-parity or edge-case-complete
> claim.  See the
> [`docs/` index](docs/README.md), [`docs/trial/PLAN.md`](docs/trial/PLAN.md)
> for direction, and
> [`docs/trial/PERFORMANCE-PROFILE-2026-11-11.md`](docs/trial/PERFORMANCE-PROFILE-2026-11-11.md)
> for the latest measured report.

## Primary crates

| Path | Role |
|---|---|
| `crates/lrs-vm` | TeX82/e-TeX/pdfTeX interpreter, page builder and PDF shipout |
| `crates/lrs-kpse` | Rust kpathsea-compatible file resolver (`texmf.cnf`, `ls-R`) |
| `bench/texbench` | Shared full-document differential harness and pinned corpus |
| `scripts/` | Native format, trace, PDF-oracle and primitive-maintenance tools |
| `docs/trial/` | Native engine plan, milestone reports and performance evidence |
| `legacy/` | Historical Loom pipeline, kept buildable for reference (see below) |

There is one Cargo workspace.  Its default members are `lrs-vm` and
`lrs-kpse`, so a plain `cargo build` or `cargo test` targets the native engine;
the legacy crates are explicit `-p` or `--workspace` targets.

## Build and format

The pinned reference environment is TeX Live 2026 / TinyTeX with pdfTeX
3.141592653-2.6-1.40.29.  The native engine uses the installation's data
files; `pdftex`/`pdflatex` binaries are **not** used by the engine or format
build.  The resolver finds TinyTeX automatically when it is installed at
`~/.TinyTeX`; otherwise set `LRS_TINYTEX_BIN` to the TeX binary directory.

```sh
cargo build --release -j1
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"   # installed TeX Live data tree

# Build a genuine pdflatex format with lrs-vm itself.  `*` enters
# extended (e-TeX) mode, as in pdfTeX's first-input-line convention.
mkdir -p /tmp/lrs-format && cd /tmp/lrs-format
printf '\\input pdflatex.ini\n' > fmtbuild.tex
/path/to/latex-rs/target/release/lrs-vm -ini -jobname=pdflatex \
  -progname=pdflatex '*fmtbuild.tex'

# Load the format and compile a real article.
cat > hello.tex <<'EOF'
\documentclass{article}
\begin{document}
Hello, native TeX.
\end{document}
EOF
/path/to/latex-rs/target/release/lrs-vm -fmt=./pdflatex.lfmt \
  -progname=pdflatex -interaction=nonstopmode hello.tex
```

The engine writes `hello.pdf` and `hello.log`.  The format source
`pdflatex.ini`/`latex.ltx`, packages, classes, TFM/Type1 fonts, `.enc` files
and `pdftex.map` are resolved from the TeX installation in-process.  To
reproduce the format build against pdfTeX's log:

```sh
scripts/vm-latex-fmt.sh none
```

The script prints the first normalized log difference and exits non-zero on a
difference.  The current known difference is the dump-statistics tail
(`Beginning to dump`/memory totals), not the executed format source; see the
milestone reports.  This is an existing engine/format limitation, not a
relocation artifact.

`scripts/vm-oracle.sh`, `scripts/pdf-oracle.sh` and the `bench/texbench`
harness are the oracle side: they invoke pinned pdfTeX/pdflatex to create
expected logs/PDFs.  They are test tooling, never a production fallback.

## Tests

```sh
cargo test -j1 -p lrs-vm -p lrs-kpse
```

On the reviewed integration union this is **538 passed, 0 failed, 21 ignored**
across the native crates, including 268 `pdf_shipout` integration tests, 208
`lrs-vm` unit tests and the trace runner's **320/320 gated traces** (the
runner prints 320/321 because it also counts a non-gated page-output trace).
`format_reload_equivalence` runs every gated trace
under INITEX and under the loaded format.  The ignored `article` tests are
explicit live-oracle checks selected with `--ignored` and a retained format.

The primitive matrix is generated from the engine and checked in:
`lrs-vm --list-primitives`; see `docs/trial/PRIMITIVES.md` and
`scripts/primitives/regenerate.sh`.

## Measured performance

Warm-cache, fresh-process measurements on one i5-1135G7, paired against the
pinned pdfTeX; details and raw data are in
[`docs/trial/PERFORMANCE-PROFILE-2026-11-11.md`](docs/trial/PERFORMANCE-PROFILE-2026-11-11.md)
and [`docs/trial/PERFORMANCE-2026-11-11.md`](docs/trial/PERFORMANCE-2026-11-11.md).

| Workload | `lrs-vm` | pdfTeX | Ratio |
|---|---:|---:|---:|
| 55-page article | ~205 ms | ~127.5 ms | ~1.6× slower |
| hello article | 67.5 ms | 58.8 ms | 1.15× slower |
| startup + format load | 44.9 ms | 40.5 ms | 1.11× slower |

The measured language-tracking correction took the 55-page case from ~860 ms
to ~205 ms: about **4.2× faster** at identical output.  No future speedup or
edge/full-parity result is promised here.  These are native-engine numbers;
the historical incremental figures in `legacy/bench/RESULTS.md` belong to the
legacy pipeline and are not comparable.

## Current scope and honest limits

- The interpreter follows `tex.web`, `etex.ch` and pdfTeX's changes, including
  real `latex.ltx` execution, macro expansion, boxes, paragraphs, math,
  alignments, page building, font/map resolution, PDF shipout, links,
  annotations, forms, images, colour and PDF import.
- Scoped parity is measured by gate traces and committed PDF fixtures; the
  current long article matches page count, media boxes, normalized content
  streams, fonts/ToUnicode and 144 dpi rasters on all 55 pages, with
  byte-identical auxiliary files in the tested cases.
- The `.lfmt` snapshot is genuine but about 11.3 MB versus pdfTeX's 2.31 MB;
  reload time, dump-statistics tails and remaining profile gaps are explicit
  debts.  Type 1 `<` map entries are genuinely subsetted (with source-correct
  glyph/subr/seac closure, subset tags and `/CharSet`); the measured 55-page
  article is 168,619 B vs pdfTeX 154,372 B, down from 204,613 B with full
  embedding.  `<<` whole embedding remains available.
- pdfTeX character protrusion and automatic Type 1 font expansion are
  implemented through the real package path: `\lpcode`/`\rpcode`/
  `\efcode`, `\pdffontexpand`, `\pdfadjustspacing` levels 1 and 2,
  automatic expanded metrics, lp/rp/ef aliasing, and expansion `Tm`/advance
  compensation with base-font PDF resource sharing.  The default
  `case09-microtype` probe exits 0 and matches the pinned pdfLaTeX
  reference PDF (media, normalized streams, 144 dpi raster, fonts/CMap and
  `.aux`).  Per-font code bindings and expansion configuration are
  runtime-only; a loaded format starts at the pdfTeX getter defaults
  (0/0/1000), matching a genuine dump/load oracle.  Real installed virtual
  fonts (`VF`) are parsed and their DVI packets executed into the same
  native Type 1 resource/subset/CMap path, including nested VFs, rules,
  `PDF:` specials and automatic expansion of local physical fonts; see
  [`docs/trial/M3-VIRTUAL-FONTS.md`](docs/trial/M3-VIRTUAL-FONTS.md).
  PK/TrueType expansion, `\pdfcopyfont` and microtype letterspacing remain
  outside the claimed scope; see
  [`docs/trial/M3-FONT-EXPANSION.md`](docs/trial/M3-FONT-EXPANSION.md).
- Undefined primitives stay undefined rather than silently stubbed.  TRIP,
  broad corpus coverage and every package/edge case are not claimed complete.
  Whole-file PDF bytes are not a gate (object order, IDs, dates and
  compression legitimately differ).
- The legacy pipeline is not a fallback for unsupported native behavior.  It
  is a separate historical implementation under `legacy/`.

## Legacy pipeline

The old five-crate Loom pipeline (`lrs-tex`, `lrs-layout`, `lrs-pdf`,
`lrs-engine`, `lrs-cli`) is under `legacy/crates/` with its own assets,
examples, historical benchmark results and docs.  It keeps its package names
and old `lrs` CLI; it does not feed the native engine.  Explicit entry points:

```sh
cargo build --release -p lrs-cli
./target/release/lrs build legacy/examples/hello.tex -o /tmp/legacy-hello.pdf
cargo test -p lrs-tex -p lrs-layout -p lrs-pdf -p lrs-engine -p lrs-cli
```

See [`legacy/README.md`](legacy/README.md) for the historical benchmark
claims, compatibility notes and limitations.  They are labelled legacy
results, not native-engine results.

## License

`crates/lrs-vm` is **GPL-2.0-or-later**; its implementation ports routines
from `tex.web`, `etex.ch` and pdfTeX's C sources.  `crates/lrs-kpse` and the
legacy pipeline crates are **MIT OR Apache-2.0**.  The repository keeps
[`LICENSE-GPL-2.0`](LICENSE-GPL-2.0), [`LICENSE-MIT`](LICENSE-MIT) and
[`LICENSE-APACHE`](LICENSE-APACHE).  Nothing is silently relicensed.

The native engine does not vendor fonts; it uses the installed TeX Live font
files and their notices.  The legacy pipeline's vendored Latin Modern,
DejaVu, URW and Computer Modern material retains its notices under
[`legacy/assets/fonts/NOTICE.md`](legacy/assets/fonts/NOTICE.md); the
public-domain Liang hyphenation patterns are under
[`legacy/assets/hyphen/`](legacy/assets/hyphen/).
