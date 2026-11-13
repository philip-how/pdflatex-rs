#!/usr/bin/env bash
# Diagnostic reproduction of CAPTION-PRECISION-DIAGNOSIS-2026-11-13.
# Raw outputs go under HOME (default below), never to the nearly full /tmp tmpfs.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(git -C "$HERE" rev-parse --show-toplevel)
OUT=${OUT:-"$HOME/.cache/latex-rs-build-tmp/caption-precision-2026-11-13/repro"}
BIN=/home/philip/.t3/worktrees/latex-rs/t3-c5200d29/target/debug/lrs-vm
FMT=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
PDFLATEX=/home/philip/.TinyTeX/bin/x86_64-linux/pdflatex
export TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C

rm -rf "$OUT/ref" "$OUT/ours"
mkdir -p "$OUT/ref" "$OUT/ours"
cp -a "$HERE/main.tex" "$HERE/fig" "$OUT/ref/"
cp -a "$HERE/main.tex" "$HERE/fig" "$OUT/ours/"

(cd "$OUT/ref" && "$PDFLATEX" -no-shell-escape -interaction=nonstopmode \
    -halt-on-error -file-line-error main.tex >ref.out 2>&1)
(cd "$OUT/ours" && "$BIN" -fmt="$FMT" -interaction=nonstopmode \
    main.tex >ours.out 2>&1 || true)

echo "== savepos (x sp, y sp; y is the paragraph-top reference)"
grep -o 'SAVEPOS [0-9-]* [0-9-]*' "$OUT/ref/main.log" | tail -1 | sed 's/^/reference /'
grep -o 'SAVEPOS [0-9-]* [0-9-]*' "$OUT/ours/main.log" | tail -1 | sed 's/^/candidate /'
echo "== requested image size"
grep 'Requested size' "$OUT/ref/main.log" | tail -1 | sed 's/^/reference /'
grep 'Requested size' "$OUT/ours/main.log" | tail -1 | sed 's/^/candidate /'

PYTHONPATH="$REPO/bench/texbench" python3 - "$OUT" <<'PY'
import json, sys
from pathlib import Path
from texbench.compare import compare_pdfs

out = Path(sys.argv[1])
result = compare_pdfs(out / "ref/main.pdf", out / "ours/main.pdf", out / "compare")
page = result["pages"][0]
print("gate_passed", result["gate_passed"], "target_passed", result["target_passed"],
      "near_passed", result["near_passed"], "raster_exact", page["raster"]["exact"])
print("counts", json.dumps(page["counts"]))
print("target", json.dumps(result["target_pages"][0]))
PY
