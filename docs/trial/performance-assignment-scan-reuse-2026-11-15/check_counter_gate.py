#!/usr/bin/env python3
"""Compare the two untimed counter runs and enforce the predeclared gate."""
from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CACHE = Path.home() / ".cache/latex-rs-perf-assignment-scan-2026-11-15"
CASES = {"arxiv-2611.14493": 600_000, "arxiv-2401.02010": 125_000}


def parse(path: Path) -> dict:
    line = next(ln for ln in path.read_text().splitlines()
                if ln.startswith("SCANASSIGN "))
    fields = {}
    for item in line.split()[1:]:
        key, value = item.split("=", 1)
        fields[key] = int(value, 16) if key == "digest" else int(value, 0)
    return fields


def main() -> int:
    out = {"pass": True, "cases": {}}
    for case, threshold in CASES.items():
        base = parse(CACHE / "counters/base" / f"{case}.txt")
        cand = parse(CACHE / "counters/candidate" / f"{case}.txt")
        growth_saved = base["growths"] - cand["growths"]
        bytes_saved = base["capacity_bytes"] - cand["capacity_bytes"]
        identity_keys = ("scans", "macro_def", "xpand", "nested", "max_depth",
                         "pushes", "extends", "ext_tokens", "out_scans",
                         "out_tokens", "digest", "path_normal",
                         "path_missing_rbrace", "path_done", "hash_brace")
        mismatches = [k for k in identity_keys if base[k] != cand[k]]
        ok = (growth_saved >= threshold and not mismatches)
        out["cases"][case] = {
            "threshold_growth_events": threshold,
            "base_growths": base["growths"],
            "candidate_growths": cand["growths"],
            "growth_events_saved": growth_saved,
            "base_capacity_added_bytes": base["capacity_bytes"],
            "candidate_capacity_added_bytes": cand["capacity_bytes"],
            "capacity_added_bytes_saved": bytes_saved,
            "digest": f"{base['digest']:016x}",
            "out_tokens": base["out_tokens"],
            "identity_mismatches": mismatches,
            "pass": ok,
        }
        out["pass"] = out["pass"] and ok
    (HERE / "evidence" / "counter-gate.json").write_text(
        json.dumps(out, indent=2) + "\n")
    print(json.dumps(out, indent=2))
    return 0 if out["pass"] else 1


if __name__ == "__main__":
    sys.exit(main())
