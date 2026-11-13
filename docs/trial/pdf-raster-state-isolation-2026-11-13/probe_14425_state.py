#!/usr/bin/env python3
"""14425: show the MuPDF per-document inspection/render cache boundary.

Read-only.  A fresh handle renders the retained reference and candidate PDFs
identically.  Inspecting a document handle (get_image_info(hashes=True) changes
the cached image decode state) makes that same handle render 16,420 pixels
differently; a fresh uninspected handle remains correct.
"""
import argparse
import hashlib

import pymupdf as fitz

REF = ("/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13/"
       "reference-work/arxiv-2611.14425/work/Revised_Template.pdf")
CAND = ("/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-native-pilot-2026-11-13/"
        "cases/arxiv-2611.14425/candidate/Revised_Template.pdf")
PAGE = 3
DPI = 144


def render(page):
    pix = page.get_pixmap(dpi=DPI, colorspace=fitz.csRGB, alpha=False, annots=True)
    return pix.samples


def changed(a, b):
    pixels = [p for p in range(len(a) // 3) if a[3 * p:3 * p + 3] != b[3 * p:3 * p + 3]]
    if not pixels:
        return 0, None
    width = 1224  # 612 bp at 144 dpi
    xs, ys = [p % width for p in pixels], [p // width for p in pixels]
    return len(pixels), (min(xs), min(ys), max(xs), max(ys))


def digest(samples):
    return hashlib.sha256(samples).hexdigest()[:16]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--reference", default=REF)
    parser.add_argument("--candidate", default=CAND)
    args = parser.parse_args()
    for side, path in (("ref", args.reference), ("cand", args.candidate)):
        with fitz.open(path) as doc:
            direct = render(doc[PAGE])
        with fitz.open(path) as doc:
            doc[PAGE].get_image_info(hashes=True)
            inspected = render(doc[PAGE])
        with fitz.open(path) as doc:
            fresh = render(doc[PAGE])
        count, bbox = changed(direct, inspected)
        print(side, "direct", digest(direct), "same-handle-after-inspect", digest(inspected),
              "changed", count, "bbox", bbox, "fresh-after-inspect", digest(fresh),
              "fresh-equals-direct", direct == fresh)
    with fitz.open(args.reference) as a, fitz.open(args.candidate) as b:
        print("fresh reference == fresh candidate:", render(a[PAGE]) == render(b[PAGE]))


if __name__ == "__main__":
    main()
