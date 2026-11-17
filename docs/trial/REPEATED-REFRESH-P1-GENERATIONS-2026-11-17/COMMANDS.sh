#!/bin/sh
# Actual P1 verification on exact committed source 53d2ca51.
# Canonical target, serial CARGO_INCREMENTAL=0, TMPDIR=/var/tmp, genuine format.
set -eu
run() {
  env -u RUST_MIN_STACK PATH=/home/philip/.cargo/bin:$PATH \
    CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target \
    CARGO_INCREMENTAL=0 TMPDIR=/var/tmp \
    LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt \
    cargo "$@"
}
run test --offline -j1 -p lrs-vm --no-run
run test --offline -j1 -p lrs-vm --lib -- --list > test-list.txt
export LRS_REFRESH_EVIDENCE_ROOT=/var/tmp/lrs-refresh-p1-final-2026-11-17
run test --offline -j1 -p lrs-vm --lib session::refresh_tests -- --test-threads=1
run test --offline -j1 -p lrs-vm --lib session::retention_tests -- --test-threads=1
