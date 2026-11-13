#!/usr/bin/env python3
"""Targeted read-only form graph accounting for 2301.08149 (no comparison)."""
import hashlib
import json
from pathlib import Path
import pikepdf

BUDGET = 500_000
CACHE = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-native-pilot-2026-11-13")
REF6 = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13")
PATHS = {
    "reference": REF6 / "reference-work/arxiv-2301.08149/work/polynomials.pdf",
    "candidate": CACHE / "cases/arxiv-2301.08149/candidate/polynomials.pdf",
}


def parse(stream):
    return pikepdf.parse_content_stream(stream)


def stream_sha(stream):
    return hashlib.sha256(stream.read_bytes()).hexdigest()


def inspect_form(target, depth, seen):
    ins = parse(target)
    dos = []
    for i in ins:
        if str(getattr(i, "operator", "")) == "Do":
            dos.append(str(i.operands[0]))
    return {
        "objgen": list(target.objgen),
        "instructions": len(ins),
        "do_names": dos,
        "sha256": stream_sha(target),
        "own_resources": "/Resources" in target,
        "bbox": [float(x) for x in target.get("/BBox", [])],
        "matrix": [float(x) for x in target.get("/Matrix", [])],
        "depth": depth,
    }


def main():
    out = {"budget": BUDGET, "sides": {}}
    for side, path in PATHS.items():
        side_out = {"bytes": path.stat().st_size, "pages": []}
        with pikepdf.open(path) as pdf:
            for index, page in enumerate(pdf.pages):
                ins = parse(page)
                resources = page.Resources
                dos = []
                for i in ins:
                    if str(getattr(i, "operator", "")) != "Do":
                        continue
                    target = resources.get("/XObject", {}).get(str(i.operands[0]))
                    dos.append(inspect_form(target, 1, set()) if target is not None else {"missing": str(i.operands[0])})
                record = {"page": index + 1, "page_instructions": len(ins),
                          "top_do": dos,
                          "top_level_total": len(ins) + sum(d.get("instructions", 0) for d in dos)}
                side_out["pages"].append(record)
                print(side, "page", index + 1, "page_instr", len(ins),
                      "forms", [(d.get("objgen"), d.get("instructions"), d.get("do_names")) for d in dos],
                      flush=True)
        out["sides"][side] = side_out
    Path(__file__).with_name("form-graph-targeted.json").write_text(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
