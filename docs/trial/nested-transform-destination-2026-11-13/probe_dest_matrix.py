#!/usr/bin/env python3
"""Read-only destination/cursor comparison for nested destination probes.

Usage:
  probe_dest_matrix.py REF.pdf CAND.pdf [REF.aux CAND.aux]

Prints page count, each named destination's page and XYZ coordinates, the
differing destinations, page-content stream equality counts, and any
\\spsave lines written by \\pdfsavepos.  No engine or PDF is modified.
"""
from __future__ import annotations

import hashlib
import sys

import pikepdf


def dests(path: str) -> tuple[int, dict[str, tuple[int, str, tuple[float, ...]]]]:
    pdf = pikepdf.open(path)
    page_index = {page.obj.objgen: i + 1 for i, page in enumerate(pdf.pages)}
    out: dict[str, tuple[int, str, tuple[float, ...]]] = {}

    def walk(node) -> None:
        if isinstance(node, pikepdf.Array):
            for item in node:
                walk(item)
        elif isinstance(node, pikepdf.Dictionary):
            names = node.get("/Names")
            if names is not None:
                for i in range(0, len(names), 2):
                    value = names[i + 1]
                    d = value.get("/D") if isinstance(value, pikepdf.Dictionary) else value
                    if not isinstance(d, pikepdf.Array):
                        continue
                    page = page_index.get(d[0].objgen) if hasattr(d[0], "objgen") else 0
                    kind = str(d[1])
                    nums = (float(d[2]), float(d[3]))
                    out[str(names[i])] = (page, kind, nums)
            if "/Kids" in node:
                walk(node["/Kids"])

    walk(pdf.Root.Names.Dests)
    return len(pdf.pages), out


def contents(path: str) -> list[str]:
    pdf = pikepdf.open(path)
    return [
        hashlib.sha256(page.Contents.read_bytes()).hexdigest()
        for page in pdf.pages
    ]


def spsave(path: str) -> list[str]:
    return [
        line.strip()
        for line in open(path, encoding="latin-1")
        if "spsave" in line
    ]


def main(argv: list[str]) -> int:
    if len(argv) not in (3, 5):
        print(__doc__, file=sys.stderr)
        return 2
    ref_pdf, cand_pdf = argv[1], argv[2]
    (ref_pages, ref), (cand_pages, cand) = dests(ref_pdf), dests(cand_pdf)
    print(f"pages ref={ref_pages} cand={cand_pages}")
    keys = sorted(set(ref) | set(cand))
    for key in keys:
        if ref.get(key) != cand.get(key):
            print(f"DIFF {key}: ref={ref.get(key)} cand={cand.get(key)}")
    equal = sum(a == b for a, b in zip(contents(ref_pdf), contents(cand_pdf)))
    print(f"content streams equal: {equal}/{max(ref_pages, cand_pages)}")
    print(f"destinations ref={len(ref)} cand={len(cand)}")
    if len(argv) == 5:
        for label, path in (("ref", argv[3]), ("cand", argv[4])):
            for line in spsave(path):
                print(f"{label} {line}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
