#!/usr/bin/env bash
# Reproduce the 2026-11-13 existing-13 corpus checkpoint.
# Read-only diagnostic: no engine/harness/source edits.
set -euo pipefail

WORKTREE=/home/philip/.t3/worktrees/latex-rs/t3-01834334
RAW=/home/philip/Developer/latex-rs-artifacts/corpus-checkpoint-2026-11-13/raw
FMT=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt

export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"

# One uninstrumented release build, artifacts on /home (not tmpfs).
cd "$WORKTREE"
TMPDIR=/home/philip/.cache/latex-rs-build-tmp cargo build --release -p lrs-vm -j1

# Verify the pinned sources without downloading anything.
cd "$WORKTREE/bench/texbench"
python3 -m texbench fetch

# Ghostscript's Ubuntu AppArmor profile rejects extensionless temp files
# under $HOME, so use /var/tmp for the Higgs EPS staging step.
mkdir -p "$RAW"
TMPDIR=/var/tmp PYTHONPATH=. python3 -m texbench run \
  --candidate vm --suite all \
  --format="$FMT" \
  --output="$RAW/all" \
  --timeout=120

sha256sum "$RAW/all/report.json" "$RAW/all-run.log" "$RAW/build.log"
