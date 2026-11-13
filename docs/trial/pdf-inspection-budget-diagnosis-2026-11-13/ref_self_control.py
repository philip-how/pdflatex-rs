#!/usr/bin/env python3
"""Control: run the public comparer on the pristine reference against itself.

This is read-only.  It deliberately uses the unmodified public
``texbench.compare.compare_pdfs``; if the reference alone exceeds the
semantic-graph inspection budget, the same ValueError is expected.  No
gate/target verdict is produced by this control.
"""

from __future__ import annotations

from pathlib import Path
import traceback

from texbench.compare import compare_pdfs

REFERENCE = Path(
    "/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13/"
    "reference-work/arxiv-2611.14517/work/main.pdf")
OUTPUT = Path(
    "/home/philip/.cache/latex-rs-build-tmp/"
    "pdf-inspection-budget-diagnosis-2026-11-13/raw/ref-self")

try:
    result = compare_pdfs(REFERENCE, REFERENCE, OUTPUT)
except Exception:
    traceback.print_exc()
    print("CONTROL_RESULT=error")
else:
    print("CONTROL_RESULT=returned "
          f"gate={result['gate_passed']} target={result['target_passed']}")
