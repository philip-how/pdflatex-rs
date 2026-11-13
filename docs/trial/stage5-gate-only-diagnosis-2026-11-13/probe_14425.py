#!/usr/bin/env python3
"""14425: reproduce the raster record as a PyMuPDF image-inspection state effect.

Read-only. Direct page render is exact; get_image_info(hashes=True) before
rendering changes that same document's subsequent render to the recorded
16,420-pixel difference. Both retained PDFs produce the same altered render.
"""
import hashlib

import pymupdf as fitz

REF = "/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13/reference-work/arxiv-2611.14425/work/Revised_Template.pdf"
CAND = "/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-native-pilot-2026-11-13/cases/arxiv-2611.14425/candidate/Revised_Template.pdf"
DPI = 144


def render(page):
    pix = page.get_pixmap(dpi=DPI, colorspace=fitz.csRGB, alpha=False, annots=True)
    return pix.samples, pix.width, pix.height


def snap(page):
    return hashlib.sha256(render(page)[0]).hexdigest()[:16]


def diff(a, b, width):
    n = 0
    xs, ys = [], []
    for p in range(len(a) // 3):
        if a[3 * p:3 * p + 3] != b[3 * p:3 * p + 3]:
            n += 1
            xs.append(p % width)
            ys.append(p // width)
    return n, (min(xs), min(ys), max(xs), max(ys)) if xs else None


def main():
    for side, path in (("ref", REF), ("cand", CAND)):
        pdf = fitz.open(path)
        page = pdf[3]
        direct = render(page)[0]
        print(side, "direct", snap(page), len(direct))
        page.get_image_info(hashes=True)
        inspected = render(page)[0]
        print(side, "after get_image_info(hashes=True)", snap(page))
        n, bbox = diff(direct, inspected, 1224)
        print(side, "changed pixels", n, "bbox", bbox, "of", len(direct) // 3)
        # content stream hashes, read through the PDF object layer
        for pno in range(5):
            data = pdf[pno].read_contents()
            print(side, "content", pno + 1, hashlib.sha256(data).hexdigest()[:12])
        pdf.close()


if __name__ == "__main__":
    main()
