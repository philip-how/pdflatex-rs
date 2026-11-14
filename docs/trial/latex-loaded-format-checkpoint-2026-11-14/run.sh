#!/bin/sh
# Reproduce the loaded-format LaTeX unchanged-source fresh-process checkpoint.
# Requires the retained genuine schema-33 format; reuses it, never rebuilds.
set -eu
cd "$(dirname "$0")/../../.."
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0
export CARGO_TARGET_DIR=/var/tmp/latex-loaded-checkpoint-target
export TMPDIR=/var/tmp
export LRS_CHECKPOINT_FORMAT="$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
export LRS_CHECKPOINT_EVIDENCE_ROOT="$(pwd)/docs/trial/latex-loaded-format-checkpoint-2026-11-14/evidence"
cargo test -p lrs-vm --lib checkpoint::tests::loaded_ -- \
  --ignored --nocapture --test-threads=1
