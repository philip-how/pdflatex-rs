#!/bin/sh
# Reproduce the loaded-format suffix-edit checkpoint evidence.
# The retained genuine schema-33 format is immutable; no format is rebuilt.
set -eu
export PATH=/home/philip/.cargo/bin:$PATH
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 TMPDIR=/var/tmp
export CARGO_TARGET_DIR=/var/tmp/loaded-edit-target
LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/loaded-edit-evidence-final \
  cargo test --locked --offline -j1 -p lrs-vm --lib checkpoint::tests::loaded_ \
    -- --ignored --nocapture --test-threads=1
cargo test --locked --offline -j1 -p lrs-vm -p lrs-kpse
