#!/usr/bin/env bash
set -euo pipefail
export PATH=/home/philip/.cargo/bin:$PATH
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 TMPDIR=/var/tmp
export CARGO_TARGET_DIR=/var/tmp/v7-f1-manager-target
export LRS_CHECKPOINT_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C
cargo test -p lrs-vm --lib --no-run --locked --offline
# Use a new scratch evidence root when reproducing.
export LRS_CHECKPOINT_EVIDENCE_ROOT=${LRS_CHECKPOINT_EVIDENCE_ROOT:-/var/tmp/v7-f1-manager-reproduction}
"$CARGO_TARGET_DIR/debug/deps/lrs_vm-a7deaa6d1f4f3644" checkpoint::tests::loaded_ --ignored --nocapture --test-threads=1
cargo test -j1 -p lrs-vm -p lrs-kpse --locked --offline
