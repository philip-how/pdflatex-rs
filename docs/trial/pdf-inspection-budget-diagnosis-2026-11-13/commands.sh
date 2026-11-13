#!/bin/sh
# Reproduce the read-only 2026-11-13 inspection-budget diagnosis.
# Raw outputs stay outside git under $CACHE.
set -eu

REPO=/home/philip/.t3/worktrees/latex-rs/t3-a9632264
FEATURE="$REPO/docs/trial/pdf-inspection-budget-diagnosis-2026-11-13"
CACHE=/home/philip/.cache/latex-rs-build-tmp/pdf-inspection-budget-diagnosis-2026-11-13
REF=/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13/reference-work/arxiv-2611.14517/work/main.pdf
CAND=/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-native-pilot-2026-11-13/cases/arxiv-2611.14517/candidate/main.pdf

export PYTHONPATH="$REPO/bench/texbench"
export TMPDIR=/var/tmp
mkdir -p "$CACHE/raw"

# 1. Public comparer control: pristine reference against itself.
python3 "$FEATURE/ref_self_control.py" 2>&1 | tee "$CACHE/raw/ref-self-control.txt"

# 2. Original Envelope traversal, original 500,000-node threshold and error.
python3 "$FEATURE/diagnose_inspection_budget.py" "$REF" "$CAND" \
  --census-pages 4,27 --json-out "$CACHE/raw/probe.json"

# 3. Diagnostic prototype only: track direct resource dictionaries by identity.
#    This is not the production comparer and gives no gate/target verdict.
python3 "$FEATURE/diagnose_inspection_budget.py" "$REF" "$CAND" --fixed \
  --json-out "$CACHE/raw/probe-fixed.json"
