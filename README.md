# latex-rs

A TeX engine written from scratch in Rust — not a wrapper, not a lookalike. `lrs-vm` runs **real LaTeX** (`latex.ltx`, real classes, real packages, and your installed TeX Live fonts) and writes PDFs directly, with no `pdftex` or `pdflatex` in the loop.

**8–10× faster interactive previews, pixel-identical to pdfTeX:** on the 27-page [arXiv 2401.02010](https://arxiv.org/abs/2401.02010), our warm-preview prototype resumes from a prepared checkpoint to render edits in **28–34 ms vs. 279–285 ms** for fresh `pdfTeX` (**0 / 540,000** differing viewport pixels), while the CLI compiles full documents.

| Edit scenario (`arXiv 2401.02010`, 27 pages) | `latex-rs` edit-to-viewport | `pdfTeX` edit-to-viewport | Paired speedup | Pixel diff vs. `pdfTeX` |
|---|---:|---:|---:|---|
| **Early body edit (page 2)** — from `EndPreamble` checkpoint | **34.3 ms** | **284.6 ms** | **8.3×** | **0 / 540,000 px** |
| **Late edit (page 27)** — from page-25 retained checkpoint | **27.7 ms** | **279.0 ms** | **10.1×** | **0 / 540,000 px** |

Both arms fed the same warm Poppler renderer. [Benchmark report and raw timings](docs/trial/interactive-pdftex-02010-2026-12-06/REPORT.md) · [Project homepage](https://philip-how.github.io/latex-rs/) · [11-paper arXiv report](docs/ARXIV-COMPATIBILITY.md)

## LaTeX in the wild

**8 of 11 papers matched pdfTeX exactly across 120 pages** on page boxes, normalized drawing streams, and rendered pixels, from a blind sample of arXiv papers across mathematics, language processing, particle physics, and statistics that pdfTeX compiled under our test setup. [Read all 11 results and source pins](docs/ARXIV-COMPATIBILITY.md).

---

## Quick start

You need stable Rust and a TeX Live or TinyTeX installation (tested on Linux x86-64 with TeX Live 2026).

TinyTeX at `~/.TinyTeX` is found automatically. If your TeX tree lives elsewhere, point `LRS_TINYTEX_BIN` at its binary directory:

```sh
export LRS_TINYTEX_BIN=/path/to/texlive/bin/x86_64-linux   # only needed if not using ~/.TinyTeX
```

### 1. Build the engine

```sh
cargo build --release
LRS_VM="$PWD/target/release/lrs-vm"
```

### 2. Dump a `pdflatex` format

`lrs-vm` builds its own `.lfmt` snapshot straight from `pdflatex.ini` and `latex.ltx` (the leading `*` is pdfTeX's e-TeX extended-mode marker):

```sh
mkdir -p /tmp/lrs-demo && cd /tmp/lrs-demo
printf '\\input pdflatex.ini\n' > fmtbuild.tex
"$LRS_VM" -ini -jobname=pdflatex -progname=pdflatex '*fmtbuild.tex'
```

### 3. Compile your first document

```sh
cat > hello.tex <<'EOF'
\documentclass{article}
\begin{document}
Hello from \LaTeX{} running natively in Rust!
\end{document}
EOF

"$LRS_VM" -fmt=./pdflatex.lfmt -progname=pdflatex -interaction=nonstopmode hello.tex
```

This ships `hello.pdf` and `hello.log` straight from Rust.

### 4. Compile a real paper

```sh
cd /path/to/your-paper
"$LRS_VM" -fmt=/tmp/lrs-demo/pdflatex.lfmt -progname=pdflatex -interaction=nonstopmode main.tex
```

Run a second pass for cross-references and tables of contents, or pair it with `bibtex`/`biber` the same way you would with `pdflatex`.

---

## Testing & CLI tools

The workspace defaults to the native crates (`lrs-vm` and `lrs-kpse`), so running the test suite is just:

```sh
cargo test
```

Two handy engine checks:

```sh
# List every primitive currently implemented by lrs-vm
./target/release/lrs-vm --list-primitives

# Compare lrs-vm's pdflatex format build log against installed pdfTeX
scripts/vm-latex-fmt.sh none
```

The checked-in primitive matrix lives in [`docs/trial/PRIMITIVES.md`](docs/trial/PRIMITIVES.md). Harnesses like `scripts/pdf-verify.py`, `scripts/vm-oracle.sh`, `scripts/pdf-oracle.sh`, and `bench/texbench` invoke pinned `pdftex`/`pdflatex` strictly as differential test oracles — never as a runtime fallback.

---

## Repository layout

| Path | What's inside |
|---|---|
| `crates/lrs-vm` | Native TeX82/e-TeX/pdfTeX interpreter, page builder, and PDF shipout ([`ARCHITECTURE.md`](crates/lrs-vm/ARCHITECTURE.md)) |
| `crates/lrs-kpse` | Pure-Rust kpathsea-compatible file resolver (`texmf.cnf`, `ls-R`) |
| `bench/texbench` | Shared full-document differential harness ([`README.md`](bench/texbench/README.md)) |
| `scripts/` | Format comparison, PDF verification, primitive matrix generator, and optional warm preview worker |
| `docs/` | Engine plan, primitive matrix, and benchmark reports ([`docs/README.md`](docs/README.md)) |
| `legacy/` | Historical Loom pipeline (`lrs` CLI) — separate from `lrs-vm`, never used as a fallback, built only with explicit `-p` flags ([`legacy/README.md`](legacy/README.md)) |

---

## Licenses

- **`crates/lrs-vm`** is licensed under **GPL-2.0-or-later** ([`LICENSE-GPL-2.0`](LICENSE-GPL-2.0)), as its implementation ports routines from `tex.web`, `etex.ch`, and pdfTeX.
- **`crates/lrs-kpse`** and the crates under **`legacy/`** are dual-licensed under **MIT OR Apache-2.0** ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)).

The native engine does not vendor fonts; it uses your installed TeX Live files and their respective notices. Historical vendored font and hyphenation notices for the legacy pipeline remain under [`legacy/assets/fonts/NOTICE.md`](legacy/assets/fonts/NOTICE.md) and [`legacy/assets/hyphen/`](legacy/assets/hyphen/).
