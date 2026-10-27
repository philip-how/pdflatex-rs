#!/usr/bin/env python3
"""Generate a deterministic, math-heavy benchmark article."""
import sys

def word(i):
    words = ("typesetting incremental engine paragraph mathematical composition "
             "document precision preview performance justification hyphenation "
             "typography equation alignment operator fraction radical delimiter "
             "structure semantics readability line break cache layout glyph").split()
    return words[i % len(words)]

def paragraph(seed, sentences=7):
    out = []
    for s in range(sentences):
        n = 9 + (seed * 7 + s * 13) % 9
        ws = [word(seed * 31 + s * 17 + k) for k in range(n)]
        ws[0] = ws[0].capitalize()
        if s % 3 == 0:
            ws.insert(n // 2, f"$x_{{{seed % 7}+{s}}}^2 + y_{{{seed % 5}}} = z^2$")
        elif s % 3 == 1:
            ws.insert(n // 2, f"$\\alpha_{{{seed % 4}}} \\le \\beta_{{{s}}}$")
        out.append(" ".join(ws) + ".")
    return " ".join(out)

def main():
    sections = int(sys.argv[1]) if len(sys.argv) > 1 else 24
    paras = int(sys.argv[2]) if len(sys.argv) > 2 else 8
    print(r"""\documentclass[10pt]{article}
\usepackage{amsmath,amssymb}
\title{A Performance Study of Incremental Typesetting}
\author{Loom Benchmarks}
\date{}
\begin{document}
\maketitle
\begin{abstract}
We measure the incremental edit-to-PDF latency of a new LaTeX-compatible
typesetting engine and compare it with a traditional TeX implementation. The
experiments cover text, mathematics, lists, tables, and multi-page documents.
\end{abstract}
""")
    for s in range(1, sections + 1):
        print(f"\\section{{Section {s}: {word(s).capitalize()} and {word(s+3)}}}\\label{{sec:{s}}}")
        for p in range(1, paras + 1):
            print(paragraph(s * 100 + p, 6 if p % 2 else 4))
            print()
            if p % 3 == 0:
                print(r"""\begin{equation}
  \mathcal{F}_{%d}(x) = \sum_{k=1}^{n} \frac{\alpha_k x^k}{1+\beta_k x^2}
  \qquad \text{for } x \in \mathbb{R}
  \label{eq:%d}
\end{equation}
""" % (s * 10 + p, s * 10 + p))
            if p % 4 == 0:
                print(r"""\begin{itemize}
\item A first observation about \emph{%s} and $O(n\log n)$ behaviour.
\item A second observation with \textbf{strong emphasis} and a reference to
      Section~\ref{sec:%d}.
\end{itemize}
""" % (word(p), s))
        if s % 5 == 0:
            print(r"""\begin{table}
\centering
\begin{tabular}{lrr}
\hline
Algorithm & Time & Space \\
\hline
Greedy & 12.4 & 3.1 \\
Knuth--Plass & 8.7 & 5.4 \\
Loom & 0.9 & 2.2 \\
\hline
\end{tabular}
\caption{Measured resource usage for section %d.}
\end{table}
""" % s)
    print(r"\end{document}")

if __name__ == "__main__":
    main()
