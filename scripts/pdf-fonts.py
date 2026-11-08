#!/usr/bin/env python3
"""Compare PDF font identity, encoding and TFM widths semantically.

Usage: pdf-fonts.py OURS.pdf ORACLE.pdf

Subset tags are not semantic (full Type 1 embedding is permitted), so the
six-letter tag before '+' is stripped from /BaseFont.  For every page we
pair fonts by their resource name and require: Type1 identity, FirstChar,
LastChar, the /Widths array, /Encoding /Differences, and (when the oracle
has one) the decompressed /ToUnicode CMap.  Object numbers, font-file bytes
and descriptor-only metrics are intentionally not compared.
"""

import re
import sys

import fitz


def six_tag(name):
    return re.sub(r"^[A-Z]{6}\+", "", name)


def font_info(doc, page):
    result = []
    for xref, _ext, _kind, base, resource, _enc in page.get_fonts():
        body = doc.xref_object(xref)
        base_match = re.search(r"/BaseFont /([^\s/]+)", body)
        first = re.search(r"/FirstChar (\d+)", body)
        last = re.search(r"/LastChar (\d+)", body)
        widths = None
        wmatch = re.search(r"/Widths (\d+) 0 R", body)
        if wmatch:
            widths = " ".join(doc.xref_object(int(wmatch.group(1))).split())
        encoding = None
        ematch = re.search(r"/Encoding (\d+) 0 R", body)
        if ematch:
            encoding = " ".join(doc.xref_object(int(ematch.group(1))).split())
        tounicode = None
        tmatch = re.search(r"/ToUnicode (\d+) 0 R", body)
        if tmatch:
            tounicode = doc.xref_stream(int(tmatch.group(1))).decode("latin1")
        result.append(
            (
                resource,
                six_tag(base_match.group(1)) if base_match else None,
                int(first.group(1)) if first else None,
                int(last.group(1)) if last else None,
                widths,
                encoding,
                tounicode,
            )
        )
    result.sort(key=lambda entry: entry[0])
    return result


def main():
    ours_path, oracle_path = sys.argv[1], sys.argv[2]
    ours = fitz.open(ours_path)
    oracle = fitz.open(oracle_path)
    if len(ours) != len(oracle):
        raise SystemExit(f"font gate: page count {len(ours)} != {len(oracle)}")
    for page_no in range(len(ours)):
        a = font_info(ours, ours[page_no])
        b = font_info(oracle, oracle[page_no])
        if a != b:
            for index, (x, y) in enumerate(zip(a, b)):
                if x != y:
                    labels = [
                        "resource",
                        "BaseFont",
                        "FirstChar",
                        "LastChar",
                        "Widths",
                        "Encoding",
                        "ToUnicode",
                    ]
                    for label, u, v in zip(labels, x, y):
                        if u != v:
                            raise SystemExit(
                                f"font gate: page {page_no + 1} font {index} "
                                f"{label} differs:\nours:   {u!r}\noracle: {v!r}"
                            )
            raise SystemExit(
                f"font gate: page {page_no + 1} has {len(a)} fonts, "
                f"oracle has {len(b)}"
            )
    print(
        f"font gate: {len(ours)} page(s), identity/encoding/widths/ToUnicode match "
        f"{oracle_path}"
    )


if __name__ == "__main__":
    main()
