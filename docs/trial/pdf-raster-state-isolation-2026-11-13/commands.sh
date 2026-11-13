#!/usr/bin/env bash
# Commands behind PDF-RASTER-STATE-ISOLATION-2026-11-13.md (base 6c81eb9).
set -euo pipefail
REPO=/home/philip/.t3/worktrees/latex-rs/t3-fa8e7d60
RAW="$HOME/.cache/latex-rs-build-tmp/pdf-raster-state-isolation-2026-11-13"
REF="$HOME/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13/reference-work/arxiv-2611.14425/work/Revised_Template.pdf"
CAND="$HOME/.cache/latex-rs-build-tmp/corpus-stage5-native-pilot-2026-11-13/cases/arxiv-2611.14425/candidate/Revised_Template.pdf"

# 1. Full Python harness (unchanged public tests + two new regressions).
cd "$REPO/bench/texbench"
python3 -m unittest discover -s tests -v 2>&1 | tee "$RAW/full-harness.log"

# 2. Mechanism: same-handle inspection changes the next render; fresh handle does not.
python3 "$REPO/docs/trial/pdf-raster-state-isolation-2026-11-13/probe_14425_state.py"

# 3. Unchanged public comparer on the retained 14425 pair (fixed code).
python3 -m texbench compare "$REF" "$CAND" --output "$RAW/14425-public-fixed"

# 4. Baseline control: pre-fix comparer from the parent commit (HEAD before this
#    branch's fix) on the same pair.  Expect gate=False, page 4, 16,420 pixels.
mkdir -p /tmp/opencode/oldcompare-pkg/texbench_old
git -C "$REPO" show 6c81eb9:bench/texbench/texbench/compare.py \
  > /tmp/opencode/oldcompare-pkg/texbench_old/compare.py
cp "$REPO/bench/texbench/texbench/semantics.py" /tmp/opencode/oldcompare-pkg/texbench_old/
touch /tmp/opencode/oldcompare-pkg/texbench_old/__init__.py
PYTHONPATH=/tmp/opencode/oldcompare-pkg python3 - "$REF" "$CAND" "$RAW" <<'PY'
import json, sys
from pathlib import Path
from texbench_old.compare import compare_pdfs
ref, cand, raw = map(Path, sys.argv[1:])
r = compare_pdfs(ref, cand, raw / "14425-public-old")
print(json.dumps({"gate": r["gate_passed"], "target": r["target_passed"],
                  "changed": r["pages"][3]["raster"]["changed_pixels"],
                  "bbox": r["pages"][3]["raster"]["bbox_pixels"]}))
PY

# 5. Retained PDF/source/aux/reference hashes (both case manifests).
(cd "$HOME/.cache/latex-rs-build-tmp/corpus-stage5-native-pilot-2026-11-13" &&
 grep 'arxiv-2611.14425' raw-sha256.txt | sha256sum -c --quiet -)
(cd "$HOME/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13" &&
 grep 'arxiv-2611.14425' logs/raw-sha256.txt | sha256sum -c --quiet -)

# 6. Retained runtime/format unchanged (no Rust build or new format).
sha256sum /home/philip/.t3/worktrees/latex-rs/t3-9386e1db/target/debug/lrs-vm
sha256sum /home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt

# 7. Self-excluded raw manifest.
cd "$RAW"
find . -type f ! -name raw-sha256.txt -print0 | sort -z | xargs -0 sha256sum > raw-sha256.txt
