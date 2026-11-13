#!/bin/sh
# Exact read-only commands used for the stage-5 gate-only diagnosis.
set -eu
REPO=/home/philip/.t3/worktrees/latex-rs/t3-db01e4c4
RAW=/home/philip/.cache/latex-rs-build-tmp/stage5-gate-only-diagnosis-2026-11-13
BIN=/home/philip/.t3/worktrees/latex-rs/t3-c82afa97/target/debug/lrs-vm
FMT=/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt
TMP=/tmp/opencode/s5diag
mkdir -p "$RAW" "$TMP"
cd "$REPO"

sha256sum "$BIN" "$FMT"
python3 docs/trial/stage5-gate-only-diagnosis-2026-11-13/probe_14493.py | tee "$RAW/14493.txt"
python3 docs/trial/stage5-gate-only-diagnosis-2026-11-13/probe_14505.py | tee "$RAW/14505.txt"
python3 docs/trial/stage5-gate-only-diagnosis-2026-11-13/probe_14425.py | tee "$RAW/14425.txt"

# One cheap reduced oracle/candidate pair for the 14505 basic rotation path.
# Outputs stay in $TMP; no retained path is written.
cd "$TMP/dest-matrix"
export TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C
~/.TinyTeX/bin/x86_64-linux/pdflatex -no-shell-escape -interaction=nonstopmode \
  -halt-on-error -jobname=ref t.tex >ref.out 2>&1
"$BIN" -fmt="$FMT" -no-shell-escape -interaction=nonstopmode t.tex >cand.out 2>&1
python3 - <<'PY'
import pikepdf
for side, f in (("ref", "ref.pdf"), ("cand", "t.pdf")):
    pdf = pikepdf.open(f)
    def walk(n):
        if isinstance(n, pikepdf.Array):
            for e in n: walk(e)
        elif isinstance(n, pikepdf.Dictionary):
            a = n.get("/Names")
            if a is not None:
                for i in range(0, len(a), 2):
                    if str(a[i]) == "x": print(side, a[i+1].get("/D"))
            if "/Kids" in n: walk(n["/Kids"])
    walk(pdf.Root.Names.Dests)
PY

# Full comparer reproduction of 14425 (uses bench/texbench/texbench/compare.py).
rm -rf "$TMP/cmp14425"
PYTHONPATH=bench/texbench python3 - <<'PY'
from pathlib import Path
from texbench.compare import compare_pdfs
ref = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13/reference-work/arxiv-2611.14425/work/Revised_Template.pdf")
cand = Path("/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-native-pilot-2026-11-13/cases/arxiv-2611.14425/candidate/Revised_Template.pdf")
r = compare_pdfs(ref, cand, Path("/tmp/opencode/s5diag/cmp14425"))
print("gate", r["gate_passed"], "target", r["target_passed"])
for p in r["pages"]:
    if p.get("counts"):
        print("page", p["page"], p["counts"], p["raster"]["changed_pixels"], p["raster"]["bbox_pixels"])
PY
