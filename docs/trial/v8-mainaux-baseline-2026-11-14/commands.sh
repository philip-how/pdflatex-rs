#!/bin/sh
# Reproduction commands for the V8 main-aux input-baseline candidate.
# Source commit: 50cf1211f470573af828e35707575deb3ba6f8f5
# Retained format: /home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
set -eu
cd "$(git rev-parse --show-toplevel)"
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/var/tmp/v8-loaded-aux-target}"
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp

# Final native suite (24 sections; expected 573 passed / 0 failed / 56 ignored).
cargo test -j1 -p lrs-vm -p lrs-kpse

# New V8 controls plus the existing auxiliary controls.
LRS_CHECKPOINT_EVIDENCE_ROOT="${LRS_CHECKPOINT_EVIDENCE_ROOT:-/var/tmp/v8-final-focused-evidence}" \
  cargo test -j1 -p lrs-vm --lib 'checkpoint::tests::loaded_aux_' -- \
  --ignored --nocapture --test-threads=1

# Existing loaded-format controls (V6/V7 positives, negatives, rollback).
LRS_CHECKPOINT_EVIDENCE_ROOT="${LRS_CHECKPOINT_EVIDENCE_ROOT:-/var/tmp/v8-old-controls}" \
  cargo test -j1 -p lrs-vm --lib 'checkpoint::tests::loaded_' -- \
  --ignored --nocapture --test-threads=1

# The three new tests are ignored because they need the retained genuine
# format.  They are otherwise ordinary independent-process controls:
#   checkpoint::tests::loaded_aux_second_pass_matches_clean_edited_rebuild
#   checkpoint::tests::loaded_aux_negatives_are_fail_closed
#   checkpoint::tests::loaded_aux_preopen_utilities_validate_and_postopen_refuses
