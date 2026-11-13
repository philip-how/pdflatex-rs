#!/usr/bin/env python3
"""Read-only glyph-origin comparison for 2301.05280 page 18, entry [16]."""
import json
from pathlib import Path
import pymupdf as fitz

CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-native-pilot-2026-11-13")
PDFS = {
    "reference": CACHE / "cases/arxiv-2301.05280/pdf/reference.pdf",
    "candidate": CACHE / "cases/arxiv-2301.05280/pdf/candidate.pdf",
}

out = {"page": 18, "entry": "[16] Chen, Bang-Yen.", "sides": {}}
for side, path in PDFS.items():
    doc = fitz.open(path)
    page = doc[17]
    headers = []
    for block in page.get_text("rawdict")["blocks"]:
        for line in block.get("lines", []):
            for span in line["spans"]:
                text = "".join(c["c"] for c in span["chars"])
                if "Bang-Yen" in text or "Complex extensors" in text:
                    headers.append({"text": text, "font": span["font"],
                                    "size": span["size"],
                                    "chars": [[c["c"], c["origin"], c["bbox"][2] - c["bbox"][0]]
                                              for c in span["chars"]]})
    out["sides"][side] = {"mediabox": list(page.rect), "spans": headers}
    doc.close()
print(json.dumps(out, indent=1))
