#!/usr/bin/env python3
"""Symbolize lrsprof stacks with addr2line and print leaf/inclusive shares.

Handles both executable offsets and `lib:SYMBOL+OFFSET` tokens emitted by
tools/lrsprof.c.  Percentages are sample shares, not benchmark timings.
"""
import collections
import subprocess
import sys

binary = sys.argv[1]
files = sys.argv[2:]
stacks = []
for path in files:
    for line in open(path):
        if line.startswith("base "):
            continue
        frames = line.split()
        if frames:
            stacks.append(frames)

sym = {}


def resolve(tok):
    if tok.startswith("lib:"):
        return [(tok[4:].split("+")[0], "shared library")]
    if tok.startswith("lib?:"):
        return [("external", "unknown shared library")]
    a = int(tok, 16)
    if a not in sym:
        r = subprocess.run(
            ["addr2line", "-e", binary, "-f", "-C", "-i", hex(a)],
            stdout=subprocess.PIPE, text=True, check=True).stdout.splitlines()
        pairs = [(r[i].strip(), r[i + 1].strip())
                 for i in range(0, len(r) - 1, 2)]
        sym[a] = pairs or [("??", "??")]
    return sym[a]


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


def show(counter, title, limit=30):
    print(f"\n== {title} (samples={n}) ==")
    for k, c in counter.most_common(limit):
        print(f"{c:6d} {100.0*c/n:6.2f}%  {k}")


show(leaf, "leaf function")
show(incl, "inclusive function")
show(leaf_line, "leaf function+line", 40)
show(edge, "call edge (callee <- caller)", 40)
