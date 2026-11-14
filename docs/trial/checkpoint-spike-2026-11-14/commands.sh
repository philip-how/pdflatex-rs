#!/bin/sh
# Focused checkpoint continuation spike commands (2026-11-14).
# Uses one disposable target; no retained target or format is touched.
set -eu
cd "$(dirname "$0")/../../.."
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"

CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/checkpoint-spike-target \
  TMPDIR=/var/tmp cargo test -p lrs-vm --lib \
  snapshot::tests::native_checkpoint_roundtrip_before_first_shipout \
  -- --nocapture --test-threads=1

CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/checkpoint-spike-target \
  TMPDIR=/var/tmp cargo test -p lrs-vm --lib \
  snapshot::tests::page_boundary_state_roundtrip_loses_prior_pdf_objects \
  -- --nocapture --test-threads=1

# Proof that tracked source changes are #[cfg(test)]-only:
#   git diff -- crates/lrs-vm/src/
