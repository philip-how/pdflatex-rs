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
./target/x86_64-unknown-linux-musl/release/lrs build examples/hello.tex
```

The repository vendors Latin Modern (GUST Font License) and the public-domain
Liang English hyphenation patterns.

## CLI

```sh
lrs build paper.tex -o paper.pdf --stats
lrs watch paper.tex              # live preview, prints edit-to-PDF latency
lrs bench paper.tex --edits 50   # incremental latency benchmark
```

## License

MIT OR Apache-2.0. Vendored fonts and hyphenation data retain their own
licenses; see `assets/`.
