#!/usr/bin/env python3
"""Compare an pdflatex-rs PDF with its committed pinned-pdfTeX oracle.

Checks, independently:
  * page count;
  * each page MediaBox (`page.rect`);
  * the decompressed content stream after whitespace-only normalization;
  * a 144 dpi RGB raster from the same renderer (PyMuPDF).

The normalizer only collapses whitespace.  It never removes operators or
rewrites numbers, so a missing/extra paint operation or a moved coordinate
is a failure.  Usage: pdf-verify.py OURS.pdf ORACLE.pdf
"""

from __future__ import annotations

import sys
import math

try:
    import fitz  # PyMuPDF
except ImportError as exc:  # pragma: no cover - environment guard
    print(f"pdf-verify: PyMuPDF is required: {exc}", file=sys.stderr)
    raise SystemExit(2)


def normalized(stream: str) -> str:
    return " ".join(stream.split())


def first_diff(a: bytes, b: bytes) -> int:
    for index, (x, y) in enumerate(zip(a, b)):
        if x != y:
            return index
    return min(len(a), len(b))


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: pdf-verify.py OURS.pdf ORACLE.pdf", file=sys.stderr)
        return 2
    ours_path, oracle_path = sys.argv[1], sys.argv[2]
    ours = fitz.open(ours_path)
    oracle = fitz.open(oracle_path)
    errors: list[str] = []
    if ours.page_count != oracle.page_count:
        errors.append(
            f"page count: ours {ours.page_count}, oracle {oracle.page_count}"
        )
    for index in range(min(ours.page_count, oracle.page_count)):
        op = ours[index]
        rp = oracle[index]
        for field in ("x0", "y0", "x1", "y1"):
            a = getattr(op.mediabox, field)
            b = getattr(rp.mediabox, field)
            if not math.isfinite(a) or not math.isfinite(b):
                errors.append(f"page {index} MediaBox {field} is not finite")
            elif abs(a - b) > 1e-6:
                errors.append(
                    f"page {index} MediaBox {field}: ours {a!r}, oracle {b!r}"
                )
        os = normalized(op.read_contents().decode("latin1"))
        rs = normalized(rp.read_contents().decode("latin1"))
        if os != rs:
            errors.append(
                f"page {index} normalized stream differs:\n  ours:   {os}\n  oracle: {rs}"
            )
        pix_o = op.get_pixmap(dpi=144, colorspace=fitz.csRGB, alpha=False)
        pix_r = rp.get_pixmap(dpi=144, colorspace=fitz.csRGB, alpha=False)
        if (pix_o.width, pix_o.height) != (pix_r.width, pix_r.height):
            errors.append(
                f"page {index} raster size: ours {pix_o.width}x{pix_o.height}, "
                f"oracle {pix_r.width}x{pix_r.height}"
            )
        elif pix_o.samples != pix_r.samples:
            at = first_diff(pix_o.samples, pix_r.samples)
            errors.append(
                f"page {index} 144dpi raster differs at sample {at} "
                f"(ours {pix_o.samples[at]}, oracle {pix_r.samples[at]})"
            )
    if errors:
        for error in errors:
            print(error, file=sys.stderr)
        return 1
    print(
        f"pdf-verify: {ours.page_count} page(s), media, normalized streams and "
        f"144 dpi rasters match {oracle_path}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
