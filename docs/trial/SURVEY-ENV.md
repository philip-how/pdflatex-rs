# latex-rs environment and test-harness survey

> **Historical survey note:** paths in this report describe the tree before the
> 2026-11-11 native-first reorganization.  Legacy crates and assets now live under
> `legacy/`; native `lrs-vm`/`lrs-kpse` remain under `crates/`.

Survey date: 2026-11-07. Checkout `/home/philip/.t3/worktrees/latex-rs/t3-6c15f86e`, commit `73345a05680e4d737fde4e3abdbe963b4cbc49fc` (clean before this file). Host: Ubuntu 25.10, Linux 6.17.0-41-generic x86_64, Intel i5-1135G7 (4C/8T), 6.6 GiB RAM, Rust/Cargo 1.99.1. Commands run from the checkout root unless another `cd` is shown.

## 1. TeX installation

TinyTeX at `/home/philip/.TinyTeX`; user binaries in `/home/philip/.local/bin` symlink to `/home/philip/.TinyTeX/bin/x86_64-linux/`.

| Binary | Version / notes |
|---|---|
| `pdflatex`, `pdftex` | pdfTeX 3.141592653-2.6-1.40.29 (TeX Live 2026), kpathsea 6.4.2 |
| `tex` | TeX 3.141592653 (TeX Live 2026), kpathsea 6.4.2 |
| `latex`, `kpsewhich` | `/home/philip/.local/bin/{latex,kpsewhich}`; kpathsea 6.4.2 |
| `tlmgr` | revision 80687 (2026-10-18); installation `/home/philip/.TinyTeX` |

| kpathsea variable (via `kpsewhich -var-value`) | value |
|---|---|
| `TEXMFDIST` | `/home/philip/.TinyTeX/texmf-dist` |
| `TEXMFROOT` | `/home/philip/.TinyTeX` |
| `TEXMFVAR` | `/home/philip/.TinyTeX/texmf-var` |

| File | Absolute path |
|---|---|
| `latex.ltx` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/base/latex.ltx` (22,838 lines, 776,142 bytes) |
| `article.cls` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/base/article.cls` |
| `amsmath.sty` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/amsmath/amsmath.sty` |
| `hyperref.sty` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/hyperref/hyperref.sty` |
| `tikz.sty` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/pgf/frontendlayer/tikz.sty` (pgf tree: `.../tex/latex/pgf/`) |
| `pgf.sty` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/pgf/basiclayer/pgf.sty` |
| `geometry.sty` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/geometry/geometry.sty` |
| `biblatex.sty` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/biblatex/biblatex.sty` |
| `microtype.sty` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/microtype/microtype.sty` |
| `fontenc.sty` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/base/fontenc.sty` |
| `t1enc.def` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/base/t1enc.def` |
| `t1lmr.fd` / `t1cmr.fd` | `/home/philip/.TinyTeX/texmf-dist/tex/latex/lm/t1lmr.fd`, `.../tex/latex/base/t1cmr.fd` |
| `hyph-en-us.tex` | `/home/philip/.TinyTeX/texmf-dist/tex/generic/hyph-utf8/patterns/tex/hyph-en-us.tex` |
| `language.dat` | `/home/philip/.TinyTeX/texmf-var/tex/generic/config/language.dat` |

`kpsewhich lmr10.tfm` returns nothing: there is no `lmr10.tfm`. Latin Modern's T1 Roman metrics are `ec-lmr10.tfm`; `rm-lmr10.tfm` also exists.

| TFM | Path | Size |
|---|---|---:|
| `cmr10.tfm` | `/home/philip/.TinyTeX/texmf-dist/fonts/tfm/public/cm/cmr10.tfm` | 1,296 |
| `ec-lmr10.tfm` | `/home/philip/.TinyTeX/texmf-dist/fonts/tfm/public/lm/ec-lmr10.tfm` | 12,056 |
| `rm-lmr10.tfm` | `/home/philip/.TinyTeX/texmf-dist/fonts/tfm/public/lm/rm-lmr10.tfm` | 11,868 |
| `cmmi10.tfm` | `/home/philip/.TinyTeX/texmf-dist/fonts/tfm/public/cm/cmmi10.tfm` | 1,528 |
| `cmsy10.tfm` | `/home/philip/.TinyTeX/texmf-dist/fonts/tfm/public/cm/cmsy10.tfm` | 1,124 |
| `cmex10.tfm` | `/home/philip/.TinyTeX/texmf-dist/fonts/tfm/public/cm/cmex10.tfm` | 992 |

Type1 `.pfb` present: `lmr10.pfb` (`/home/philip/.TinyTeX/texmf-dist/fonts/type1/public/lm/lmr10.pfb`), and `cmr10.pfb`, `cmmi10.pfb`, `cmsy10.pfb`, `cmex10.pfb` under `/home/philip/.TinyTeX/texmf-dist/fonts/type1/public/amsfonts/cm/`. `ec-lmr10.pfb` does not exist; `lmr10.pfb` is the LM Roman 10pt Type1 program. Counts: 92 `.pfb` / 596 `.tfm` in the LM public dirs; 75 `.pfb` / 75 `.tfm` in the CM public dirs. The TinyTeX pattern dir contains only `hyph-en-gb.tex` and `hyph-en-us.tex`.

| Format | Path | Size |
|---|---|---:|
| `pdflatex.fmt` | `/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt` | 2,314,253 |
| `latex.fmt` | `/home/philip/.TinyTeX/texmf-var/web2c/pdftex/latex.fmt` | 2,314,384 |

`kpsewhich -engine=pdftex pdflatex.fmt` returns that path. `tex -ini` runs INITEX (exit 0 for `tex -ini -jobname=plain-test '\relax\end'`; no format without `\dump`). `pdftex -ini -etex` works: in `/tmp/tfmt-survey`, `pdftex -ini -etex -jobname=survey-test '\input latex.ltx'` exited 0 and wrote a 2,314,346-byte `survey-test.fmt`; log: 628,482 words of font info, 36 hyphenation exceptions, no pages.

## 2. Installed LaTeX file counts

Under `TEXMFDIST` (also the whole TinyTeX root): 4,822 `.sty` and 287 `.cls` files. `latex.ltx` is 22,838 lines / 776,142 bytes.

## 3. Comparison harness at `/tmp/texbench/test-latex`

```
/tmp/texbench/test-latex/
  texbench/    cli.py build.py runner.py corpus.py prepare.py compare.py report.py
  fixtures/    text.tex math.tex layout.tex graphics.tex bibliography.tex
               manifest.json references.bib
  corpus/      papers.json sources.lock.json preparations.json
  tests/       test_runner.py test_compare.py test_corpus.py helpers/shift_engine.py
  .cache/      downloads/<id>.source, sources/<id>/
  .venv/       present but empty (python symlinks only; no site-packages)
  results/     old generated reports (~805 MB)
  README.md README_TRANSFER.md pyproject.toml
```

- `texbench/prepare.py` copies each case into a sandbox, applies exact-once edits from `corpus/preparations.json` (GAN `\newcommand{\theHalgorithm}` -> `\providecommand`; Higgs removes a redundant `\RequirePackage{graphicx}` from `preprintcover.sty`), injects `\usepackage{lmodern}` before `\begin{document}` when absent, converts Higgs EPS via `epstopdf`, and records `prepared_tree_sha256`.
- `texbench/compare.py` enforces exact PDF-byte equality. PyMuPDF/Pillow diagnostics cover glyphs, fonts, geometry, paths/images, links/annotations/widgets, metadata/outline, raster diffs, and the first differing byte; only byte equality passes.
- `texbench/build.py` runs 2-6 passes until auxiliary hashes stabilize. Reference argv: `pdflatex -no-shell-escape -interaction=nonstopmode -halt-on-error -file-line-error -recorder -synctex=1 {main}`; environment fixes `SOURCE_DATE_EPOCH=946684800`, `FORCE_SOURCE_DATE=1`, `TZ=UTC`, `LC_ALL=C`; BibTeX runs when `\bibdata` exists, Biber is rejected. `runner.py` adds SyncTeX source locations when available.
- `texbench/report.py` writes `report.json`, `report.html`, `junit.xml`; a suite passes only when every selected case passes. `corpus.py` verifies the SHA-256 lock and safely extracts archives. `cli.py` exposes `fetch`, `list`, `run`, `calibrate`, `compare`; exit codes 0/1/2.

Run the smoke suite (5 fixtures) and paper corpus (8 papers; 13 cases total) as documented:

```sh
cd /tmp/texbench/test-latex
python3 -m venv .venv && source .venv/bin/activate
python -m pip install -e .
texbench list
texbench calibrate --suite smoke --output results/smoke
texbench run --engine '["/absolute/path/lrs","build","{main}","-o","{pdf}"]' --suite smoke --output results/my-smoke
texbench run --engine '["/absolute/path/lrs","build","{main}","-o","{pdf}"]' --suite papers --output results/my-papers
```

Observed: the checked-in `.venv` has no site-packages or `texbench` entry point, but `PYTHONPATH=. python3 -m texbench ...` works with system Python. `PYTHONPATH=. python3 -m texbench calibrate --suite smoke --output /tmp/texbench-survey-smoke` passed 5/5 (100.0000%; `/tmp/texbench-survey-smoke/report.html`). `texbench fetch` verified all eight pinned sources (exit 0).

Corpus documents are extracted under `.cache/sources/<id>`; original archives are `.cache/downloads/<id>.source`. Manifests: `corpus/papers.json`, `corpus/sources.lock.json` (main files/hashes), `corpus/preparations.json`.

| id | arXiv | main file | files | size |
|---|---|---|---:|---:|
| attention | 1706.03762v7 | `ms.tex` | 23 | 2.4M |
| resnet | 1512.03385v1 | `residual_v1_arxiv_release.tex` | 13 | 684K |
| adam | 1412.6980v9 | `arxiv.tex` | 2 | 528K |
| gan | 1406.2661v1 | `adversarial.tex` | 21 | 1.4M |
| bert | 1810.04805v2 | `main.tex` | 28 | 612K |
| higgs | 1207.7214v2 | `TheATLASJulyPaper.tex` | 20 | 2.7M |
| shor | quant-ph/9508027v2 | `main.tex` | 1 | 112K |
| ricci | math/0211159v1 | `main.tex` | 1 | 108K |

The harness needs Python 3.11+, pdfLaTeX, BibTeX, SyncTeX, and (ATLAS) `epstopdf` + Ghostscript; dependencies are pinned to PyMuPDF 1.26.7 and Pillow 12.0.0. `texbench` itself does not need Poppler. `synctex` is not installed here, so source attribution is unavailable; smoke calibration still passes.

`/tmp/texbench/test-latex.zip` is 8,467,196 bytes / 169 entries; `unzip -t` reports no errors. It contains the harness code, tests, fixtures, corpus manifests, all eight extracted sources, and all eight original `.cache/downloads/*.source` archives (117 `.cache` files, identical to the directory). It excludes `.venv`, `results/`, and `texbench.egg-info`. Suites and papers are restorable without downloading papers, but Python packages need `pip install -e .` (PyPI/network) and TeX tools are separate. Both directory and zip live only under `/tmp`; no other copy was found under `/home/philip`, so a `/tmp` wipe removes both.

## 4. Repository scripts

| Path | What it does / how to run |
|---|---|
| `scripts/smoke.sh` | Builds every `examples/*.tex` into `$TMPDIR/loom-smoke`, validates with `pdfinfo`, `pdftotext`, `gs`. Run `./scripts/smoke.sh`; uses `LRS_BIN` or `target/release/lrs`. Observed exit 0 with five `ok` lines. |
| `scripts/cc.sh` | C/C++ shim: executes `.tools/zig/zig cc "$@"` if present, else `cc "$@"`. `.cargo/config.toml` sets `CC`/`CXX` to it. `.tools/` and `cc` are absent here, so a plain release build fails (section 5). |
| `scripts/rust-lld.sh` | Finds `rustc` (PATH or `$HOME/.cargo/bin/rustc`), then execs `rustlib/<host>/bin/rust-lld`. `.cargo/config.toml` uses it only for `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`. |
| `bench/compare.py` | Compares `target/release/lrs` with hard-coded `~/.TinyTeX/bin/x86_64-linux/pdflatex`; measures cold, warm edited pdflatex, and `lrs bench`; writes `bench/results.json`. Run `python3 bench/compare.py 8 24 60`; needs `pdfinfo`. |
| `bench/gen_doc.py` | Deterministic math-heavy article generator: `python3 bench/gen_doc.py [sections] [paragraphs]` (defaults 24, 8). |
| `bench/RESULTS.md`, `bench/results.json`, `bench/speedup*.png` | Checked-in benchmark claims, raw results, charts. |
| `benchmarks/compare-tolerances.patch` | Patch adding diagnostic tolerance constants to `texbench/compare.py`. |
| `benchmarks/v2-provenance.patch` | Patch making `texbench/semantics.py` ignore `/PTEX.Fullbanner`. |

`examples/`: `hello.tex` (23 lines, 1 page), `image.tex` (21, 1), `math.tex` (35, 1), `toc.tex` (16, 2), `twocolumn.tex` (47, 2), plus `examples/assets/{loom.png,icon.png,loom.jpg}`.

## 5. Performance baseline

Default `cargo build --release` fails before compiling the workspace: `/home/philip/.t3/worktrees/latex-rs/t3-6c15f86e/scripts/cc.sh: 10: exec: cc: not found`. No `cc`, `gcc`, `clang`, or `zig` is on `PATH`; `.tools/` (gitignored) is absent in this worktree. The same commit at `/home/philip/Developer/latex-rs` has `.tools/zig/zig` and a prebuilt binary. With a temporary wrapper `/tmp/zigcc-survey` execing `/home/philip/Developer/latex-rs/.tools/zig/zig cc "$@"`, this build command finished in 31.13 s (existing target artifacts):

```sh
CC=/tmp/zigcc-survey CXX=/tmp/zigcc-survey \
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=/tmp/zigcc-survey cargo build --release
```

Output: `target/release/lrs`, 34,529,520 bytes, `lrs 0.1.0`.

Method: Python wall-clock subprocess timing, stdout/stderr suppressed, 3 warm-ups then 20 runs; same host. Timed commands: `./target/release/lrs build examples/hello.tex`, `./target/release/lrs build examples/twocolumn.tex`, `./target/release/lrs build /tmp/paper-8.tex`, `./target/release/lrs bench <file> --edits 20`; pdflatex ran on copies in per-file temp dirs. External `lrs build` includes startup (missing input ~41.12 ms); `lrs --stats` is internal.

| Input | Pages | `lrs build` median | `lrs --stats` | `pdflatex` cold | `pdflatex` warm | `lrs bench --edits 20` median / p95 |
|---|---:|---:|---:|---:|---:|---:|
| `examples/hello.tex` | 1 | 46.67 ms | 35.66 ms | 80.75 ms | 68.87 ms | 7.27 / 11.69 ms |
| `examples/twocolumn.tex` | 2 | 46.85 ms | 40.55 ms | 68.26 ms | 68.51 ms | 6.83 / 12.68 ms |
| `/tmp/paper-8.tex` (`gen_doc.py 8 8`) | 18 | 133.79 ms | 92.05 ms | 127.80 ms | 109.87 ms | 6.78 / 10.90 ms |

`lrs bench` reports in-process cold compile 18.28 / 19.18 / 91.71 ms respectively; it reuses one `Engine` across edits and writes `/tmp/lrs-bench-preview.pdf` after each edit. External 8-section build 133.79 ms vs internal 92.05 ms; the 41.74 ms difference is close to the 41.12 ms missing-input startup baseline.

`bench/RESULTS.md` claims (`python3 bench/compare.py 8 24 60`, 2026-10-28, same CPU/RAM/OS and Rust 1.99.1):

| Sections | Pages | Loom cold | pdflatex cold | pdflatex warm | Loom incremental | p95 | Speedup |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 8 | 17 | 52.0 ms | 118.0 ms | 109.1 ms | 6.5 ms | 11.4 ms | 16.8x |
| 24 | 50 | 114.8 ms | 162.3 ms | 169.5 ms | 16.8 ms | 23.9 ms | 10.1x |
| 60 | 125 | 260.6 ms | 286.4 ms | 279.5 ms | 33.3 ms | 49.9 ms | 8.4x |

Measured 8-section: 18 pages, `lrs build` 133.79 ms external (91.71 ms in-process cold), pdflatex warm 109.87 ms, `lrs bench` 6.78 ms / 10.90 ms p95, incremental speedup 16.2x. The incremental claim is reproduced; the cold-compile advantage is not (lrs 133.79 ms vs pdflatex cold 127.80 ms). The 24/60 rows were not re-measured. Checked-in `bench/results.json` also differs from RESULTS.md: 8-section cold 65.55 ms (not 52.0), 24-section 137.73 ms (not 114.8), 60-section 124 pages (not 125), incremental 6.13/15.28/33.24 ms.

## 6. Python and external tools

| Item | Availability / version |
|---|---|
| `python3` | 3.13.7 at `/usr/bin/python3`; `pip` 26.2.2 |
| PyMuPDF | 1.26.7 (`import fitz`; `fitz.version` = `('1.26.7', '1.26.12', None)`) |
| Pillow | 12.0.0 |
| numpy | not installed (`ModuleNotFoundError: No module named 'numpy'`) |
| `pdftoppm` | `/usr/bin/pdftoppm`, Poppler 25.03.0 |
| `pdfinfo`, `pdftotext` | present under `/usr/bin` |
| `qpdf`, `mutool`, `git-lfs` | all absent (`git: 'lfs' is not a git command`) |
| Ghostscript | `gs` 10.05.0 at `/usr/bin/gs` |
| SyncTeX | no `synctex` binary in TinyTeX or on `PATH` |
| BibTeX / `epstopdf` | `/home/philip/.local/bin/bibtex`, `/home/philip/.local/bin/epstopdf` |
