"""Deliberately faulty engine adapter used to test real source diagnostics."""

from pathlib import Path
import subprocess
import sys

main = Path(sys.argv[1])
text = main.read_text()
marker = "% texbench deliberate displacement"
if marker not in text:
    text = text.replace(r"\begin{document}", marker + "\n" + r"\hoffset=0.25pt" + "\n" + r"\begin{document}", 1)
    main.write_text(text)
raise SystemExit(subprocess.run([
    "pdflatex", "-no-shell-escape", "-interaction=nonstopmode", "-halt-on-error",
    "-file-line-error", "-recorder", "-synctex=1", str(main),
]).returncode)
