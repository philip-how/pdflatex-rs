#!/bin/sh
# Rebuild only the lrs-vm lib test target, then run the ONE ignored diagnostic.
# Requirements: genuine retained schema-33 format; no format rebuild.
set -eu
repo=$(CDPATH= cd -- "$(dirname -- "$0")/../../.." && pwd)
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR=/var/tmp/latex-format-boundary-target
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp
export LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/research-latex-format-boundary-2026-11-14/run
export LRS_DIAG_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
cd "$repo"
cargo test -p lrs-vm --lib --no-run -j 1
cargo test -p lrs-vm --lib -- --ignored --exact \
  checkpoint::tests::latex_loaded_article_boundary_diagnostic \
  --nocapture --test-threads=1
