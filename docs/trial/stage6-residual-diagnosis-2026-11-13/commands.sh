#!/usr/bin/env bash
# Read-only diagnosis commands for the stage-6 residuals.
# Nothing here builds, edits, rebuilds a format, or reruns a full paper/reference.
set -euo pipefail

REPO=/home/philip/.t3/worktrees/latex-rs/t3-6b1167c3
RAW=/home/philip/.cache/latex-rs-build-tmp/stage6-residual-diagnosis-2026-11-13
PILOT=/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-native-pilot-2026-11-13
REF6=/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13
ORACLE=$HOME/.TinyTeX/bin/x86_64-linux
NATIVE=/home/philip/.cache/latex-rs-build-tmp/fontattr-base-fix-target/debug/lrs-vm
FMT=/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt

# Immutability checks (read-only).
(cd "$REF6" && sha256sum -c logs/raw-sha256.txt) > "$RAW/logs/reference-manifest-check.txt"
(cd "$PILOT" && sha256sum -c raw-sha256.txt) > "$RAW/logs/pilot-manifest-check.txt"
sha256sum "$NATIVE" "$FMT" "$ORACLE/pdftex" "$ORACLE/pdflatex"

# 2301.05280: read-only PDF glyph-origin probe (no compile).
python3 "$RAW/probes/glyph_origins_05280.py" > "$RAW/probes/glyph-origins-05280.json"

# 2301.05280: one reduced pair compile, exact same input to both engines.
export PATH=$ORACLE:$PATH
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C TMPDIR=/var/tmp
R=$RAW/cases/arxiv-2301.05280/reduced
rm -rf "$R/ref" "$R/native"
mkdir -p "$R/ref" "$R/native"
cp "$R/reduced.tex" "$R/ref/reduced.tex"
cp "$R/reduced.tex" "$R/native/reduced.tex"
(cd "$R/ref" && pdflatex -no-shell-escape -interaction=nonstopmode \
  -halt-on-error -file-line-error -recorder -synctex=1 reduced.tex \
  > reduced.engine.txt 2>&1)
(cd "$R/native" && "$NATIVE" "-fmt=$FMT" -no-shell-escape \
  -interaction=nonstopmode reduced.tex > reduced.engine.txt 2>&1)
sha256sum "$R/ref/reduced.tex" "$R/native/reduced.tex"

# 2301.08149: read-only form-graph accounting (no comparator, no budget change).
python3 "$RAW/probes/form_graph_targeted.py" > "$RAW/probes/form-graph-targeted.stdout"
python3 "$RAW/probes/form_call_tree.py" > "$RAW/probes/form-call-tree.stdout"

# Self-excluded raw manifest.
cd "$RAW"
find . -type f ! -name raw-sha256.txt ! -path './logs/raw-manifest-check.txt' -print0 \
  | sort -z | xargs -0 sha256sum > raw-sha256.txt
sha256sum -c raw-sha256.txt > logs/raw-manifest-check.txt
