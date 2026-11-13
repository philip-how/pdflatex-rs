#!/usr/bin/env python3
"""14493: compare retained PDF ToUnicode objects and identical content streams.

Read-only. Paths are the retained stage-5 pilot/reference artifacts.
"""
import hashlib
import re

import pikepdf

CAND = "/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-native-pilot-2026-11-13/cases/arxiv-2611.14493/candidate"
REF = "/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13/reference-work/arxiv-2611.14493/work"


def map_for(pdf, page_no, base):
    page = pdf.pages[page_no - 1]
    for name, font in page.Resources["/Font"].items():
        if base in str(font.get("/BaseFont", "")):
            cmap = font.get("/ToUnicode").read_bytes()
            text = cmap.decode("latin1")
            pairs = {}
            for lo, hi, value in re.findall(
                    r"^<([0-9A-Fa-f]{2})>\s*<([0-9A-Fa-f]{2})>\s*<([0-9A-Fa-f]+)>",
                    text, re.M):
                base = int(value, 16)
                for offset in range(int(hi, 16) - int(lo, 16) + 1):
                    pairs[f"{int(lo, 16) + offset:02X}"] = f"{base + offset:04X}"
            for code, value in re.findall(
                    r"^<([0-9A-Fa-f]{2})>\s*<([0-9A-Fa-f]+)>", text, re.M):
                pairs.setdefault(code.upper(), value.upper())
            return name, cmap, pairs
    raise SystemExit(f"missing {base} on page {page_no}")


def main():
    ref = pikepdf.open(f"{REF}/main.pdf")
    cand = pikepdf.open(f"{CAND}/main.pdf")
    for page in range(1, 11):
        rb = ref.pages[page - 1].Contents.read_bytes()
        cb = cand.pages[page - 1].Contents.read_bytes()
        print(f"content p{page}: equal={rb == cb} "
              f"sha={hashlib.sha256(rb).hexdigest()}")
    for page, base, codes in ((1, "CMSY9", ("0F",)),
                              (9, "CMMI8", ("72", "6D"))):
        rn, rc, rm = map_for(ref, page, base)
        cn, cc, cm = map_for(cand, page, base)
        print(f"\np{page} {base}: ref={rn} cand={cn}")
        print(f"  ref cmap sha={hashlib.sha256(rc).hexdigest()}")
        print(f"  cand cmap sha={hashlib.sha256(cc).hexdigest()}")
        for code in codes:
            print(f"  code {code}: ref={rm.get(code)} cand={cm.get(code)}")
    for wanted in (b"TeX-OMS-0", b"TeX-MI-H", b"TeX-OT1-0"):
        present = any(
            isinstance(o, pikepdf.Stream) and wanted in o.read_bytes()
            for o in cand.objects
        )
        print(f"candidate contains {wanted.decode()}: {present}")
    log = open(f"{CAND}/main.log", encoding="latin1").read()
    hit = [line for line in log.splitlines() if "cmap" in line and "Warning" in line]
    print("candidate cmap log:", hit)


if __name__ == "__main__":
    main()
