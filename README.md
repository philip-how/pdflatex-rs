# latex-rs — Loom

A from-scratch, LaTeX-compatible typesetting engine in Rust, designed for
near-instant incremental previews.

> **Status:** early development. The engine already parses a broad LaTeX
> subset, performs macro expansion, lays out text and mathematics, and writes
> PDFs. The public feature matrix and benchmark numbers live in
> [`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md) and
> [`bench/RESULTS.md`](bench/RESULTS.md).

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

```sh
cargo build --release
./target/release/lrs build examples/hello.tex
```

The repository vendors Latin Modern (GUST Font License) and the public-domain
Liang English hyphenation patterns.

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

## Performance

Measured on an Intel i5-1135G7 with a generated math-heavy corpus
(see [`bench/RESULTS.md`](bench/RESULTS.md)):

| Pages | Incremental edit-to-PDF | Warm pdflatex | Speedup |
|---:|---:|---:|---:|
| 19 | 3.4 ms | 99.8 ms | 29.0x |
| 56 | 10.6 ms | 151.0 ms | 14.2x |
| 139 | 26.2 ms | 268.0 ms | 10.2x |

Cold compilation is 38.5 ms / 100.3 ms / 254.6 ms for the same corpus, also
faster than pdflatex on this machine.

![Edit-to-PDF latency benchmark](bench/speedup.png)  Incremental latency stays low because
paragraphs, display math, vertical block material, page display lists and
compressed PDF page streams are all content-addressed and reused.

## Tests

```sh
cargo test
python3 bench/compare.py 8 24 60
```

The suite covers the lexer, macro expansion, LaTeX parsing, math parsing,
Knuth–Plass layout, hyphenation and TrueType subsetting.

## Known limitations

This is an early engine, not a drop-in replacement for every LaTeX package.
The supported subset and the compatibility roadmap are documented in
[`docs/COMPATIBILITY.md`](docs/COMPATIBILITY.md).  In particular:

- PDF figures are imported as vector Form XObjects (first page; `page=` and
  `trim=` are not interpreted yet).  EPS/PostScript figures use labelled
  placeholders.
- Explicit `[t]`/`[b]` floats are placed at the top/bottom of the next page.
  Default/`[h]` figures and tables stay together with their captions and are
  scaled down slightly when a block would otherwise overflow a page; complex
  multi-page float queues are not yet implemented.
- `\input`, included `.bbl` files and `\graphicspath` are supported; a
  pre-generated `.bbl` is preferred and a built-in reader handles common
  `.bib` entries as a fallback.  BibTeX/Biber themselves are not executed.
- Two-column body flow, full-width front matter and page-width
  `figure*`/`table*` floats are supported.  Balanced final columns, multi-page
  float queues and tables wrapped in block-level `\resizebox` are not yet
  implemented.  TikZ is not implemented.
- Unsupported commands produce diagnostics and degrade gracefully.

## License

MIT OR Apache-2.0.  Vendored Latin Modern fonts and the public-domain Liang
hyphenation patterns retain their own notices; see `assets/fonts/NOTICE.md`.
