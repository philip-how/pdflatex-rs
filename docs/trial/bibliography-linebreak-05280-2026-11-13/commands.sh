#!/usr/bin/env bash
# Exact commands for the 2301.05280 bibliography line-break fix.
# Raw output stays under ~/.cache/latex-rs-build-tmp and never in git.
set -euo pipefail

REPO=/home/philip/.t3/worktrees/latex-rs/t3-f8085be3
TARGET=/home/philip/.cache/latex-rs-build-tmp/bibline-05280-target
FORMAT=/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt
SOURCE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13/sources/arxiv-2301.05280
RAW=/home/philip/.cache/latex-rs-build-tmp/bibliography-linebreak-05280-2026-11-13

export PATH="$HOME/.cargo/bin:$PATH"
export TMPDIR=/var/tmp

cd "$REPO"

# Build the fixed debug binary (own target directory; never overwrite the
# retained baseline binary).
CARGO_TARGET_DIR="$TARGET" cargo build -j1 -p lrs-vm --bin lrs-vm

# Permanent unit + format-gated regressions.
CARGO_TARGET_DIR="$TARGET" cargo test -j1 -p lrs-vm --lib \
  paragraph::tests::glue_break_after_normal_kern_is_legal
LRS_REAL_FORMAT="$FORMAT" CARGO_TARGET_DIR="$TARGET" \
  cargo test -j1 -p lrs-vm --test linebreak_05280 -- --ignored --nocapture

# Full suite on the exact final code.
CARGO_TARGET_DIR="$TARGET" cargo test -j1 -p lrs-vm -p lrs-kpse

# One bounded acceptance run: fresh pristine source, 2 locked passes,
# retained schema-33 format, unchanged public prepare/build/compare APIs.
python3 docs/trial/bibliography-linebreak-05280-2026-11-13/run_acceptance.py

# Read-only immutability checks.
(cd /home/philip/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13 \
  && sha256sum -c logs/raw-sha256.txt)
sha256sum "$FORMAT" \
  /home/philip/.cache/latex-rs-build-tmp/fontattr-base-fix-target/debug/lrs-vm

# Raw self-excluded manifest is written by run_acceptance.py after the
# evidence copies are added; verify it from the raw root:
#   cd "$RAW" && sha256sum -c raw-sha256.txt
