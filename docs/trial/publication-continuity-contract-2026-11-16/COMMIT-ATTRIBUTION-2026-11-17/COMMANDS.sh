#!/bin/sh
# Reproduce the commit subphase attribution run.  Temporary test-only
# instrumentation; restore the protected source afterwards.
set -eu
export PATH=/home/philip/.cargo/bin:$PATH
export CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp
export LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export OUT=/var/tmp/lrs-repeat-attribution-replay-$(date -u +%Y%m%dT%H%M%SZ)-$$

# 1. Apply the temporary patch to base 64fcad55 (driver + test-only taps).
#    git apply COMMIT-ATTRIBUTION-2026-11-17/driver-and-taps.patch
cargo test --release -p lrs-vm --lib --no-run --offline -j1

# 2. Refuse an existing OUT; never delete retained proof/helper data.
#    Three rows are not run here: this driver runs the page25 attribution
#    row and the normal control only.
mkdir "$OUT"
taskset -c 3 env \
  LRS_ATTRIBUTION_RUN=1 \
  LRS_ATTRIBUTION_OUT="$OUT" \
  RUST_MIN_STACK=16777216 \
  "$CARGO_TARGET_DIR/release/deps/lrs_vm-2e9ad020dd81c7a8" \
  --exact session::repeat_attribution_tests::repeat_attribution_matrix \
  --nocapture > "$OUT/run.log" 2>&1

# 3. Independent exactness, reconciliation, overhead, ledger and refusal
#    checks; writes attribution.tsv/summary and verification.txt.
python3 COMMIT-ATTRIBUTION-2026-11-17/attribution-check.py "$OUT"

# 4. Restore the protected source before any docs commit.
#    git apply -R COMMIT-ATTRIBUTION-2026-11-17/driver-and-taps.patch
#    git diff --stat 64fcad55 -- crates    # must be empty
