#!/usr/bin/env python3
"""Symbolize lrsprof stacks with addr2line and print leaf/inclusive shares."""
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
        frames = [int(tok, 16) for tok in line.split()]
        if frames:
            stacks.append(frames)
addrs = sorted({a for st in stacks for a in st})
proc = subprocess.run(
    ["addr2line", "-e", binary, "-f", "-C", "-i"] +
    [hex(a) for a in addrs],
    stdout=subprocess.PIPE, text=True, check=True)
out = proc.stdout.splitlines()
# -i emits several pairs per address; without per-address framing we use
# addr2line individually grouped by a single lookup below instead.
sym = {}
for a in addrs:
    r = subprocess.run(
        ["addr2line", "-e", binary, "-f", "-C", "-i", hex(a)],
        stdout=subprocess.PIPE, text=True, check=True).stdout.splitlines()
    pairs = [(r[i].strip(), r[i + 1].strip()) for i in range(0, len(r) - 1, 2)]
    sym[a] = pairs

leaf = collections.Counter()
incl = collections.Counter()
lineleaf = collections.Counter()
edge = collections.Counter()
n = len(stacks)
for st in stacks:
    names = []
    for a in st:
        pairs = sym.get(a, [("??", "??")])
        # innermost-inlined frame first; use the outermost (last) for calls
        fn, loc = pairs[0]
        names.append((fn, loc))
        for f, l in pairs:
            if not f.startswith("??"):
                incl[f] += 1
                lineleaf[f + " @ " + l.split(":")[-1]] += 1
    f0, l0 = names[0]
    leaf[f0] += 1
    lineleaf[f0 + " @ " + l0] += 1
    for i in range(len(names) - 1):
        edge[(names[i][0], names[i + 1][0])] += 1


def show(counter, title, limit=30):
    print(f"\n== {title} (samples={n}) ==")
    for k, c in counter.most_common(limit):
        print(f"{c:6d} {100.0*c/n:6.2f}%  {k}")


show(leaf, "leaf function")
show(incl, "inclusive function")
show(lineleaf, "leaf function+line", 40)
show(edge, "call edge (callee <- caller)", 40)
