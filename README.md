# pdflatex-rs

A TeX engine fully rewritten in Rust with pdfTeX compatibility, and **10x faster interactive editing performance**. This project was primarily an experiment to see the capabilities of LLMs on these kind of long mega-projects, with very little human intervention and no human-written code. 

The workflow for this project was initially Deepseek V4.1 1017 in a loop alone, however eventually this hit a wall performance wise, so the project was restarted from scratch with an alternative approach.

The current engine itself used Claude Opus 5.5 and GPT 6.1 Sol managers (switching due to usage limits), Deepseek V4.1 Flash 1017 implementation agents and GPT 6.1 Sol/Grok 4.7 reviewer agents. The interactive preview progress was primarily done by a GPT 6.2 Sol manager and Gemini 4 Neon, which was much more capable of finding significantly more ways to increase performance compared to DeepSeek.

Cold compile performance is 40-60% faster than base pdfTeX but is probably still the main area for future progress, which may still have knock on benefits for the interactive preview performance too. Performance is sufficient for near-real time editing at the moment but there is still some progress needed to reach true real time editing, particularly with the WASM performance penalty.

The rest of this README was written by AI.

---

`pdflatex-rs` is a pure-Rust TeX engine that runs **real LaTeX** (`latex.ltx`, standard classes, packages, and your installed TeX Live fonts) and writes PDFs directly, with no `pdftex` or `pdflatex` in the loop.

### Cold compile performance

On a 24-document corpus (379 pages across 5 smoke fixtures, 8 texbench papers, and 11 blind-sampled arXiv papers), the published fat-LTO + PGO build (`c3c9a8bb`, with `zlib-rs` compiled under fat LTO without PGO) was faster than TinyTeX `pdfTeX 1.40.29` (TeX Live 2026) on **all 24 documents** with **24/24 parity gates passed** (Intel Core i5-1135G7, 4 cores / 8 threads, 5 measured alternating fresh-process pairs after 2 warm-ups):

- **All 24 documents:** median **0.628×** wall time (**37.2% less time**, **1.59× faster**; range **0.350×–0.695×**, IQR **0.533×–0.670×**)
- **By suite:** **0.446×** (2.24× faster) on 5 smoke fixtures, **0.587×** (1.70× faster) on 8 texbench papers, and **0.667×** (1.50× faster) on 11 arXiv compatibility papers (**0.664×**, 1.51× faster across the 17 held-out documents)

`scripts/build-pgo.sh` keeps `zlib-rs` on regular fat LTO without PGO via `scripts/rustc-pgo.sh` (avoiding an LLVM PGO codegen slowdown in deflate on large image streams) and trains on the five smoke fixtures, a Beamer/PGF fixture, `ricci`, `bert`, and a synthetic image-heavy workload (`scripts/pgo-workload.py`); the remaining 17 corpus documents—including all 11 arXiv papers and the four papers below—are held out of training. `pdflatex-rs` also compresses PDF streams on up to `min(cores - 1, 3)` background worker threads (up to 3 workers on this 4-core CPU; single-core runs spawn none), while `pdfTeX` is single-threaded. Four representative long papers measured both unpinned and pinned to one core (`taskset -c 0`):

| Paper | Pages | Unpinned `pdflatex-rs` vs. `pdfTeX` | Unpinned ratio | Single-core (`taskset -c 0`) | Single-core ratio |
|---|---:|---:|---:|---:|---:|
| `attention` (texbench) | 15 | **309.6 ms** vs. 757.7 ms | **0.409×** (2.45×) | **451.5 ms** vs. 757.5 ms | **0.596×** (1.68×) |
| `2502.00638v1` (arXiv) | 27 | **613.5 ms** vs. 1159.8 ms | **0.529×** (1.89×) | **709.4 ms** vs. 1164.5 ms | **0.609×** (1.64×) |
| `2502.02870v1` (arXiv) | 24 | **588.3 ms** vs. 881.3 ms | **0.667×** (1.50×) | **603.0 ms** vs. 885.0 ms | **0.681×** (1.47×) |
| `higgs` (texbench) | 41 | **328.1 ms** vs. 472.1 ms | **0.695×** (1.44×) | **338.3 ms** vs. 475.8 ms | **0.711×** (1.41×) |

[Full 24-document cold-compile report and raw CSV/JSON](docs/COLD-COMPILE-BENCHMARK.md)

### Interactive warm previews

**8–10× faster interactive previews, pixel-identical to pdfTeX:** on the 27-page [arXiv 2401.02010](https://arxiv.org/abs/2401.02010), the warm-preview engine resumes from a prepared checkpoint to render edits to a cropped 900×600 RGBA viewport (150 DPI) in **28–34 ms vs. 279–285 ms** for fresh `pdfTeX` (**0 / 540,000** differing viewport pixels). That checkpointed warm-preview loop is available in the CLI via `pdflatex-rs preview --watch`, alongside standard full-document PDF compiles.

| Edit scenario (`arXiv 2401.02010`, 27 pages) | `pdflatex-rs` edit-to-viewport | `pdfTeX` edit-to-viewport | Paired speedup | Pixel diff vs. `pdfTeX` |
|---|---:|---:|---:|---|
| **Early body edit (page 2)** — from `EndPreamble` checkpoint | **34.3 ms** | **284.6 ms** | **8.3×** | **0 / 540,000 px** |
| **Late edit (page 27)** — from page-25 retained checkpoint | **27.7 ms** | **279.0 ms** | **10.1×** | **0 / 540,000 px** |

Both arms drove the same warm Poppler renderer on a cropped 900×600 engine RGBA viewport (historical engine benchmark, separate from CLI save-to-PNG timings below). [Interactive benchmark report and raw timings](docs/trial/interactive-pdftex-02010-2026-12-06/REPORT.md) · [Cold-compile benchmark](docs/COLD-COMPILE-BENCHMARK.md) · [Project homepage](https://philip-how.github.io/pdflatex-rs/) · [11-paper arXiv report](docs/ARXIV-COMPATIBILITY.md)

## LaTeX in the wild

**11 of 11 papers matched pdfTeX exactly across 198 pages** on page boxes, normalized drawing streams, and rendered pixels, from a blind sample of arXiv papers across mathematics, language processing, particle physics, and statistics that pdfTeX compiled under our test setup. [Read all 11 results and source pins](docs/ARXIV-COMPATIBILITY.md).

---

## Quick start

You need stable Rust and a TeX Live or TinyTeX installation (tested on Linux x86-64 with TeX Live 2026).

TinyTeX at `~/.TinyTeX` is found automatically. If your TeX tree lives elsewhere, point `PDFLATEX_RS_TINYTEX_BIN` at its binary directory:

```sh
export PDFLATEX_RS_TINYTEX_BIN=/path/to/texlive/bin/x86_64-linux   # only needed if not using ~/.TinyTeX
```

Existing setups can still use `LRS_TINYTEX_BIN`.

### 1. Build the engine

```sh
cargo build --release
PDFLATEX_RS_BIN="$PWD/target/release/pdflatex-rs"
```

The build also provides `lrs-vm` as an executable alias for existing scripts.

### 2. Dump a `pdflatex` format

`pdflatex-rs` builds its own `.lfmt` snapshot from `pdflatex.ini` and `latex.ltx`. The leading `*` enables e-TeX extended mode. Build a fresh format for schema 34.

```sh
FORMAT_DIR="$HOME/.cache/latex-rs-build-tmp/schema34"
PDFLATEX_RS_FORMAT="$FORMAT_DIR/pdflatex.lfmt"
mkdir -p "$FORMAT_DIR"
(
  cd "$FORMAT_DIR"
  printf '\\input pdflatex.ini\n' > fmtbuild.tex
  "$PDFLATEX_RS_BIN" -ini -jobname=pdflatex -progname=pdflatex \
    -translate-file=cp227.tcx -interaction=nonstopmode '*fmtbuild.tex'
)
```

Session tests, checkpoint tests, real-format tests, and texbench default to this cache. Set `LRS_SESSION_FORMAT`, `LRS_CHECKPOINT_FORMAT`, or `LRS_REAL_FORMAT` to select another schema-34 file for the corresponding checks.

#### Optional distribution build

Once you have a matching `.lfmt` and TeX Live with BibTeX, you can build the
native CLI with fat LTO and profile-guided optimization (PGO).

```sh
scripts/build-pgo.sh "$PDFLATEX_RS_FORMAT"
PDFLATEX_RS_BIN="${CARGO_TARGET_DIR:-$PWD/target}/pgo/pdflatex-rs"
```

The script installs the active Rust toolchain's `llvm-tools` component if
needed, trains on the five texbench smoke fixtures, a Beamer/PGF fixture,
`ricci`, `bert`, and a synthetic image-heavy workload (`scripts/pgo-workload.py`),
and keeps `zlib-rs` on regular fat LTO without PGO via `scripts/rustc-pgo.sh`.
Run `cargo build --profile dist --bin pdflatex-rs` for fat LTO alone. Use
`cargo build --release` for regular thin-LTO builds.
[24-document corpus benchmark](docs/COLD-COMPILE-BENCHMARK.md) · [PGO vs. release build comparison](docs/INTERPRETER-PERFORMANCE.md#distribution-build-with-pgo).

### 3. Compile your first document

```sh
mkdir -p /tmp/pdflatex-rs-demo && cd /tmp/pdflatex-rs-demo
cat > hello.tex <<'EOF'
\documentclass{article}
\begin{document}
Hello from \LaTeX{} running natively in Rust!
\end{document}
EOF

"$PDFLATEX_RS_BIN" -fmt="$PDFLATEX_RS_FORMAT" -progname=pdflatex -interaction=nonstopmode hello.tex
```

This ships `hello.pdf` and `hello.log` straight from Rust.

### 4. Compile a real paper

```sh
cd /path/to/your-paper
"$PDFLATEX_RS_BIN" -fmt="$PDFLATEX_RS_FORMAT" -progname=pdflatex -interaction=nonstopmode main.tex
```

Run a second pass for cross-references and tables of contents, or pair it with `bibtex`/`biber` the same way you would with `pdflatex`.

---

## Live watch preview (Linux)

`pdflatex-rs preview --watch` keeps one warm session and checkpoint pool alive across saves and atomically publishes a PNG after each save (full page by default, keeping the previous image intact on errors).

- **Page-only mode:** add `--page-only` so warm saves update only the selected page PNG; the PDF and cross-references update on a full build.
- **Cropped viewport:** add `--viewport X,Y,W,H` to render a fixed top-left rectangle in pixels at `--dpi` instead of the full page (choose coordinates that fit your document's page size and DPI).
- **Output path:** pass `-o`/`--output` outside the document directory so PNG writes never disturb watched inputs (if omitted, it writes to your system temp directory).
- **Rasterizer:** uses `pdftoppm` (`poppler-utils`) by default; pass `--worker <PATH>` for the optional warm Poppler worker (build guide in [`scripts/preview-worker/README.md`](scripts/preview-worker/README.md)).

```sh
cd /path/to/your-paper

# Watch and publish page 1 as a 150 DPI full-page PNG (uses pdftoppm by default)
"$PDFLATEX_RS_BIN" preview --watch \
  --fmt "$PDFLATEX_RS_FORMAT" \
  --page 1 \
  -o /tmp/preview-p1.png \
  main.tex

# Fastest warm page loop: add --page-only, optional --worker, and optional --viewport
# (150,700,900,600 fits the 27-page arXiv paper at 150 DPI; pick bounds for your page/DPI)
"$PDFLATEX_RS_BIN" preview --watch --page-only \
  --viewport 150,700,900,600 \
  --fmt "$PDFLATEX_RS_FORMAT" \
  --page 1 \
  --worker /var/tmp/pdflatex-rs-poppler-worker \
  -o /tmp/preview-p1.png \
  main.tex
```

See `"$PDFLATEX_RS_BIN" preview --help` for `--dpi`, `--viewport`, `--jobname`, and shell-escape options.

In a paired warm-worker CLI run on `arXiv 2401.02010` (`--watch --page-only`, 150 DPI, 10 measured edits per arm/page), save-to-PNG medians are **52.0 ms** (page 2) / **38.4 ms** (page 27) full-page (`1275×1650`) and **42.4 ms** / **29.4 ms** cropped (`900×600` via `--viewport 150,700,900,600`), with exact decoded region pixels — end-to-end CLI PNG saves, separate from the historical 28–34 ms (8–10×) engine-to-RGBA benchmark above.

---

## Testing & CLI tools

The workspace defaults to the native crates (`pdflatex-rs` and `pdflatex-rs-kpse`), so running the test suite is just:

```sh
cargo test
```

Two handy engine checks:

```sh
# List every primitive currently implemented by pdflatex-rs
./target/release/pdflatex-rs --list-primitives

# Compare pdflatex-rs's pdflatex format build log against installed pdfTeX
scripts/vm-latex-fmt.sh none
```

The checked-in primitive matrix lives in [`docs/trial/PRIMITIVES.md`](docs/trial/PRIMITIVES.md). Harnesses like `scripts/pdf-verify.py`, `scripts/vm-oracle.sh`, `scripts/pdf-oracle.sh`, and `bench/texbench` invoke pinned `pdftex`/`pdflatex` strictly as differential test oracles — never as a runtime fallback.

---

## Repository layout

| Path | What's inside |
|---|---|
| `crates/pdflatex-rs` | Native TeX / pdfLaTeX interpreter, page builder, and PDF shipout ([`ARCHITECTURE.md`](crates/pdflatex-rs/ARCHITECTURE.md)) |
| `crates/pdflatex-rs-kpse` | Pure-Rust kpathsea-compatible file resolver (`texmf.cnf`, `ls-R`) |
| `bench/texbench` | Shared full-document differential harness ([`README.md`](bench/texbench/README.md)) |
| `scripts/` | Format comparison, PDF verification, primitive matrix generator, and optional warm preview worker |
| `docs/` | Engine plan, primitive matrix, and benchmark reports ([`docs/README.md`](docs/README.md)) |
| `legacy/` | Historical Loom pipeline (`lrs` CLI) — separate from `pdflatex-rs`, never used as a fallback, built only with explicit `-p` flags ([`legacy/README.md`](legacy/README.md)) |

---

## Licenses

- **`crates/pdflatex-rs`** is licensed under **GPL-2.0-or-later** ([`LICENSE-GPL-2.0`](LICENSE-GPL-2.0)), as its implementation ports routines from `tex.web`, `etex.ch`, and pdfTeX.
- **`crates/pdflatex-rs-kpse`** and the crates under **`legacy/`** are dual-licensed under **MIT OR Apache-2.0** ([`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE)).

The native engine does not vendor fonts; it uses your installed TeX Live files and their respective notices. Historical vendored font and hyphenation notices for the legacy pipeline remain under [`legacy/assets/fonts/NOTICE.md`](legacy/assets/fonts/NOTICE.md) and [`legacy/assets/hyphen/`](legacy/assets/hyphen/).
