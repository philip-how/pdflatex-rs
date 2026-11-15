#!/usr/bin/env python3
"""Attribute existing lrsprof samples to NodeArena sites. Read-only analysis."""
import collections
import glob
import json
import os
import pickle
import subprocess
from pathlib import Path

REPO = Path("/home/philip/.t3/worktrees/latex-rs/t3-0fb3a12e-ecf33b8ab47e7bea")
PROF = REPO / "docs/trial/performance-reviewed-current-2026-11-15/profile"
BIN = Path.home() / ".cache/latex-rs-perf-reviewed-current-2026-11-15/bin/lrs-vm-profile"
CACHE = Path.home() / ".cache/latex-rs-node-access-clone-2026-11-15"
CASES = ["long", "arxiv-2611.14493", "arxiv-2401.02010"]


def load_stacks(case):
    out = []
    for f in sorted((PROF / "raw" / case).glob("*-stacks.txt")):
        for line in f.read_text().splitlines():
            line = line.strip()
            if not line or line.startswith("base "):
                continue
            out.append(line.split())
    return out


def main():
    stacks = {c: load_stacks(c) for c in CASES}
    addrs = sorted({a for ss in stacks.values() for s in ss for a in s if ":" not in a},
                   key=lambda x: int(x, 16))
    r = subprocess.run(["addr2line", "-a", "-f", "-C", "-i", "-e", str(BIN)]
                       + ["0x" + a for a in addrs],
                       capture_output=True, text=True).stdout.splitlines()
    inn = {}
    cur = first = None
    i = 0
    while i < len(r):
        line = r[i]
        if line.startswith("0x"):
            if cur is not None:
                inn[cur] = first
            cur = format(int(line, 16), "x")
            first = None
            i += 1
            if i < len(r) and not r[i].startswith("0x"):
                first = r[i]
                i += 2
        else:
            i += 1
    if cur is not None:
        inn[cur] = first

    def fn(a):
        return inn.get(a, "lib") if ":" not in a else "lib"

    result = {}
    for case in CASES:
        ss = stacks[case]
        n = len(ss)
        rec = {"samples": n}
        for arm in ["flush_node_list", "copy_node_list"]:
            sel = [s for s in ss if any(fn(a).endswith("NodeArena>::" + arm) for a in s)]
            leaves = collections.Counter(fn(s[0]) for s in sel)
            rec[arm] = {"inclusive_samples": len(sel),
                        "leaves": dict(leaves.most_common())}
        for cname, pat in [("Node_clone", "Node as core::clone::Clone>::clone"),
                           ("NodeSlot_clone", "NodeSlot as core::clone::Clone>::clone")]:
            sel = [s for s in ss if fn(s[0]) == "<lrs_vm::nodes::" + pat.replace("NodeSlot", "NodeSlot") + ">"]
            # simpler: prefix match below
        for cname in ["<lrs_vm::nodes::Node as core::clone::Clone>::clone",
                      "<lrs_vm::nodes::NodeSlot as core::clone::Clone>::clone"]:
            sel = [s for s in ss if fn(s[0]) == cname]
            rec[cname] = {"leaf_samples": len(sel),
                          "parents": dict(collections.Counter(fn(s[1]) if len(s) > 1 else "root" for s in sel).most_common())}
        # clone union under flush
        sel = []
        for s in ss:
            if not any(fn(a).endswith("NodeArena>::flush_node_list") for a in s):
                continue
            if any(fn(a).endswith("Node as core::clone::Clone>::clone")
                   or fn(a).endswith("NodeSlot as core::clone::Clone>::clone") for a in s):
                sel.append(s)
        rec["flush_clone_union_samples"] = len(sel)
        result[case] = rec
    (CACHE / "raw/profile-attribution.json").write_text(json.dumps(result, indent=2) + "\n")
    for case, rec in result.items():
        print(case, "samples", rec["samples"],
              "flush incl", rec["flush_node_list"]["inclusive_samples"],
              "flush clone union", rec["flush_clone_union_samples"],
              "clone leaves", rec["<lrs_vm::nodes::Node as core::clone::Clone>::clone"]["leaf_samples"])


if __name__ == "__main__":
    main()
