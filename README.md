# latex-rs

A from-scratch TeX engine in Rust that runs **real LaTeX** — `latex.ltx`, real classes, real packages, and your installed TeX Live fonts — and writes PDFs natively without ever calling `pdftex` or `pdflatex`.

> **Public alpha** — tested on Linux (`x86_64`) with TeX Live 2026 / TinyTeX. You can build `lrs-vm`, dump a genuine `pdflatex` format, and compile real papers from the CLI today.

---

## Quick start

**Prerequisites:** Rust `1.85+` and a TeX Live / TinyTeX installation (tested on Linux `x86_64` with TeX Live 2026 / TinyTeX).

`lrs-vm` reads your TeX tree's macros, fonts, encodings, and maps directly in-process via `lrs-kpse` (our pure-Rust kpathsea resolver) — it never invokes `pdftex` or `pdflatex`. If TinyTeX is installed at `~/.TinyTeX/bin/x86_64-linux`, it is found automatically; otherwise point `LRS_TINYTEX_BIN` at your TeX binary directory:

```sh
export LRS_TINYTEX_BIN=/path/to/texlive/bin/x86_64-linux   # only needed if not using ~/.TinyTeX
```

### 1. Build the engine

```sh
cargo build --release
LRS_VM="$PWD/target/release/lrs-vm"
```

### 2. Build a `pdflatex` format snapshot

`lrs-vm` builds its own `.lfmt` format straight from `pdflatex.ini` and `latex.ltx` (the leading `*` is pdfTeX's standard e-TeX extended-mode marker):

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

That writes `hello.pdf` and `hello.log` straight from Rust.

### 4. Try it on a real paper

```sh
cd /path/to/your-paper
"$LRS_VM" -fmt=/tmp/lrs-demo/pdflatex.lfmt -progname=pdflatex -interaction=nonstopmode main.tex
```

Re-run for cross-references and TOCs, or pair it with `bibtex`/`biber` just like `pdflatex`.

---

## Interactive preview benchmark (experimental internal path)

The `lrs-vm` CLI runs fresh full compiles today, but one of the big reasons to write a TeX engine in Rust is what you can do once TeX state is cleanly owned in memory: **checkpointed incremental re-typesetting**.

Inside `lrs-vm`, we have an experimental internal `Session` + retained-checkpoint preview path paired with an optional warm Poppler rasterizer worker (`scripts/preview-worker/`). Rather than re-running an entire document from line 1 on every edit, it resumes from a prepared in-memory checkpoint, exports a 1-page preview PDF for the edited page, and renders the viewport — with full-document completion running separately afterward.

In a paired apples-to-apples benchmark on an actual **27-page arXiv paper (`2401.02010`)** (`150 DPI`, `900×600` RGBA viewport, Intel Core i5-1135G7, both arms using the exact same warm Poppler worker code, stable `.aux`, `n = 5` measured alternating pairs after 2 warmups):

| Edit scenario (`arxiv 2401.02010`, 27 pages) | `latex-rs` edit-to-viewport | `pdfTeX` edit-to-viewport | Paired speedup | Pixel diff vs. `pdfTeX` |
|---|---:|---:|---:|---|
| **Early body edit (page 2)** — from `EndPreamble` checkpoint | **34.3 ms** | **284.6 ms** | **8.3×** | **0 / 540,000 px** |
| **Late edit (page 27)** — from page-25 retained checkpoint | **27.7 ms** | **279.0 ms** | **10.1×** | **0 / 540,000 px** |

Both scenarios also passed strict full-document 27-page verification against `pdfTeX` (page count, media boxes, normalized content streams, and 144 DPI rasters). See the full methodology, per-pair raw timings, and phase breakdown in [`docs/trial/interactive-pdftex-02010-2026-12-06/REPORT.md`](docs/trial/interactive-pdftex-02010-2026-12-06/REPORT.md).

This path is an internal engine experiment — distinct from the released `lrs-vm` CLI (which does fresh full compiles) and without a shipped editor yet.

---

## Current scope

`latex-rs` is an active public alpha focused on matching pdfTeX 1.40.29 from first principles.

**What works today:**
- **Real TeX82 + e-TeX + pdfTeX 1.40.29 execution** — macro expansion, boxes, paragraphs, math, alignments, page building, and real `latex.ltx`, classes, and packages.
- **In-process TeX file resolution** — `lrs-kpse` reads `texmf.cnf` and `ls-R` databases natively with no subprocess calls.
- **Native PDF shipout** — Type 1 font subsetting, virtual fonts (`VF`), `ToUnicode`/CMap, links, outlines, annotations, forms, color, images, PDF import, character protrusion, and automatic Type 1 font expansion.

**Current alpha boundaries:**
- **Platform:** tested on Linux `x86_64` with TeX Live 2026 / TinyTeX; other OSes and TeX distributions are not yet tested.
- **Feature gaps:** unimplemented primitives stay undefined rather than silently stubbed so packages can feature-test honestly. Some pdfTeX features (such as PK/TrueType font expansion and `\pdfcopyfont`) and full TRIP / universal package coverage are still ahead of us.
- **Formats & tools:** `.lfmt` snapshots are currently larger than pdfTeX's `.fmt`, and external tools like `bibtex`, `biber`, and `makeindex` stay external.
- **Compatibility tracking:** real-world paper compatibility across our release corpus is tracked in [`docs/ARXIV-COMPATIBILITY.md`](docs/ARXIV-COMPATIBILITY.md).

---

## Testing & CLI tools

The workspace defaults to the native crates (`lrs-vm` and `lrs-kpse`), so running the test suite is just:

```sh
cargo test
```

Useful engine checks:

```sh
# List every primitive currently implemented by lrs-vm
./target/release/lrs-vm --list-primitives

# Compare lrs-vm's pdflatex format build log against installed pdfTeX
scripts/vm-latex-fmt.sh none
```

See [`docs/trial/PRIMITIVES.md`](docs/trial/PRIMITIVES.md) for the checked-in primitive matrix. Scripts like `scripts/pdf-verify.py`, `scripts/vm-oracle.sh`, `scripts/pdf-oracle.sh`, and `bench/texbench` invoke pinned `pdftex`/`pdflatex` purely as differential test oracles — never as a runtime fallback.

---

## Repository layout

| Path | What's inside |
|---|---|
| `crates/lrs-vm` | Native TeX82/e-TeX/pdfTeX interpreter, page builder, and PDF shipout ([`ARCHITECTURE.md`](crates/lrs-vm/ARCHITECTURE.md)) |
| `crates/lrs-kpse` | Pure-Rust kpathsea-compatible file resolver (`texmf.cnf`, `ls-R`) |
| `bench/texbench` | Shared full-document differential harness ([`README.md`](bench/texbench/README.md)) |
| `scripts/` | Format comparison, PDF verification, primitive matrix generator, and optional warm preview worker |
| `docs/` | Engine plan, primitive matrix, and benchmark reports ([`docs/README.md`](docs/README.md)) |
| `legacy/` | Historical Loom pipeline (`lrs` CLI) — separate from `lrs-vm`, never used as a fallback, and only built with explicit `-p` flags ([`legacy/README.md`](legacy/README.md)) |

---

## Licenses

- **`crates/lrs-vm`** is licensed under **GPL-2.0-or-later** ([`LICENSE-GPL-2.0`](LICENSE-GPL-2.0)), as its implementation ports routines from `tex.web`, `etex.ch`, and pdfTeX.
- **`crates/lrs-kpse`** and the crates under **`legacy/`** are dual-licensed under **MIT OR Apache-2.0** ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)).

The native engine does not vendor fonts; it uses your installed TeX Live files and their respective notices. Historical vendored font and hyphenation notices for the legacy pipeline remain under [`legacy/assets/fonts/NOTICE.md`](legacy/assets/fonts/NOTICE.md) and [`legacy/assets/hyphen/`](legacy/assets/hyphen/).
