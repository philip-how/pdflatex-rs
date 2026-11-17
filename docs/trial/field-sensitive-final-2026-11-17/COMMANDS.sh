#!/bin/sh
# Root final suite, exact committed source c8a03d16.
set -eu
export PATH=/home/philip/.cargo/bin:$PATH
export CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp
export LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export LRS_CHECKPOINT_FORMAT="$LRS_SESSION_FORMAT"
export LRS_SNAPSHOT_PROOF=1
export LRS_REQUIRE_REAL_ARTICLE=1
export LRS_CONTINUITY_P2_EVIDENCE=/var/tmp/lrs-field-sensitive-final-2026-11-17/evidence
cargo test --offline -j1 -p lrs-vm -p lrs-kpse
# Additional final-helper date-policy control after this suite:
# SOURCE_DATE_EPOCH=1600000000 FORCE_SOURCE_DATE=1 "$HELPER" continuity_field_sensitive_moddate --nocapture
