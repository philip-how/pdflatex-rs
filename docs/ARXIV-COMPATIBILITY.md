# LaTeX in the wild

**8 papers, 120 pages, exact against pdfTeX.** We drew 16 arXiv papers across mathematics, language processing, particle physics, and statistics before compiling any of them. Eleven built with pdfTeX in this setup. Both engines built eight, and all eight matched on the page boxes, normalized PDF drawing streams, and 144 DPI pixels.

| arXiv v1 | Field | Input | latex-rs | pdfTeX | Result |
| --- | --- | --- | ---: | ---: | --- |
| [2502.00526v1](https://arxiv.org/abs/2502.00526v1) | math.NT | `main.tex` | Failed | 19 pp. | latex-rs stops before the first page on the carriage-return-only source. |
| [2502.00638v1](https://arxiv.org/abs/2502.00638v1) | math.NT | `Lucant_nocomments.tex` | 27 pp. | 27 pp. | **Exact** |
| [2502.02600v1](https://arxiv.org/abs/2502.02600v1) | math.NT | `main.tex` | 14 pp. | 14 pp. | **Exact** |
| [2502.01026v1](https://arxiv.org/abs/2502.01026v1) | math.NT | `main.tex` | 7 pp. | 7 pp. | **Exact** |
| [2502.00641v1](https://arxiv.org/abs/2502.00641v1) | cs.CL | `paper.tex` | 14 pp. | 14 pp. | **Exact** |
| [2502.00865v1](https://arxiv.org/abs/2502.00865v1) | cs.CL | `sn-article.tex` | Failed | Failed | Both engines report a duplicate `orcidlogo` definition. |
| [2502.00758v1](https://arxiv.org/abs/2502.00758v1) | cs.CL | `preprint.tex` | 14 pp. | 14 pp. | **Exact** |
| [2502.00617v1](https://arxiv.org/abs/2502.00617v1) | cs.CL | `hybrid_transformer_paper_lindenmaier.tex` | 12 pp. | 12 pp. | **Exact** |
| [2502.02318v1](https://arxiv.org/abs/2502.02318v1) | hep-th | `RicciFlow-arXiv.tex` | Failed | Failed | The TeX installation lacks `yfonts.sty`. |
| [2502.02811v1](https://arxiv.org/abs/2502.02811v1) | hep-th | `BH-Cherenkov-arxiv.tex` | 22 pp. | 22 pp. | **Exact** |
| [2502.01323v1](https://arxiv.org/abs/2502.01323v1) | hep-th | `main_V3.tex` | Failed | Failed | The TeX installation lacks `pstricks.sty`. |
| [2502.03521v1](https://arxiv.org/abs/2502.03521v1) | hep-th | `main.tex` | 10 pp. | 10 pp. | **Exact** |
| [2502.02861v1](https://arxiv.org/abs/2502.02861v1) | stat.ML | `main.tex` | Failed | Failed | Both engines report a duplicate proposition counter. |
| [2502.02870v1](https://arxiv.org/abs/2502.02870v1) | stat.ML | `main.tex` | Failed | 24 pp. | latex-rs stops during PDF shipout. |
| [2502.00534v1](https://arxiv.org/abs/2502.00534v1) | stat.ML | `0-main.tex` | Failed | 35 pp. | latex-rs stops during PDF shipout. |
| [2502.00520v1](https://arxiv.org/abs/2502.00520v1) | stat.ML | `subsample.tex` | Failed | Failed | The TeX installation lacks `yfonts.sty`. |

## Reproduce the comparison

The sampling frame was the first 50 entries in each February 2025 listing. We sorted the IDs, sampled four without replacement using Python 3.13 `random.Random("latex-rs-alpha-51391c59:" + category)`, and fetched the original v1 submissions. Every selected paper appears in the table.

We ran latex-rs from `51391c59` in release mode and pdfTeX 1.40.29 from TeX Live 2026 on Linux x86-64. latex-rs built a fresh format from the installed `pdflatex.ini`. The two engines each ran two passes in separate copies of the submitted tree with shell escape disabled. The run used submitted bibliography files and system TeX packages. It made no source edits. We supplemented TinyTeX with the same seven packages for both engines: `amsrefs`, `bbding`, `bbm`, `bbm-macros`, `revtex4-1`, `revtex`, `doublestroke`.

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
| [2502.00865v1](https://arxiv.org/src/2502.00865v1) | `e967baff2a12ef2a8a9444194da74e379e963e5548fa9ca812162d5817f338c3` |
| [2502.00758v1](https://arxiv.org/src/2502.00758v1) | `39d3bfaacc62e2f5b29902447cd83cfd21a04e0fdf08a77b9318e3e706e602d3` |
| [2502.00617v1](https://arxiv.org/src/2502.00617v1) | `5c8bc1b4cf0b06b4d23358b21110f62a5f00ba7574f12032f4c4b9a4f4e45848` |
| [2502.02318v1](https://arxiv.org/src/2502.02318v1) | `d5104c10b280cd5c20239ddbe00a861798e3040d6e59908e16fa9af30b6f5407` |
| [2502.02811v1](https://arxiv.org/src/2502.02811v1) | `cdd8f071542aa7ffa9ba0b1b156afa3bc3ea2187603fbc82b13da43b0fd668d7` |
| [2502.01323v1](https://arxiv.org/src/2502.01323v1) | `797350797ef9931635414f487a6fae7e56e42a7be7a65787260a86e1116e5217` |
| [2502.03521v1](https://arxiv.org/src/2502.03521v1) | `1f3e1b3e57539bfbf12e078c75209ebf72ee3b7c08e2ca387e4dd382a639f6ef` |
| [2502.02861v1](https://arxiv.org/src/2502.02861v1) | `f9df2dc6d7aa4ba2d48bc1fc9a4036e3107ffd07405d4d8c2768f92ee6d87989` |
| [2502.02870v1](https://arxiv.org/src/2502.02870v1) | `4e0abcdf1ea98f991e31914014f80a2327c85a943315adf7c05e61d185ffc91e` |
| [2502.00534v1](https://arxiv.org/src/2502.00534v1) | `4f0d8abd8347836ddf523c4534d54a4ee4b1ba0a6ed94553410ba80fe5757136` |
| [2502.00520v1](https://arxiv.org/src/2502.00520v1) | `b57248c8e26ae7b3fbb7e1de07377a9f9ec59df052a919750dc5b30aef89b930` |
