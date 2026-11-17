#!/bin/sh
# Reproduce the retained refresh-latency measurement.
# Temporary test-only driver; protected source is restored afterwards.
set -eu
export PATH=/home/philip/.cargo/bin:$PATH
export CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp
export LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export OUT=/var/tmp/lrs-refresh-latency-replay-$(date -u +%Y%m%dT%H%M%SZ)-$$

# 0. Clean precheck: no protected source change before applying the patch.
git diff --quiet -- crates
test "$(git rev-parse HEAD:crates)" = "34e9563d1e1cfae064061d9ffe2638d34ce18989"

# 1. Apply the research-only driver patch and build the release lib test binary
#    in the one canonical target (serial, no incremental).
git apply docs/trial/publication-continuity-contract-2026-11-16/REFRESH-LATENCY-2026-11-17/driver.patch
cargo test --release -p lrs-vm --lib --no-run --offline -j1

# 2. Run the single driver test pinned to CPU 3. Refuse an existing destination;
#    never remove retained proof/helper data.
test ! -e "$OUT"
taskset -c 3 env \
  LRS_REFRESH_LATENCY_RUN=1 \
  LRS_REFRESH_LATENCY_OUT="$OUT" \
  RUST_MIN_STACK=16777216 \
  "$CARGO_TARGET_DIR/release/deps/lrs_vm-2e9ad020dd81c7a8" \
  --exact session::refresh_latency_tests::refresh_latency_research --nocapture \
  > "$OUT/../$(basename "$OUT").log" 2>&1

# 3. Independent exactness/retention check and compact summary tables.
python3 docs/trial/publication-continuity-contract-2026-11-16/REFRESH-LATENCY-2026-11-17/evidence-check.py "$OUT"
python3 docs/trial/publication-continuity-contract-2026-11-16/REFRESH-LATENCY-2026-11-17/summarize.py "$OUT" docs/trial/publication-continuity-contract-2026-11-16/REFRESH-LATENCY-2026-11-17

# 4. Restore protected source before any docs commit.
git apply -R docs/trial/publication-continuity-contract-2026-11-16/REFRESH-LATENCY-2026-11-17/driver.patch
git diff --quiet -- crates
test "$(git rev-parse HEAD:crates)" = "34e9563d1e1cfae064061d9ffe2638d34ce18989"
