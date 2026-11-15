#!/usr/bin/env bash
# Run from this feature checkout. Historical feature artifacts remain immutable.
set -euo pipefail
export PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
export CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C
export LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
cargo test -j1 -p lrs-vm -p lrs-kpse
# Focused rerun without building; frozen helper contains 334 named tests.
/var/tmp/lrs-session-r1-r5-2026-11-15/helpers/lrs_vm-libtest-session-r1-r5 session::tests:: --nocapture --test-threads=1
# Representative ordinary comparison, not a new pdfTeX or timing campaign.
LRS_SESSION_RELEASE_BIN=/var/tmp/lrs-session-r1-r5-2026-11-15/helpers/lrs-vm-release LRS_SESSION_GATES_OUT=/var/tmp/lrs-session-r1-r5-ordinary-repro python3 docs/trial/persistent-session-foundation-2026-11-15/ordinary-gates.py
