#!/usr/bin/env python3
"""Normalize a pdfTeX log read on stdin, write it on stdout.

Only these four rules are applied (see docs/trial/PLAN.md, "Oracle and tests"):

1. drop the first line (the banner),
2. drop date/time-only lines,
3. replace absolute paths such as /usr/share/texmf/foo.tex with foo.tex,
4. drop the memory-usage report and everything after it.
"""

import re
import sys

# Lines that contain nothing but a date and/or time.  The banner is already
# dropped, but pdfTeX occasionally repeats a timestamp on its own line.
DATE_TIME_ONLY = re.compile(
    r"""^\s*(?:
        \d{1,2}\s+[A-Za-z]{3}\s+\d{4}(?:\s+\d{1,2}:\d{2}(?::\d{2})?)?
      | \d{4}-\d{2}-\d{2}(?:[ T]\d{2}:\d{2}(?::\d{2})?)?
      | \d{1,2}/\d{1,2}/\d{4}(?:\s+\d{1,2}:\d{2}(?::\d{2})?)?
      | \d{1,2}:\d{2}(?::\d{2})?
    )\s*$""",
    re.VERBOSE,
)

# An absolute path: a slash at a token boundary, at least one directory
# component, then the file name.  Relative paths (./foo.tex, aux/foo.tex)
# never match.
ABSOLUTE_PATH = re.compile(
    r"(?<![\w.~/-])/(?:[^\s/()\[\]{}<>]+/)+([^\s/()\[\]{}<>]+)"
)

MEMORY = "Here is how much of TeX's memory you used:"


def normalize(lines):
    out = []
    for number, line in enumerate(lines):
        if number == 0:
            continue
        if DATE_TIME_ONLY.match(line):
            continue
        if line.lstrip().startswith(MEMORY):
            break
        out.append(ABSOLUTE_PATH.sub(r"\1", line))
    return out


def main():
    lines = sys.stdin.read().splitlines()
    out = normalize(lines)
    if out:
        sys.stdout.write("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
