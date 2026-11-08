#!/usr/bin/env python3
"""Print the first normalized difference between two TeX logs.

    scripts/vm-first-diff.py OURS.log ORACLE.log [-n CONTEXT]

The normalization is the one in scripts/vm-normalize.py (drop the banner,
drop date/time-only lines, strip absolute paths, stop at the memory report)
plus one engine-specific rename: our format file is `NAME.lfmt` where pdfTeX
writes `NAME.fmt`.  Everything is streamed: only the context window is held
in memory, so multi-hundred-megabyte tracing logs are fine.

Exit status: 0 when the normalized logs are equal, 1 when they differ,
2 when a log cannot be read.
"""

import re
import sys

sys.path.insert(0, __file__.rsplit("/", 1)[0])
from importlib.machinery import SourceFileLoader

norm = SourceFileLoader("vm_normalize", __file__.rsplit("/", 1)[0] + "/vm-normalize.py").load_module()

FORMAT_EXT = re.compile(r"(\b[A-Za-z0-9_.-]+)\.lfmt\b")


def normalize_line(line):
    line = FORMAT_EXT.sub(r"\1.fmt", line)
    return norm.ABSOLUTE_PATH.sub(r"\1", line)


def lines(path):
    """Yield (physical_line_number, normalized_line)."""
    with open(path, "r", encoding="utf-8", errors="replace") as f:
        for number, raw in enumerate(f, 1):
            line = raw.rstrip("\n")
            if number == 1:
                continue
            if norm.DATE_TIME_ONLY.match(line):
                continue
            if line.lstrip().startswith(norm.MEMORY):
                return
            yield number, normalize_line(line)


def main(argv):
    context = 15
    args = []
    it = iter(argv[1:])
    for arg in it:
        if arg == "-n":
            context = int(next(it))
        else:
            args.append(arg)
    if len(args) != 2:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    ours_path, oracle_path = args

    ours = lines(ours_path)
    oracle = lines(oracle_path)

    # Ring buffer of already-matched lines for the leading context.
    from collections import deque

    before = deque(maxlen=context)
    shown = 0
    index = 0
    try:
        while True:
            o = next(ours, None)
            p = next(oracle, None)
            if o is None and p is None:
                print(f"identical: {ours_path} == {oracle_path}")
                return 0
            index += 1
            if o is None or p is None or o[1] != p[1]:
                print(f"first difference at normalized line {index}")
                print(f"  ours:   {ours_path}:{o[0] if o else 'EOF'}"
                      f"{': ' + o[1] if o else ''}")
                print(f"  oracle: {oracle_path}:{p[0] if p else 'EOF'}"
                      f"{': ' + p[1] if p else ''}")
                print()
                print(f"--- before (last {len(before)} matching lines) ---")
                for l in before:
                    print(l)
                print(f"--- ours from line {o[0] if o else 'EOF'} ---")
                if o:
                    print(o[1])
                    while shown < context:
                        nxt = next(ours, None)
                        if nxt is None:
                            break
                        print(nxt[1])
                        shown += 1
                print(f"--- oracle from line {p[0] if p else 'EOF'} ---")
                shown = 0
                if p:
                    print(p[1])
                    while shown < context:
                        nxt = next(oracle, None)
                        if nxt is None:
                            break
                        print(nxt[1])
                        shown += 1
                return 1
            before.append(o[1])
    except OSError as e:
        print(f"error: {e}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
