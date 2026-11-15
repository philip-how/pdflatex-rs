#!/usr/bin/env python3
"""Enforce the predeclared untimed flush counter gate."""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CACHE = Path.home() / ".cache/latex-rs-perf-flush-node-clone-2026-11-15"
EXPECTED_VISITS = {
    "long": 691_300,
    "arxiv-2611.14493": 539_619,
    "arxiv-2401.02010": 588_099,
}
IDENTITY_KEYS = [
    "calls", "visits", "heap_visits", "span_heads", "span_frees",
    "next_slots", "child_slots", "child_ids", "child_digest",
    "child_digest2", "free_count", "free_digest", "free_digest2",
    "depth", "span_depth", "free_head", "free_tail",
]
VARIANT_KEYS = ["variant", "visits", "child_slots", "heap"]


def parse(lines: list[str]) -> dict:
    out = {"variants": {}}
    for line in lines:
        items = line.split()[1:]
        if not items:
            continue
        if items[0].startswith("variant="):
            fields = dict(item.split("=", 1) for item in items)
            name = fields.pop("variant")
            out["variants"][name] = fields
            continue
        fields = {}
        for key, value in re.findall(r"(\w+)=(\[[^\]]*\]|\S+)", line):
            if key in ("free_head", "free_tail"):
                fields[key] = value
            elif key in ("child_digest", "child_digest2", "free_digest", "free_digest2"):
                fields[key] = f"{int(value, 16):016x}"
            else:
                fields[key] = int(value, 0)
        out.update(fields)
    return out


def main() -> int:
    records = json.loads((CACHE / "counters" / "records.json").read_text())
    by = {(r["case"], r["engine"]): r for r in records}
    result = {"pass": True, "cases": {}}
    for case, expected in EXPECTED_VISITS.items():
        base = parse(by[(case, "base")]["counter"])
        cand = parse(by[(case, "candidate")]["counter"])
        problems = []
        if base["visits"] != expected:
            problems.append(f"base visits {base['visits']} != {expected}")
        if cand["visits"] != expected:
            problems.append(f"candidate visits {cand['visits']} != {expected}")
        if base["slot_clones"] != base["visits"]:
            problems.append(f"base slot clones {base['slot_clones']} != visits")
        if base["node_clones"] != base["visits"]:
            problems.append(f"base node clones {base['node_clones']} != visits")
        if cand["slot_clones"] != 0:
            problems.append(f"candidate slot clones {cand['slot_clones']} != 0")
        if cand["node_clones"] != 0:
            problems.append(f"candidate node clones {cand['node_clones']} != 0")
        for key in IDENTITY_KEYS:
            if base[key] != cand[key]:
                problems.append(f"{key}: {base[key]} != {cand[key]}")
        if base["variants"] != cand["variants"]:
            problems.append("per-variant records differ")
        for variant, fields in base["variants"].items():
            if set(fields) != set(VARIANT_KEYS[1:]):
                problems.append(f"variant {variant} malformed")
        base_files = by[(case, "base")]["produced"]
        cand_files = by[(case, "candidate")]["produced"]
        if base_files != cand_files:
            problems.append("produced PDF/log/aux file hashes differ")
        result["cases"][case] = {
            "expected_visits": expected,
            "base_visits": base["visits"],
            "candidate_visits": cand["visits"],
            "base_slot_clones": base["slot_clones"],
            "base_node_clones": base["node_clones"],
            "candidate_slot_clones": cand["slot_clones"],
            "candidate_node_clones": cand["node_clones"],
            "child_digest": base["child_digest"],
            "child_count": base["child_slots"],
            "free_digest": base["free_digest"],
            "free_count": base["free_count"],
            "span_frees": base["span_frees"],
            "variant_count": len(base["variants"]),
            "produced_file_count": len(base_files),
            "problems": problems,
            "pass": not problems,
        }
        result["pass"] = result["pass"] and not problems
    (HERE.parent / "evidence" / "counter-gate.json").write_text(
        json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))
    return 0 if result["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
