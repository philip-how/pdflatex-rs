#!/usr/bin/env bash
set -euo pipefail
export PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
export CARGO_TARGET_DIR=/var/tmp/v8-receipt-manager-target
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 TMPDIR=/var/tmp
export LRS_CHECKPOINT_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C
cargo test -p lrs-vm --lib --no-run --locked --offline
export LRS_CHECKPOINT_EVIDENCE_ROOT=${LRS_CHECKPOINT_EVIDENCE_ROOT:-/var/tmp/v8-receipt-manager-reproduce}
"$CARGO_TARGET_DIR/debug/deps/lrs_vm-a7deaa6d1f4f3644" checkpoint::tests::loaded_ --ignored --nocapture --test-threads=1
cargo test -j1 -p lrs-vm -p lrs-kpse --locked --offline
