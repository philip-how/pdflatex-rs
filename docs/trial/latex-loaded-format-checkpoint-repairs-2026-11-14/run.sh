#!/bin/sh
# Reproduce the focused loaded-format controls and the final native suite.
set -eu
cd "$(dirname "$0")/../../.."
export PATH=/home/philip/.cargo/bin:$PATH
export CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS=1
export TMPDIR=/var/tmp
export LRS_CHECKPOINT_EVIDENCE_ROOT="${LRS_CHECKPOINT_EVIDENCE_ROOT:-/var/tmp/latex-loaded-repairs-evidence-2026-11-14}"
cargo test -p lrs-vm --lib checkpoint::tests::loaded_ -- --ignored --nocapture --test-threads=1
cargo test -p lrs-vm -p lrs-kpse
