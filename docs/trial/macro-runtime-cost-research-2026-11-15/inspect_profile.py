#!/usr/bin/env python3
"""Coarse symbol-level aggregation of retained lrsprof raw stack dumps.

Read-only; no build, no timing.  This is deliberately not the DWARF-symbolized
summary used in REPORT.md: it resolves only `nm` symbols, so inlined helpers
(e.g. Token::kind, Payload::as_value, token_list_len) are folded into their
caller and the percentages are not interchangeable with the retained
`*-symbolized.txt` leaf table.  Its purpose is the macro_call-context question:
which leaf symbols appear on stacks containing macro_call, and which libc
allocations sit directly under macro_call.

Usage:
  inspect_profile.py PROFILE_BINARY RAW_RUN_DIR [RAW_RUN_DIR ...]
"""
import bisect
import collections
import glob
import os
import subprocess
import sys


def load_symbols(binary):
    text = subprocess.check_output(
        ["nm", "-C", "--defined-only", "-n", binary], text=True, errors="replace"
    )
    syms = []
    for line in text.splitlines():
        parts = line.split(" ", 2)
        if len(parts) < 3:
            continue
        addr, kind, name = parts
        if kind.lower() not in ("t", "w"):
            continue
        try:
            addr = int(addr, 16)
        except ValueError:
            continue
        syms.append((addr, name.strip()))
    syms.sort()
    return syms


def resolver(syms):
    addrs = [a for a, _ in syms]

    def at(off):
        i = bisect.bisect_right(addrs, off) - 1
        if i < 0:
            return "?"
        a, name = syms[i]
        return name if off - a <= 0x20000 else "?"

    return at


def frames_of(line, resolve):
    frames = []
    for word in line.split():
        if word.startswith("lib:"):
            frames.append(word.split("+")[0])
            continue
        try:
            frames.append(resolve(int(word, 16)))
        except ValueError:
            break
    return frames


def main():
    if len(sys.argv) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    profile, dirs = sys.argv[1], sys.argv[2:]
    resolve = resolver(load_symbols(profile))
    for d in dirs:
        under_macro = collections.Counter()
        macro_lib = collections.Counter()
        total = 0
        for path in glob.glob(os.path.join(d, "*-stacks.txt")):
            for line in open(path):
                if line.startswith("base"):
                    continue
                frames = frames_of(line, resolve)
                if not frames:
                    continue
                total += 1
                if any("Vm>::macro_call" in f for f in frames):
                    under_macro[frames[0]] += 1
                    if frames[0].startswith("lib:"):
                        macro_lib[(frames[0], frames[1] if len(frames) > 1 else "?")] += 1
        macro_total = sum(under_macro.values())
        print(f"== {os.path.basename(d)} samples={total} "
              f"macro_call_context={macro_total} ({100.0*macro_total/total:.2f}%)")
        print("coarse leaf under macro_call (nm only; inlined helpers folded):")
        for name, n in under_macro.most_common(12):
            print(f"  {n:5d} {100.0*n/total:6.2f}% {name[:140]}")
        print("libc leaf under macro_call:")
        for (leaf, caller), n in macro_lib.most_common(8):
            print(f"  {n:5d} {100.0*n/total:6.2f}% {leaf} <- {caller[:140]}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
