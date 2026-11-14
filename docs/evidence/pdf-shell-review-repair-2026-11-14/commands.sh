#!/bin/sh
# Reproduce in fresh paths; execution.json records the exact original commands.
set -eu
export PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
export TMPDIR=/var/tmp CARGO_INCREMENTAL=0
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-/var/tmp/v10-review-repair-replay-target}
export LRS_CHECKPOINT_EVIDENCE_ROOT=${LRS_CHECKPOINT_EVIDENCE_ROOT:-/var/tmp/v10-review-repair-replay}
export SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C
unset RUST_MIN_STACK
cargo test -j1 -p lrs-vm --lib --no-run
BIN="$CARGO_TARGET_DIR/debug/deps/lrs_vm-a7deaa6d1f4f3644"
"$BIN" checkpoint::loaded_pdf::unit_tests --nocapture --test-threads=1
"$BIN" --exact checkpoint::tests::loaded_pdf_shell_negatives_and_retry_are_fail_closed --ignored --nocapture --test-threads=1
"$BIN" --exact checkpoint::tests::loaded_pdf_shell_independent_process_resume --ignored --nocapture --test-threads=1
cargo test -j1 -p lrs-vm -p lrs-kpse
