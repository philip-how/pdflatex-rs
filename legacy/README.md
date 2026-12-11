# Legacy LaTeX pipeline (historical)

> **Historical status:** this directory preserves the older, from-scratch Loom
> LaTeX pipeline.  It remains buildable and its compatibility/benchmark
> evidence is retained for reference, but it is **not** the primary engine.
> In particular, the incremental-latency numbers below are historical legacy
> results; they are not results of the native `pdflatex-rs` TeX interpreter.
>
> The primary engine is documented in [`../README.md`](../README.md).

The legacy pipeline is a LaTeX-compatible typesetting engine in Rust with a
document model and near-instant incremental previews.

> **Legacy verification claim (historical):** the `latex-semantic-v2` smoke
> suite (text, math, layout, graphics, bibliography) matched pdfLaTeX within
> the recorded tolerances: zero changed pixels at 144 and 288 DPI, identical
> glyph origins and bounds, paths, text spans, paint order, links, fonts and
> document semantics.  The one normalized field was pdfTeX's
> `/PTEX.Fullbanner` provenance string (`benchmarks/v2-provenance.patch`); see
> [`BENCHMARK_BLOCKER.md`](BENCHMARK_BLOCKER.md) for the historical contract
> and remaining paper-corpus blockers.  These claims are not native-engine
> results.

## Layout

| Path | Contents |
|---|---|
| `crates/lrs-tex`, `lrs-layout`, `lrs-pdf`, `lrs-engine`, `lrs-cli` | Legacy pipeline crates (package names unchanged) |
| `assets/` | Vendored Latin Modern/DejaVu fonts, Type 1/AFM/TFM data and Liang hyphenation patterns |
| `examples/` | Legacy CLI examples |
| `bench/` | Historical incremental benchmark harness, results and charts |
| `docs/` | Historical architecture and compatibility documents |
| `scripts/smoke.sh` | Legacy CLI example smoke test |

The crates are workspace members, but the workspace default members are the
native `pdflatex-rs` and `pdflatex-rs-kpse` crates.  Build and test the legacy pipeline
explicitly, for example with `-p lrs-cli` or `--workspace`.

## Design

- **TeX front end:** catcode-aware lexer, macro expansion with arguments,
  `\def`/`\newcommand`, user environments, conditionals, counters, lengths,
  packages-as-noops, source-aware diagnostics.
- **LaTeX document model:** headings, paragraphs, lists, floats, tables,
  theorems, footnotes, references, bibliography, display mathematics, and
  two-column body flow with full-width title/abstract.
- **Typography:** Latin Modern text and math fonts, HarfBuzz-compatible shaping
  (via `rustybuzz`), Knuth–Plass line breaking, Liang hyphenation, TeX math
  spacing and OpenType MATH constants.
- **PDF:** direct PDF 1.7 writer with embedded/subset TrueType fonts,
  PNG/JPEG images (including alpha), vector PDF figures, Unicode text mapping,
  links, bookmarks and compressed streams. No external tools.
- **Incremental engine:** content-addressed paragraph/math/table layout caches;
  an edit re-shapes only affected material and repaginates from cached boxes.

## Build

From the repository root:

```sh
cargo build --release -p lrs-cli
./target/release/lrs build legacy/examples/hello.tex -o /tmp/legacy-hello.pdf
./legacy/scripts/smoke.sh
```

The legacy assets live under `legacy/assets/`; see
[`assets/fonts/NOTICE.md`](assets/fonts/NOTICE.md) for font notices.

## CLI

```sh
lrs build paper.tex -o paper.pdf --stats
lrs watch paper.tex              # live preview, prints edit-to-PDF latency
lrs bench paper.tex --edits 50   # incremental latency benchmark
```

Raster images and vector PDF figures are supported directly:

```tex
\includegraphics[width=0.8\textwidth]{figures/plot.png}
\includegraphics[scale=0.5]{figures/photo.jpg}
\includegraphics[width=\textwidth]{figures/diagram.pdf}
```

## Performance (historical, legacy engine)

Measured on 2026-10-28 on an Intel i5-1135G7 with a generated math-heavy
corpus (see [`bench/RESULTS.md`](bench/RESULTS.md)):

| Pages | Incremental edit-to-PDF | Warm pdflatex | Speedup |
|---:|---:|---:|---:|
| 17 | 6.5 ms | 109.1 ms | 16.8x |
| 50 | 16.8 ms | 169.5 ms | 10.1x |
| 125 | 33.3 ms | 279.5 ms | 8.4x |

Cold compilation was 52.0 ms / 114.8 ms / 260.6 ms for the same corpus, also
faster than pdflatex on this machine.  These numbers belong to the legacy
incremental engine only and must not be presented as native `pdflatex-rs` results;
the current native measurements are in
[`../docs/trial/PERFORMANCE-PROFILE-2026-11-11.md`](../docs/trial/PERFORMANCE-PROFILE-2026-11-11.md).

![Historical edit-to-PDF latency benchmark](bench/speedup.png) Incremental
latency stays low because paragraphs, display math, vertical block material,
page display lists and compressed PDF page streams are all content-addressed
and reused.

## Tests

```sh
cargo test -p lrs-tex -p lrs-layout -p lrs-pdf -p lrs-engine -p lrs-cli
python3 legacy/bench/compare.py 8 24 60
```

The suite covers the lexer, macro expansion, LaTeX parsing, math parsing,
Knuth–Plass layout, hyphenation and TrueType subsetting.

## Known limitations

This is an early legacy engine, not a drop-in replacement for every LaTeX
package.  The supported subset and compatibility roadmap are documented in
[`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md).  In particular:

- PDF figures are imported as vector Form XObjects, with `page=` and `trim=`
  selection.  EPS/PostScript figures use labelled placeholders.
- Explicit `[t]`/`[b]` floats are placed at the top/bottom of the next page.
  Default/`[h]` figures and tables stay together with their captions and are
  scaled down slightly when a block would otherwise overflow a page; complex
  multi-page float queues are not yet implemented.
- `\input`, included `.bbl` files and `\graphicspath` are supported; a
  pre-generated `.bbl` is preferred and a built-in reader handles common
  `.bib` entries as a fallback.  BibTeX/Biber themselves are not executed.
- Two-column body flow, full-width front matter, page-width
  `figure*`/`table*` floats, balanced final columns and multi-page float
  queues are supported.  Tables wrapped in block-level `\resizebox` are not
  yet implemented.  TikZ is not implemented.
- Unsupported commands produce diagnostics and degrade gracefully.

## License

The legacy pipeline crates are MIT OR Apache-2.0.  The native `pdflatex-rs` crate
is GPL-2.0-or-later; see the repository root
[`../README.md`](../README.md#license).  Vendored Latin Modern fonts and the
public-domain Liang hyphenation patterns retain their own notices; see
[`assets/fonts/NOTICE.md`](assets/fonts/NOTICE.md).
