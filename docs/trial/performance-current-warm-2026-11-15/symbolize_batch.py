#!/usr/bin/env python3
"""Batch-symbolize lrsprof stacks with addr2line (one process per case).

The retained 2026-11-11 helper invokes addr2line once per address, which is
too slow for ~3,000 samples.  This helper sends all unique executable offsets
through one `addr2line -a -f -C -i` process, then computes the same leaf /
inclusive / edge shares.  Shared-library tokens keep their dladdr symbol.
"""
from __future__ import annotations

import collections
import subprocess
import sys
from pathlib import Path

binary = sys.argv[1]
files = [Path(p) for p in sys.argv[2:]]
stacks = []
for path in files:
    for line in path.read_text().splitlines():
        if line.startswith("base "):
            continue
        frames = line.split()
        if frames:
            stacks.append(frames)

exe_tokens = sorted({int(tok, 16) for st in stacks for tok in st
                     if not tok.startswith("lib")})
proc = subprocess.run(
    ["addr2line", "-a", "-f", "-C", "-i", "-e", binary],
    input="\n".join(hex(a) for a in exe_tokens) + "\n",
    text=True, stdout=subprocess.PIPE, check=True)
sym: dict[int, list[tuple[str, str]]] = {}
cur = None
pending = None
buf: list[tuple[str, str]] = []
for line in proc.stdout.splitlines():
    if line.startswith("0x"):
        if cur is not None:
            sym[cur] = buf or [("??", "??")]
        cur = int(line, 16)
        buf = []
        pending = None
    elif cur is not None:
        if pending is None:
            pending = line
        else:
            buf.append((pending, line))
            pending = None
if cur is not None:
    sym[cur] = buf or [("??", "??")]


def resolve(tok: str):
    if tok.startswith("lib:"):
        return [(tok[4:].split("+")[0], "shared library")]
    if tok.startswith("lib?:"):
        return [("external", "unknown shared library")]
    return sym.get(int(tok, 16), [("??", "??")])


leaf = collections.Counter()
incl = collections.Counter()
leaf_line = collections.Counter()
edge = collections.Counter()
n = len(stacks)
for st in stacks:
    per_frame = [resolve(tok) for tok in st]
    names = [pairs[0][0] for pairs in per_frame]
    leaf[names[0]] += 1
    leaf_line[names[0] + " @ " + per_frame[0][0][1]] += 1
    seen = set()
    for pairs in per_frame:
        for fn, _ in pairs:
            if fn not in seen and not fn.startswith("??"):
                seen.add(fn)
                incl[fn] += 1
    for i in range(len(names) - 1):
        edge[(names[i], names[i + 1])] += 1


def show(counter, title, limit=35):
    print(f"\n== {title} (samples={n}) ==")
    for k, c in counter.most_common(limit):
        print(f"{c:6d} {100.0*c/n:6.2f}%  {k}")


show(leaf, "leaf function")
show(incl, "inclusive function")
show(leaf_line, "leaf function+line", 45)
show(edge, "call edge (callee <- caller)", 45)
