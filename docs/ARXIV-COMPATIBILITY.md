# LaTeX in the wild

**10 of 11 papers matched pdfTeX exactly across 163 pages.** The 11 comparable papers come from a blind sample of arXiv submissions across mathematics, language processing, particle physics, and statistics that pdfTeX compiled under this test setup. All ten papers that latex-rs compiled matched pdfTeX on page boxes, normalized PDF drawing streams, and 144 DPI pixels.

| arXiv v1 | Field | Input | latex-rs | pdfTeX | Result |
| --- | --- | --- | ---: | ---: | --- |
| [2502.00526v1](https://arxiv.org/abs/2502.00526v1) | math.NT | `main.tex` | 19 pp. | 19 pp. | **Exact** |
| [2502.00638v1](https://arxiv.org/abs/2502.00638v1) | math.NT | `Lucant_nocomments.tex` | 27 pp. | 27 pp. | **Exact** |
| [2502.02600v1](https://arxiv.org/abs/2502.02600v1) | math.NT | `main.tex` | 14 pp. | 14 pp. | **Exact** |
| [2502.01026v1](https://arxiv.org/abs/2502.01026v1) | math.NT | `main.tex` | 7 pp. | 7 pp. | **Exact** |
| [2502.00641v1](https://arxiv.org/abs/2502.00641v1) | cs.CL | `paper.tex` | 14 pp. | 14 pp. | **Exact** |
| [2502.00758v1](https://arxiv.org/abs/2502.00758v1) | cs.CL | `preprint.tex` | 14 pp. | 14 pp. | **Exact** |
| [2502.00617v1](https://arxiv.org/abs/2502.00617v1) | cs.CL | `hybrid_transformer_paper_lindenmaier.tex` | 12 pp. | 12 pp. | **Exact** |
| [2502.02811v1](https://arxiv.org/abs/2502.02811v1) | hep-th | `BH-Cherenkov-arxiv.tex` | 22 pp. | 22 pp. | **Exact** |
| [2502.03521v1](https://arxiv.org/abs/2502.03521v1) | hep-th | `main.tex` | 10 pp. | 10 pp. | **Exact** |
| [2502.02870v1](https://arxiv.org/abs/2502.02870v1) | stat.ML | `main.tex` | 24 pp. | 24 pp. | **Exact** |
| [2502.00534v1](https://arxiv.org/abs/2502.00534v1) | stat.ML | `0-main.tex` | Failed | 35 pp. | latex-rs stops during PDF shipout because bitmap/PK font `dsrom12` is absent from `pdftex.map`. |

## Reproduce the comparison

The sampling frame was the first 50 entries in each February 2025 listing (`math.NT`, `cs.CL`, `hep-th`, and `stat.ML`). We sorted the IDs, drew papers without replacement using Python 3.13 `random.Random("latex-rs-alpha-51391c59:" + category)`, fetched the original v1 submissions, and report the 11 papers pdfTeX compiled under this test setup.

We reran all 11 unmodified submissions with the release binary built from `7fbb1b2d` (the same `crates/` tree on `master`), reusing the previously built pinned `pdflatex.lfmt` format from the installed `pdflatex.ini`, and compared the results against the retained pdfTeX 1.40.29 (TeX Live 2026, Linux x86-64) reference PDFs from the `51391c59` run. Each engine ran two passes in a separate copy of the submitted tree with shell escape disabled, using submitted bibliography files, system TeX packages, and no source edits. TinyTeX was supplemented with the same seven packages for both engines: `amsrefs`, `bbding`, `bbm`, `bbm-macros`, `revtex4-1`, `revtex`, `doublestroke`.

Use the input listed above as `DOCUMENT.tex` with the native format generated in the [quick start](../README.md).

```sh
lrs-vm -fmt=/path/to/pdflatex.lfmt -progname=pdflatex -no-shell-escape -interaction=nonstopmode DOCUMENT.tex
pdflatex -no-shell-escape -halt-on-error -interaction=nonstopmode DOCUMENT.tex
python3 scripts/pdf-verify.py candidate/DOCUMENT.pdf reference/DOCUMENT.pdf
```

Run the two compile commands twice in their respective directories. The comparison script uses PyMuPDF 1.26.7 and checks every page of the resulting PDFs.

## Source pins

| Source archive | SHA-256 |
| --- | --- |
| [2502.00526v1](https://arxiv.org/src/2502.00526v1) | `1f84e3d8d1064ec8ff99617820039c8fe3002bbfbf72be09a5e146c01fda14c3` |
| [2502.00638v1](https://arxiv.org/src/2502.00638v1) | `2309bb14e3ae67e12c27dbb8e3bdaa913b8527c249b7445380bf70f7368312d9` |
| [2502.02600v1](https://arxiv.org/src/2502.02600v1) | `6de74a02b04d27ff666db23fbfe28e52bfe861aaa45b76d8865ec70103af4de1` |
| [2502.01026v1](https://arxiv.org/src/2502.01026v1) | `bf1323c48f031a62e6f575bd264b6e4aee151efc6abcdeef17f3ccfa3b972438` |
| [2502.00641v1](https://arxiv.org/src/2502.00641v1) | `b252ff4e1a4c6341f70b50d6c7c733d598e5a6acf33d4087dfdad67fee139518` |
| [2502.00758v1](https://arxiv.org/src/2502.00758v1) | `39d3bfaacc62e2f5b29902447cd83cfd21a04e0fdf08a77b9318e3e706e602d3` |
| [2502.00617v1](https://arxiv.org/src/2502.00617v1) | `5c8bc1b4cf0b06b4d23358b21110f62a5f00ba7574f12032f4c4b9a4f4e45848` |
| [2502.02811v1](https://arxiv.org/src/2502.02811v1) | `cdd8f071542aa7ffa9ba0b1b156afa3bc3ea2187603fbc82b13da43b0fd668d7` |
| [2502.03521v1](https://arxiv.org/src/2502.03521v1) | `1f3e1b3e57539bfbf12e078c75209ebf72ee3b7c08e2ca387e4dd382a639f6ef` |
| [2502.02870v1](https://arxiv.org/src/2502.02870v1) | `4e0abcdf1ea98f991e31914014f80a2327c85a943315adf7c05e61d185ffc91e` |
| [2502.00534v1](https://arxiv.org/src/2502.00534v1) | `4f0d8abd8347836ddf523c4534d54a4ee4b1ba0a6ed94553410ba80fe5757136` |
