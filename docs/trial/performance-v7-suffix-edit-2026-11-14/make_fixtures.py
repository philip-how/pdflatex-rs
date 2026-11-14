#!/usr/bin/env python3
"""Render the three predeclared V7 suffix-edit fixtures.

The fixtures are ordinary LaTeX `article` documents.  A real count register is
advanced by a TeX loop before the V7 capture marker; the count value is printed
after the marker, so the resumed log proves the prefix executed once before
capture and was not replayed.
"""
from pathlib import Path

HERE = Path(__file__).resolve().parent
COUNTS = {"tiny": 0, "prefix-100k": 100_000, "prefix-1m": 1_000_000}

BASE = r"""\documentclass{article}
\begin{document}
\def\savedmacro{SAVED-MACRO}
\newcount\savedcount
\savedcount=42
First paragraph uses \savedmacro{} and register \the\savedcount; \textbf{bold text} loads the bold face before capture.

\newcount\prefixcount
\prefixcount=0
\loop\ifnum\prefixcount<@@COUNT@@ \advance\prefixcount by 1 \repeat
\typeout{PREFIX-MARKER-ONCE}
\everyjob{\typeout{REPLAYED-EVERYJOB}}
\catcode`\|=13 \let|=\relax
|
@@SUFFIX@@
\end{document}
"""

ORIGINAL = r"""Second paragraph writes a label\label{sec:first} and references \ref{sec:first}.
\typeout{AFTER-CHECKPOINT: \savedmacro/\the\savedcount/\thepage}
\typeout{PREFIX-COUNT=\the\prefixcount}
\noindent AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA
"""

EDITED = r"""\typeout{INSERTED-EDITED-LINE}
Second paragraph with EDITED text writes a label\label{sec:edited} and references \ref{sec:edited}.
\typeout{AFTER-CHECKPOINT-EDITED: \savedmacro/\the\savedcount/\thepage}
\typeout{PREFIX-COUNT=\the\prefixcount}
\noindent AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA
"""


def main() -> None:
    for name, count in COUNTS.items():
        for tag, suffix in (("original", ORIGINAL), ("edited", EDITED)):
            text = BASE.replace("@@COUNT@@", str(count)).replace("@@SUFFIX@@", suffix)
            path = HERE / f"article-{name}-{tag}.tex"
            path.write_text(text, encoding="ascii")
            print(f"{path.name}: {len(text.encode())} bytes")


if __name__ == "__main__":
    main()
