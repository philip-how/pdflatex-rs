#!/usr/bin/env python3
"""Generate a synthetic multi-page image-heavy LaTeX workload for PGO training.

Uses only the Python standard library so `scripts/build-pgo.sh` has no extra
runtime dependencies and does not commit large binary fixtures to git.

The generated document exercises:
- PNG direct 8-bit decode + unfilter (all 5 scanline filters) + recompression
  for RGBA (with alpha/SMask), RGB (forced off copy path via sRGB), Gray, and
  Gray+Alpha;
- PNG verbatim IDAT copy for RGB and Gray;
- PNG generic decode for Palette (with and without tRNS) and Adam7 interlaced;
- JPEG inclusion (RGB, Gray, CMYK, JFIF DPI, EXIF DPI, progressive);
- Multi-page PDF 1.5 inclusion (object/xref streams, real numbers, Type1 fonts);
- Multi-page two-column typesetting with `microtype` protrusion and expansion;
- Large (>64 KiB) compressed image/SMask streams to warm `zlib-rs` sliding-window
  deflate, `miniz_oxide` inflate, and the background PDF compression worker pool.
"""

from pathlib import Path
import shutil
import struct
import sys
import zlib


def png_chunk(kind: bytes, body: bytes) -> bytes:
    return (
        struct.pack(">I", len(body))
        + kind
        + body
        + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)
    )


def build_scanlines(width: int, height: int, bpp: int, seed: int, palette: bool = False) -> bytes:
    """Build valid PNG scanlines cycling through all 5 PNG filter types (0..4)."""
    row_len = width * bpp
    # Pre-build a few reusable residual patterns so generation takes milliseconds
    # while yielding non-trivial, realistic LZ77-compressible pixel data.
    patterns = []
    for k in range(8):
        buf = bytearray(row_len)
        for i in range(row_len):
            if palette:
                # Palette indices 0..255 with runs and transitions.
                buf[i] = ((i // 7) + k * 19 + seed) & 0xFF if (i % 13 < 4) else 0
            else:
                # Small residuals + occasional jumps give realistic gradients/edges
                # after PNG Sub/Up/Average/Paeth unfiltering.
                m = (i + k * 17 + seed) & 63
                if m == 0:
                    buf[i] = ((i * 7 + k * 23 + seed) & 0x3F) + 1
                elif m == 1:
                    buf[i] = (256 - (((i + k) & 0x1F) + 1)) & 0xFF
                elif m < 6:
                    buf[i] = (i ^ (k * 11 + seed)) & 0x07
                else:
                    buf[i] = 0
        patterns.append(bytes(buf))

    # Filter 0 (None) uses smooth stripes rather than sparse residuals.
    none_rows = []
    for k in range(4):
        buf = bytearray(row_len)
        for i in range(row_len):
            if palette:
                buf[i] = ((i // 4) + k * 31 + seed) & 0xFF
            elif bpp == 4 and (i & 3) == 3:
                # Varying alpha channel in [64, 255].
                buf[i] = 64 + (((i >> 2) + k * 29 + seed) % 192)
            else:
                buf[i] = ((i // max(1, bpp) * 3 + k * 37 + seed) & 0xFF)
        none_rows.append(bytes(buf))

    # Realistic mix covering all 5 PNG filter types (None, Sub, Up, Average, Paeth).
    filter_cycle = (0, 1, 2, 4, 2, 3, 4, 1, 2, 4)
    out = bytearray((row_len + 1) * height)
    stride = row_len + 1
    for y in range(height):
        flt = filter_cycle[y % len(filter_cycle)]
        off = y * stride
        out[off] = flt
        if flt == 0:
            out[off + 1 : off + stride] = none_rows[(y + seed) & 3]
        else:
            out[off + 1 : off + stride] = patterns[(y + seed) & 7]
    return bytes(out)


def write_png(
    path: Path,
    width: int,
    height: int,
    color_type: int,
    *,
    seed: int = 1,
    srgb: bool = False,
    palette: bool = False,
    trns: bool = False,
    interlace: bool = False,
) -> None:
    bpp = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[color_type]
    if not interlace:
        raw = build_scanlines(width, height, bpp, seed, palette=palette)
    else:
        adam7 = [
            (0, 0, 8, 8),
            (4, 0, 8, 8),
            (0, 4, 4, 8),
            (2, 0, 4, 4),
            (0, 2, 2, 4),
            (1, 0, 2, 2),
            (0, 1, 1, 2),
        ]
        parts = []
        for idx, (x0, y0, dx, dy) in enumerate(adam7):
            pw = (width - x0 + dx - 1) // dx if width > x0 else 0
            ph = (height - y0 + dy - 1) // dy if height > y0 else 0
            if pw and ph:
                parts.append(build_scanlines(pw, ph, bpp, seed + idx, palette=palette))
        raw = b"".join(parts)

    ihdr = struct.pack(">IIBBBBB", width, height, 8, color_type, 0, 0, 1 if interlace else 0)
    data = bytearray(b"\x89PNG\r\n\x1a\n")
    data += png_chunk(b"IHDR", ihdr)
    if srgb:
        # sRGB is a copy-blocker chunk, exercising the direct decode/recompress path.
        data += png_chunk(b"sRGB", b"\x00")
    data += png_chunk(b"pHYs", struct.pack(">IIB", 5906, 5906, 1))
    if palette:
        plte = bytes(
            c
            for i in range(256)
            for c in ((i * 3) & 0xFF, (i * 5 + 40) & 0xFF, (255 - i) & 0xFF)
        )
        data += png_chunk(b"PLTE", plte)
        if trns:
            data += png_chunk(b"tRNS", bytes((i * 17) & 0xFF for i in range(128)))
    data += png_chunk(b"IDAT", zlib.compress(raw, 6))
    data += png_chunk(b"IEND", b"")
    path.write_bytes(bytes(data))


FIGURES_TEX = r"""\documentclass[10pt]{article}
\usepackage[paperwidth=14cm,paperheight=10cm,margin=0.8cm]{geometry}
\usepackage{amsmath}
\usepackage{tikz}
\pagestyle{empty}
\begin{document}
\begin{center}
\begin{tikzpicture}[scale=0.85]
  \draw[step=0.75cm,gray!35,very thin] (0,0) grid (12,7.5);
  \draw[->,thick] (0,0) -- (12.4,0) node[right] {$x$};
  \draw[->,thick] (0,0) -- (0,7.8) node[above] {$f(x)$};
  \foreach \k in {0,1,...,24} {
    \pgfmathsetmacro{\xa}{0.45*\k}
    \pgfmathsetmacro{\ya}{3.5 + 2.1*sin(28*\k) + 0.6*cos(53*\k)}
    \pgfmathsetmacro{\xb}{0.45*(\k+1)}
    \pgfmathsetmacro{\yb}{3.5 + 2.1*sin(28*(\k+1)) + 0.6*cos(53*(\k+1))}
    \draw[blue!75!black,thick] (\xa,\ya) -- (\xb,\yb);
    \fill[red!70!black] (\xa,\ya) circle (1.4pt);
  }
  \node[draw,fill=white,rounded corners] at (6,7.0) {Synthetic Vector Curve $\sum_{n=1}^{N} a_n \sin(\omega_n x)$};
\end{tikzpicture}
\end{center}
\newpage
\begin{center}
\begin{tikzpicture}[scale=0.8]
  \foreach \r in {0,1,...,7} {
    \foreach \c in {0,1,...,11} {
      \pgfmathsetmacro{\shade}{15 + 75*(0.5 + 0.5*sin(31*\r + 23*\c))}
      \fill[blue!\shade!white] (\c*0.95,\r*0.85) rectangle ++(0.88,0.78);
      \draw[black!30,very thin] (\c*0.95,\r*0.85) rectangle ++(0.88,0.78);
    }
  }
  \node[fill=white,draw] at (5.7,7.2) {Matrix Heatmap $M_{rc} = \frac{1}{2}(1+\sin(\alpha r + \beta c))$};
\end{tikzpicture}
\end{center}
\newpage
\begin{center}
\begin{tikzpicture}[scale=0.85]
  \foreach \i in {0,1,...,15} {
    \pgfmathsetmacro{\ang}{22.5*\i}
    \pgfmathsetmacro{\rad}{2.2 + 0.9*cos(3*\ang)}
    \draw[teal!70!black,thick] (6,3.8) -- ++(\ang:\rad);
    \fill[orange!80!black] (6,3.8) ++(\ang:\rad) circle (2pt);
  }
  \draw[dashed,gray] (6,3.8) circle (1.5cm) circle (2.5cm) circle (3.2cm);
  \node at (6,0.3) {Polar Radial Diagram with Embedded Type 1 Labels};
\end{tikzpicture}
\end{center}
\newpage
\begin{center}
\begin{tikzpicture}[scale=0.85]
  \foreach \b in {0,1,...,13} {
    \pgfmathsetmacro{\h}{1.2 + 4.8*(0.5 + 0.45*cos(41*\b))}
    \fill[purple!60!blue!65] (\b*0.82,0.5) rectangle ++(0.62,\h);
    \draw[black!50] (\b*0.82,0.5) rectangle ++(0.62,\h);
  }
  \draw[thick] (-0.2,0.5) -- (11.8,0.5);
  \node at (5.8,7.1) {Synthetic Histogram Distribution};
\end{tikzpicture}
\end{center}
\end{document}
"""


PARAGRAPH_TEMPLATES = [
    (
        "Empirical measurements of scientific document compilation demonstrate that "
        "typography, vector graphics, and raster figures jointly shape end-to-end "
        "latency. In section~\\ref{{sec:s{s}}}, we consider a sequence of dense "
        "paragraphs whose line breaks require fine-grained hyphenation, optical "
        "margin kerning, and horizontal font expansion across narrow columns. "
        "When $\\alpha_{{{n}}} = \\frac{{1}}{{\\sqrt{{{m}}}}}$ and "
        "$\\beta_{{{n}}} = \\sum_{{j=1}}^{{{k}}} \\frac{{x_j^2}}{{1 + \\lambda_j}}$, "
        "the resulting residuals remain bounded under repeated refinement."
    ),
    (
        "Furthermore, embedded Portable Network Graphics assets frequently carry "
        "explicit transparency channels or colour-profile chunks that require "
        "decompression, scanline unfiltering, channel separation, and fresh "
        "deflate compression into separate image and soft-mask streams. Table~\\ref{{tab:t{t}}} "
        "summarizes representative parameter configurations for iteration~{n}, "
        "including quadrature weights $w_{{i,j}} = \\exp(-\\gamma_{{i,j}} \\|u_i - v_j\\|_2^2)$ "
        "and stability bounds across multiple scales."
    ),
    (
        "Cross-document consistency also depends on faithful vector figure "
        "importation, where compressed cross-reference streams, object streams, "
        "floating-point transformation matrices, and embedded font resources "
        "must be parsed and rewritten without altering visual geometry. "
        "In particular, evaluating the integral "
        "$I_{{{n}}} = \\int_0^1 (1 - t)^{{{k}}} \\cos({m}\\pi t)\\,dt$ "
        "illustrates the interplay between display equations, inline notation, "
        "and multi-column float placement throughout the manuscript."
    ),
]


def build_paper_tex() -> str:
    sections = []
    figures = [
        ("rgba_a.png", "Synthetic 1024x768 RGBA figure A (alpha + all 5 scanline filters)"),
        ("rgb_decode.png", "Synthetic 1024x768 RGB figure with sRGB chunk (decode + recompress)"),
        ("figures.pdf", "Vector PDF figure page 1", "page=1"),
        ("rgba_b.png", "Synthetic 1024x768 RGBA figure B (alpha + SMask)"),
        ("rgb_copy.png", "Synthetic 800x600 RGB figure (verbatim IDAT copy)"),
        ("figures.pdf", "Vector PDF figure page 2", "page=2"),
        ("gray_alpha.png", "Synthetic 512x512 Gray+Alpha figure"),
        ("palette.png", "Synthetic 512x512 indexed palette figure"),
        ("palette_trns.png", "Synthetic 384x384 palette+tRNS figure"),
        ("figures.pdf", "Vector PDF figure page 3", "page=3"),
        ("rgba_c.png", "Synthetic 800x600 RGBA figure C"),
        ("gray_decode.png", "Synthetic 512x512 Gray figure with sRGB chunk"),
        ("gray_copy.png", "Synthetic 512x512 Gray figure (verbatim IDAT copy)"),
        ("interlaced.png", "Synthetic 128x128 Adam7 interlaced RGB figure"),
        ("figures.pdf", "Vector PDF figure page 4", "page=4"),
    ]
    jpegs = ["rgb.jpg", "gray.jpg", "cmyk.jpg", "exif96.jpg", "res144.jpg", "progressive.jpg"]

    fig_idx = 0
    for s in range(1, 9):
        t = ((s - 1) % 4) + 1
        lines = [f"\\section{{Synthetic Section {s}}}\\label{{sec:s{s}}}"]
        for p in range(4):
            n = s * 10 + p
            m = n + 3
            k = (n % 7) + 2
            tmpl = PARAGRAPH_TEMPLATES[(s + p) % len(PARAGRAPH_TEMPLATES)]
            lines.append(tmpl.format(s=s, t=t, n=n, m=m, k=k))
            lines.append("")
        lines.append(
            f"\\begin{{equation}}\\label{{eq:e{s}}}\n"
            f"\\mathcal{{L}}_{s}(\\theta) = \\frac{{1}}{{N}} \\sum_{{i=1}}^{{N}} "
            f"\\left\\| A_{s} x_i - y_i \\right\\|_2^2 + \\lambda_{s} \\sum_{{j=1}}^{{d}} \\theta_j^2.\n"
            f"\\end{{equation}}"
        )
        if s <= 4:
            lines.append(
                f"\\begin{{table}}[htbp]\n\\centering\n"
                f"\\caption{{Synthetic metrics for section {s}.}}\\label{{tab:t{s}}}\n"
                f"\\begin{{tabular}}{{lrrr}}\n\\toprule\n"
                f"Mode & Width & Height & Score \\\\\n\\midrule\n"
                f"Alpha-{s} & 1024 & 768 & 0.{91 + s}4 \\\\\n"
                f"Copy-{s} & 800 & 600 & 0.{84 + s}7 \\\\\n"
                f"Palette-{s} & 512 & 512 & 0.{76 + s}2 \\\\\n"
                f"\\bottomrule\n\\end{{tabular}}\n\\end{{table}}"
            )
        # Emit two figures per section.
        for _ in range(2):
            if fig_idx < len(figures):
                item = figures[fig_idx]
                fig_idx += 1
                fname, caption = item[0], item[1]
                extra = f",{item[2]}" if len(item) > 2 else ""
                lines.append(
                    f"\\begin{{figure}}[htbp]\n\\centering\n"
                    f"\\includegraphics[width=0.92\\linewidth{extra}]{{{fname}}}\n"
                    f"\\caption{{{caption}.}}\n\\end{{figure}}"
                )
        sections.append("\n".join(lines))

    jpeg_block = ["\\section{JPEG Inclusion Coverage}", "\\begin{figure}[htbp]\\centering"]
    for j in jpegs:
        jpeg_block.append(f"\\includegraphics[width=0.28\\linewidth]{{{j}}}\\hspace{{0.4em}}")
    jpeg_block.append("\\caption{RGB, grayscale, CMYK, EXIF, DPI, and progressive JPEG samples.}\\end{figure}")
    sections.append("\n".join(jpeg_block))

    return (
        "\\documentclass[10pt,twocolumn]{article}\n"
        "\\usepackage[margin=1.8cm]{geometry}\n"
        "\\usepackage{microtype}\n"
        "\\usepackage{amsmath,amssymb}\n"
        "\\usepackage{graphicx}\n"
        "\\usepackage{booktabs}\n"
        "\\usepackage{hyperref}\n"
        "\\title{Synthetic Multi-Page Image and Typography PGO Training Workload}\n"
        "\\author{pdflatex-rs PGO Generator}\n"
        "\\date{}\n"
        "\\begin{document}\n"
        "\\maketitle\n"
        + "\n\n".join(sections)
        + "\n\\end{document}\n"
    )


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit(f"Usage: {sys.argv[0]} <output_dir> <pdf_assets_dir>")
    out_dir = Path(sys.argv[1])
    assets_dir = Path(sys.argv[2])
    out_dir.mkdir(parents=True, exist_ok=True)

    # PNGs exercising direct 8-bit decode (RGBA, RGB+sRGB, Gray+sRGB, GrayAlpha),
    # verbatim IDAT copy (RGB, Gray), generic decode (Palette, Palette+tRNS, Adam7),
    # all 5 scanline filters, and >64 KiB streams for zlib-rs slide_hash + worker pool.
    write_png(out_dir / "rgba_a.png", 1024, 768, 6, seed=11)
    write_png(out_dir / "rgba_b.png", 1024, 768, 6, seed=29)
    write_png(out_dir / "rgba_c.png", 800, 600, 6, seed=47)
    write_png(out_dir / "rgb_decode.png", 1024, 768, 2, seed=61, srgb=True)
    write_png(out_dir / "rgb_copy.png", 800, 600, 2, seed=73, srgb=False)
    write_png(out_dir / "gray_decode.png", 512, 512, 0, seed=83, srgb=True)
    write_png(out_dir / "gray_copy.png", 512, 512, 0, seed=97, srgb=False)
    write_png(out_dir / "gray_alpha.png", 512, 512, 4, seed=107)
    write_png(out_dir / "palette.png", 512, 512, 3, seed=113, palette=True)
    write_png(out_dir / "palette_trns.png", 384, 384, 3, seed=127, palette=True, trns=True)
    write_png(out_dir / "interlaced.png", 128, 128, 2, seed=139, interlace=True)

    # JPEGs from existing unit-test assets (no Pillow dependency needed at build time).
    for name in ("rgb.jpg", "gray.jpg", "cmyk.jpg", "exif96.jpg", "res144.jpg", "progressive.jpg"):
        shutil.copyfile(assets_dir / name, out_dir / name)

    (out_dir / "figures.tex").write_text(FIGURES_TEX)
    (out_dir / "media-paper.tex").write_text(build_paper_tex())


if __name__ == "__main__":
    main()
