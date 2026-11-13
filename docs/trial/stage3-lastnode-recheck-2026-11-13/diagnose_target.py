#!/usr/bin/env python3
"""Read-only first target-content difference context from retained PDFs.

The engine is not rerun.  This uses the same public ``page_content`` helper as
the strict comparer and records a short canonical-content window plus extracted
page text for the first target-differing page of each case.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path

import pymupdf as fitz

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench/texbench"))
from texbench.compare import first_byte_difference, page_content  # noqa: E402

CASES = ["arxiv-2611.14492", "arxiv-2611.14514", "arxiv-2611.14140"]


def window(data: bytes, offset: int, radius: int = 180) -> str:
    start = max(0, offset - radius)
    return data[start:offset + radius].decode("latin-1", errors="replace")


def main() -> int:
    root = Path(sys.argv[1])
    findings = {}
    for ident in CASES:
        case = json.loads((root / "cases" / ident / "case.json").read_text())
        page = (case.get("first_target_divergence") or {}).get("page")
        if page is None:
            continue
        reference_pdf = Path(case["reference_pdf"])
        candidate_pdf = Path(case["candidate_pdf"])
        with fitz.open(reference_pdf) as ref, fitz.open(candidate_pdf) as cand:
            ref_content = page_content(ref, ref[page - 1])
            cand_content = page_content(cand, cand[page - 1])
            offset = first_byte_difference(ref_content, cand_content)
            findings[ident] = {
                "page": page,
                "first_different_byte": offset,
                "reference_tokens": len(ref_content.split()),
                "candidate_tokens": len(cand_content.split()),
                "reference_content_window": window(ref_content, offset or 0),
                "candidate_content_window": window(cand_content, offset or 0),
                "reference_page_text_prefix": ref[page - 1].get_text()[:400],
                "candidate_page_text_prefix": cand[page - 1].get_text()[:400],
                "claim": "first differing canonical page-content byte only; no root-cause claim",
            }
        (root / "cases" / ident / "target-diff.json").write_text(
            json.dumps(findings[ident], indent=1) + "\n")
    (root / "target-diagnostics.json").write_text(
        json.dumps(findings, indent=1) + "\n")
    print(json.dumps({key: {k: value[k] for k in
                            ("page", "first_different_byte", "reference_tokens",
                             "candidate_tokens")}
                      for key, value in findings.items()}, indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
