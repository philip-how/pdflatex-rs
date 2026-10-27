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
  theorems, footnotes, references, bibliography, display mathematics.
- **Typography:** Latin Modern text and math fonts, HarfBuzz-compatible shaping
  (via `rustybuzz`), Knuth–Plass line breaking, Liang hyphenation, TeX math
  spacing and OpenType MATH constants.
- **PDF:** direct PDF 1.7 writer with embedded/subset TrueType fonts, Unicode
  text mapping, links, bookmarks and compressed streams. No external tools.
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

## Performance

Measured on an Intel i5-1135G7 with a generated math-heavy corpus
(see [`bench/RESULTS.md`](bench/RESULTS.md)):

| Pages | Incremental edit-to-PDF | Warm pdflatex | Speedup |
|---:|---:|---:|---:|
| 19 | 3.2 ms | 99.3 ms | 30.7x |
| 56 | 9.8 ms | 151.4 ms | 15.4x |
| 139 | 24.6 ms | 269.1 ms | 10.9x |

Cold compilation is 35.6 ms / 95.1 ms / 233.5 ms for the same corpus, also
faster than pdflatex on this machine.  Incremental latency stays low because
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

- `\includegraphics` currently renders a labelled placeholder; image decoding
  is the next major layout feature.
- Floats are placed in flow rather than migrating to the top/bottom of a page.
- Two-column layout, TikZ, and BibTeX/Biber execution are not implemented.
- Unsupported commands produce diagnostics and degrade gracefully.

## License

MIT OR Apache-2.0.  Vendored Latin Modern fonts and the public-domain Liang
hyphenation patterns retain their own notices; see `assets/fonts/NOTICE.md`.
