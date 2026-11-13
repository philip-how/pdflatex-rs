#!/usr/bin/env python3
"""14505: print the table.8 named destination and prove the rest is identical.

Read-only. Paths are the retained stage-5 pilot/reference artifacts.
"""
import hashlib

import pikepdf

CAND = "/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-native-pilot-2026-11-13/cases/arxiv-2611.14505/candidate/main.pdf"
REF = "/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13/reference-work/arxiv-2611.14505/work/main.pdf"


def dests(pdf):
    page_index = {page.obj.objgen: i + 1 for i, page in enumerate(pdf.pages)}
    out = {}

    def walk(node):
        if isinstance(node, pikepdf.Array):
            for item in node:
                walk(item)
        elif isinstance(node, pikepdf.Dictionary):
            names = node.get("/Names")
            if names is not None:
                for i in range(0, len(names), 2):
                    value = names[i + 1]
                    d = value.get("/D") if isinstance(value, pikepdf.Dictionary) else None
                    if isinstance(d, pikepdf.Array) and len(d) >= 4:
                        page = page_index.get(d[0].objgen) if hasattr(d[0], "objgen") else None
                        out[str(names[i])] = (page, str(d[1]), float(d[2]), float(d[3]))
            if "/Kids" in node:
                walk(node["/Kids"])

    walk(pdf.Root.Names.Dests)
    return out


def main():
    ref = pikepdf.open(REF)
    cand = pikepdf.open(CAND)
    rd, cd = dests(ref), dests(cand)
    print("dest count", len(rd), len(cd))
    for key in ("table.7", "table.8", "table.9"):
        print(key, "ref", rd.get(key), "cand", cd.get(key))
    bad = {k: (rd.get(k), cd.get(k)) for k in set(rd) | set(cd) if rd.get(k) != cd.get(k)}
    print("all differing destinations:", bad)
    for page in range(1, 52):
        rb = ref.pages[page - 1].Contents.read_bytes()
        cb = cand.pages[page - 1].Contents.read_bytes()
        if rb != cb:
            print("content differs page", page)
    print("page-34 content sha",
          hashlib.sha256(ref.pages[33].Contents.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
