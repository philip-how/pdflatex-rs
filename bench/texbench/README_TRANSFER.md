# TeX benchmark transfer bundle

Source revision: a7bcfe512b3c1718288ceeb598a243ed127cfc75

This bundle contains the complete suite and all eight verified arXiv source
projects, including the original source archives. No paper download is needed.
It excludes the machine-specific virtual environment, Git history, and generated
reports. Keep the hidden .cache directory when copying the extracted folder.

On the destination laptop (macOS/Linux, or Windows via WSL):

1. Install Python 3.11+, a full TeX Live distribution (or MacTeX), and Ghostscript.
   Ensure pdflatex, bibtex, synctex, epstopdf, and gs are on PATH.
2. Open a terminal in the extracted test-latex directory and run:

   python3 -m venv .venv
   source .venv/bin/activate
   python -m pip install -e .
   texbench calibrate --output results/calibration

The pip installation needs internet access for Python dependencies. The papers
are already bundled. See README.md for connecting your Rust engine, interpreting
reports, and the exact equality contract.
