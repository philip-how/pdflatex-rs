#!/bin/sh
# Exact commands for the V9 loaded-format open-paragraph evidence.
# Run from the repository root.  One own build target; no retained target or
# format is written.
set -eu
export PATH="$HOME/.cargo/bin:$PATH"
TARGET=/var/tmp/v9-para-target
BIN="$TARGET/debug/deps/lrs_vm-a7deaa6d1f4f3644"
FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
COMMON="SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C TMPDIR=/var/tmp"
HELPER="--exact checkpoint::tests::loaded_checkpoint_process_helper --nocapture --test-threads=1"

CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp \
  cargo test -p lrs-vm --lib --no-run -j1

# Primary fresh-process continuation/edit proof.
env $COMMON LRS_CHECKPOINT_FORMAT="$FORMAT" \
  LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/v9-para-evidence-primary \
  "$BIN" --exact checkpoint::tests::loaded_para_open_paragraph_second_pass_edit \
  --ignored --nocapture --test-threads=1

# Fresh capture/restore and old-profile refusal controls.
env $COMMON LRS_CHECKPOINT_FORMAT="$FORMAT" \
  LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/v9-para-evidence-negatives \
  "$BIN" --exact checkpoint::tests::loaded_para_negatives_are_fail_closed \
  --ignored --nocapture --test-threads=1

# Unchanged V8 affected control.
env $COMMON LRS_CHECKPOINT_FORMAT="$FORMAT" \
  LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/v9-para-final/v8-control-final \
  "$BIN" --exact checkpoint::tests::loaded_aux_second_pass_matches_clean_edited_rebuild \
  --ignored --nocapture --test-threads=1

# Actual full native suite (573 passed / 0 failed / 60 ignored).
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp \
  $COMMON cargo test -j1 -p lrs-vm -p lrs-kpse
