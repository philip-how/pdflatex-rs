#!/bin/sh
# Reproduce the retained repeated edited publication latency measurement.
# Temporary test-only driver; restore the protected source afterwards.
set -eu
export PATH=/home/philip/.cargo/bin:$PATH
export CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp
export LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export OUT=/var/tmp/lrs-repeat-latency-replay-$(date -u +%Y%m%dT%H%M%SZ)-$$

# 1. Apply the research-only driver patch to source HEAD 791074c5, then build
#    the counter-free release lib test binary in the canonical target.
#    git apply REPEAT-LATENCY-2026-11-17/driver.patch
cargo test --release -p lrs-vm --lib --no-run --offline -j1

# 2. Run the single driver test pinned to CPU 3.  The build output path is the
#    same lrs_vm-2e9ad020dd81c7a8 used for the frozen helper.
# Refuse an existing destination; never remove retained proof/helper data.
mkdir "$OUT"
taskset -c 3 env \
  LRS_REPEAT_LATENCY_RUN=1 \
  LRS_REPEAT_LATENCY_OUT="$OUT" \
  RUST_MIN_STACK=16777216 \
  "$CARGO_TARGET_DIR/release/deps/lrs_vm-2e9ad020dd81c7a8" \
  --exact session::repeat_latency_tests::repeat_latency_matrix --nocapture \
  > "$OUT/run.log" 2>&1

# 3. Independent exactness/retention check and summary tables.
python3 REPEAT-LATENCY-2026-11-17/evidence-check.py "$OUT"

# 4. Restore the protected source before any docs commit.
#    git apply -R REPEAT-LATENCY-2026-11-17/driver.patch
#    git diff --stat 381fbb53 -- crates    # must be empty
