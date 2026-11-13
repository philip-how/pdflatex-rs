#!/usr/bin/env python3
"""Page-2/page-13 executed form-call tree for 2301.08149, checker-equivalent."""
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
PAGES = [2, 9, 13, 15]


def sha(stream):
    return hashlib.sha256(stream.read_bytes()).hexdigest()


def walk(stream, resources, stack=(), checked=None, depth=0, events=None, totals=None):
    if checked is None:
        checked = set()
    if events is None:
        events = []
    if totals is None:
        totals = {"executed_instructions": 0, "unique_stream_instructions": 0,
                  "unique_streams": set(), "cycle_calls": 0, "repeated_calls": 0,
                  "inherited_resource_calls": 0, "unhashed_resource_calls": 0}
    ins = pikepdf.parse_content_stream(stream)
    totals["executed_instructions"] += len(ins)
    for i in ins:
        if str(getattr(i, "operator", "")) != "Do":
            continue
        target = resources.get("/XObject", {}).get(str(i.operands[0]))
        if target is None or target.get("/Subtype") != pikepdf.Name.Form:
            continue
        identity = target.objgen
        own = "/Resources" in target
        nested = target.get("/Resources", resources)
        key = (identity, nested.objgen)
        event = {"name": str(i.operands[0]), "objgen": list(identity),
                 "own_resources": own, "nested_resources_objgen": list(nested.objgen),
                 "depth": depth, "instructions": len(pikepdf.parse_content_stream(target)),
                 "sha256": sha(target), "dedup_key": [list(x) for x in key],
                 "cycle": identity in stack, "dedup_hit": key in checked,
                 "resource_identity": list(nested.objgen)}
        events.append(event)
        if identity in stack:
            totals["cycle_calls"] += 1
            continue
        totals["unique_streams"].add(sha(target))
        if key in checked:
            totals["repeated_calls"] += 1
            continue
        if not own:
            totals["inherited_resource_calls"] += 1
            if nested.objgen == (0, 0):
                totals["unhashed_resource_calls"] += 1
        walk(target, nested, (*stack, identity), checked, depth + 1, events, totals)
        if nested.objgen != (0, 0):
            checked.add(key)
    return events, totals


def main():
    out = {"budget": BUDGET, "sides": {}}
    for side, path in PATHS.items():
        side_out = {}
        with pikepdf.open(path) as pdf:
            for page_no in PAGES:
                events, totals = walk(pdf.pages[page_no - 1], pdf.pages[page_no - 1].Resources)
                totals["unique_streams"] = len(totals["unique_streams"])
                side_out[f"page{page_no}"] = {"events": events, "totals": totals}
        out["sides"][side] = side_out
    Path(__file__).with_name("form-call-tree.json").write_text(json.dumps(out, indent=1))
    for side, pages in out["sides"].items():
        for page, data in pages.items():
            print(side, page, json.dumps(data["totals"]))
            for e in data["events"]:
                print("  ", e["name"], e["objgen"], "instr", e["instructions"],
                      "ownres", e["own_resources"], "nested", e["nested_resources_objgen"],
                      "cycle", e["cycle"], "hit", e["dedup_hit"], "sha", e["sha256"][:16])


if __name__ == "__main__":
    main()
