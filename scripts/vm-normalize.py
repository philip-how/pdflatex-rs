#!/usr/bin/env python3
"""Normalize a TeX transcript log for the lrs-vm trace suite.

The rules are intentionally identical to the Rust normalizer in
crates/lrs-vm/tests/trace.rs:

  * drop the first log line (the engine banner);
  * drop any line that is exactly a date/time banner;
  * replace absolute paths by their final component;
  * drop everything from the memory-usage statistics onwards.

Usage: vm-normalize.py FILE   (or - for standard input)
"""

import re
import sys

DATE_BANNER = re.compile(r"^\s*\d{1,2} [A-Z]{3} \d{4} \d{2}:\d{2}\s*$")
STATS = re.compile(r"^(Here is how much of TeX's memory you used:| \d+ strings out of)")


def replace_paths(line: str) -> str:
    out = []
    i = 0
    n = len(line)
    while i < n:
        c = line[i]
        if c == "/" and (i == 0 or line[i - 1] in " (\t"):
            j = i
            while j < n and line[j] not in " ()\t":
                j += 1
            seg = line[i:j]
            if len(seg) > 1:
                out.append(seg.rsplit("/", 1)[-1])
                i = j
                continue
        out.append(c)
        i += 1
    return "".join(out)


def normalize(text: str) -> str:
    lines = text.split("\n")
    if lines:
        lines = lines[1:]
    kept = []
    for line in lines:
        if DATE_BANNER.match(line):
            continue
        if STATS.match(line):
            break
        kept.append(replace_paths(line))
    return "\n".join(kept)


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: vm-normalize.py FILE", file=sys.stderr)
        return 2
    path = sys.argv[1]
    if path == "-":
        text = sys.stdin.read()
    else:
        with open(path, "r", encoding="utf-8", errors="replace", newline="") as f:
            text = f.read()
    sys.stdout.write(normalize(text))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
