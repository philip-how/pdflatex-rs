#!/usr/bin/env python3
"""Derive exact per-site allocation/copy bounds from the temporary histogram.

The instrumented source records, per `TokenList` constructor call site:
calls, tokens, Vec capacity slack bytes, max length and a 12-bucket length
histogram.  `Vec` growth for a 4-byte `Token` starts at capacity 4 and doubles,
so the number of allocations for a list of length L is:
  0                         L == 0
  1 + ceil(log2(ceil(L/4))) L > 0
Buckets 129-512, 513-2048 and 2049+ span more than one capacity step; those
are reported as a min-max range.
"""
from __future__ import annotations

import json
import math
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw"


def allocs_bounds(bucket: int, count: int) -> tuple[int, int]:
    # (minimum, maximum) allocations per list in this bucket.
    fixed = {0: (0, 0), 1: (1, 1), 2: (1, 1), 3: (1, 1), 4: (2, 2),
             5: (3, 3), 6: (4, 4), 7: (5, 5), 8: (6, 6),
             9: (7, 8), 10: (9, 10), 11: (11, 14)}
    lo, hi = fixed[bucket]
    return count * lo, count * hi


def parse(path: Path) -> list[dict]:
    rows = []
    for line in path.read_text().splitlines():
        if not line.startswith("TLSITE "):
            continue
        d = dict(re.findall(r"(\w+)=(\S+)", line))
        d["hist"] = [int(x) for x in
                     re.search(r"hist=\[(.*?)\]", line).group(1).split(",")]
        for k in ("kind", "calls", "tokens", "slack_bytes", "max_len"):
            d[k] = int(d[k])
        d["loc"] = d["loc"].split("crates/lrs-vm/src/")[-1]
        rows.append(d)
    return rows


def main() -> int:
    out = {}
    for case in ("arxiv-2611.14493", "arxiv-2401.02010"):
        rows = parse(RAW / f"tl-site-lines-{case}.txt")
        sites = []
        for r in rows:
            alloc_lo = alloc_hi = 0
            for b, c in enumerate(r["hist"]):
                lo, hi = allocs_bounds(b, c)
                alloc_lo += lo
                alloc_hi += hi
            # final capacity slots: tokens + slack bytes / size_of(Token)=4
            cap_slots = r["tokens"] + r["slack_bytes"] // 4
            nonempty = r["calls"] - r["hist"][0]
            # First allocation copies nothing; every later growth copies the
            # old capacity, so copied slots = final capacity - 4 per nonempty.
            copy_slots = max(0, cap_slots - 4 * nonempty)
            # The push-growth model is valid only where the input Vec was built
            # by repeated pushes from `Vec::new`: the two assignment sites use
            # `scan_toks`.  `from_slice` and the back_list projection do not.
            push_built = (r["kind"] == 0 and r["loc"] in
                          ("assign.rs:133:20", "assign.rs:744:27"))
            sites.append({
                "kind": ["new", "from_slice", "back_list"][r["kind"]],
                "loc": r["loc"],
                "calls": r["calls"],
                "tokens": r["tokens"],
                "slack_bytes": r["slack_bytes"],
                "cap_slots": cap_slots,
                "nonempty": nonempty,
                "push_built": push_built,
                "allocs_min": alloc_lo if push_built else None,
                "allocs_max": alloc_hi if push_built else None,
                "realloc_copy_bytes_min":
                    copy_slots * 4 if push_built else None,
                "max_len": r["max_len"],
                "hist": r["hist"],
            })
        out[case] = sites
    (RAW / "derived-site-counts.json").write_text(json.dumps(out, indent=2))

    for case, sites in out.items():
        print(f"== {case} ==")
        for s in sites:
            if s["loc"] in ("assign.rs:133:20", "assign.rs:744:27",
                            "scan.rs:1034:14", "scan.rs:1044:18",
                            "scan.rs:1050:18", "scan.rs:1095:14",
                            "expand.rs:25:13", "expand.rs:30:9"):
                print(f"{s['kind']:10} {s['loc']:18} calls={s['calls']:>8} "
                      f"tokens={s['tokens']:>9} cap_slots={s['cap_slots']:>9} "
                      f"allocs={s['allocs_min']}..{s['allocs_max']} "
                      f"realloc_copy={0 if s['realloc_copy_bytes_min'] is None else s['realloc_copy_bytes_min']/1e6:.2f}MB")
        seam = [s for s in sites
                if s["loc"] in ("assign.rs:133:20", "assign.rs:744:27")]
        print("assignment seam totals: calls={} tokens={} "
              "allocs={}..{} realloc_copy={:.2f}MB cap_slots={}".format(
                  sum(s["calls"] for s in seam),
                  sum(s["tokens"] for s in seam),
                  sum(s["allocs_min"] for s in seam),
                  sum(s["allocs_max"] for s in seam),
                  sum(s["realloc_copy_bytes_min"] for s in seam) / 1e6,
                  sum(s["cap_slots"] for s in seam)))
        double = [s for s in sites
                  if s["kind"] == "back_list" and s["loc"] in
                  ("scan.rs:1034:14", "scan.rs:1050:18")]
        print("double-copy back_list sites: calls={} tokens={}".format(
            sum(s["calls"] for s in double),
            sum(s["tokens"] for s in double)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
