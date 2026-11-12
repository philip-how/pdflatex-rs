#!/usr/bin/env python3
"""Report-local replay driver for the stage-1 corpus pilot.

Uses only the existing public texbench runner.  It never edits the harness,
never applies source fixes, and refuses to reuse an evidence directory.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path

MANIFEST = Path(__file__).resolve().parent / "pilot.json"
ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "bench/texbench"))
from texbench.corpus import tree_digest  # noqa: E402
from texbench.runner import run  # noqa: E402


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, help="fresh evidence directory (outside git)")
    parser.add_argument("--ids", nargs="*", help="subset of ids; default all")
    parser.add_argument("--timeout", type=float, default=120)
    parser.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()

    manifest = json.loads(MANIFEST.read_text())
    selected = [x for x in manifest["cases"] if not args.ids or x["id"] in args.ids]
    unknown = set(args.ids or []) - {x["id"] for x in manifest["cases"]}
    if unknown:
        parser.error(f"unknown ids: {sorted(unknown)}")
    for case in selected:
        actual = tree_digest(Path(case["source_path"]))
        if actual != case["source_tree_sha256"]:
            print(f"{case['id']}: source tree hash mismatch: {actual}", file=sys.stderr)
            return 1
    print(f"verified {len(selected)} source tree(s)")
    if args.verify_only:
        return 0
    if not args.output:
        parser.error("--output is required unless --verify-only is used")
    output = args.output.resolve()
    if output.exists():
        parser.error(f"refusing to reuse existing evidence directory: {output}")

    engine = manifest["engine"]
    os.environ["TMPDIR"] = "/var/tmp"
    cases = [{"id": x["id"], "suite": "pilot", "source": Path(x["source_path"]),
              "main": x["main_tex"], "features": []} for x in selected]
    report = run(cases, [engine["binary"], f"-fmt={engine['format']}",
                         "-interaction=nonstopmode", "{main}"], output,
                 dpi=144, timeout=args.timeout, max_passes=4,
                 variant="unmodified", candidate="custom-stage1")
    summary = []
    for case in report["cases"]:
        summary.append({"id": case["id"], "status": case["status"],
                        "gate_passed": case.get("gate_passed"),
                        "target_passed": case.get("target_passed"),
                        "aux_passed": case.get("auxiliary", {}).get("passed"),
                        "pages": len(case.get("comparison", {}).get("pages", []))})
    print(json.dumps(summary, indent=1))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
