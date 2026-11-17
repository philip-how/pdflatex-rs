#!/bin/sh
# Reproduce the retained real-02010 root-selector workload measurement.
# Temporary research-only driver; restore the protected source afterwards.
# Use a fresh OUT directory; the retained packet is not a replay target.
set -eu
export PATH=/home/philip/.cargo/bin:$PATH
export CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp
unset RUST_MIN_STACK
export LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export OUT=${LRS_ROOT_SELECTOR_OUT:-/var/tmp/lrs-root-selector-workload-2026-11-17}
export HELPER="$OUT/helpers/lrs_vm-root-selector-measure-18e58220"

# 0. Preflight actual free space before each build/run/evidence stage.
#    Canonical target only; serial one-job; no parallel compilation.
df -B1 /var/tmp

# 1. Apply the research-only driver patch to base 32fb4981, then build the
#    counter-free release lib test binary in the canonical target.
#    (The patch adds only cfg(test) source and is reversed in step 6.)
#    git apply ROOT-SELECTOR-WORKLOAD-2026-11-17/driver.patch
cargo test --release -p lrs-vm --lib --no-run --offline -j1

# 2. Untimed capture scout.  It captures EndPreamble/page10/page20/page25 in a
#    separate context, publishes nothing, and writes actual prefix/cursor facts
#    used by PRE-DECLARED.md.  The retained scout used an earlier build of this
#    same driver; the frozen final helper reproduced the same capture facts in
#    both production sequences below.
mkdir -p "$OUT/setup"
taskset -c 3 env \
  LRS_ROOT_SELECTOR_RUN=1 \
  LRS_ROOT_SELECTOR_OUT="$OUT" \
  LRS_SESSION_FORMAT="$LRS_SESSION_FORMAT" \
  "$CARGO_TARGET_DIR/release/deps/lrs_vm-2e9ad020dd81c7a8" \
  --exact session::root_selector_workload_tests::root_selector_capture_probe \
  --nocapture --test-threads=1

# 3. Freeze the exact retained measurement helper and its test list.
mkdir -p "$OUT/helpers"
ln "$CARGO_TARGET_DIR/release/deps/lrs_vm-2e9ad020dd81c7a8" "$HELPER"
sha256sum "$HELPER"
"$HELPER" --list > "$OUT/helpers/test-list-full.txt"

# 4. Retained measurement: two independent production contexts, one original
#    progressive owner and cap4 pool each, original P0, predeclared edits,
#    independent ordinary clean oracle per pass, external-source negative,
#    taps-on/off neutrality, one explicit recovery row.
#    Refuse an existing destination; never remove retained proof/helper data.
taskset -c 3 env \
  LRS_ROOT_SELECTOR_RUN=1 \
  LRS_ROOT_SELECTOR_OUT="$OUT" \
  LRS_SESSION_FORMAT="$LRS_SESSION_FORMAT" \
  "$HELPER" \
  --exact session::root_selector_workload_tests::root_selector_measure \
  --nocapture --test-threads=1 > "$OUT/run.log" 2>&1

# 5. Independent exactness/retention check and summary tables.
python3 "$OUT/evidence-check.py" "$OUT" > "$OUT/checks.log" 2>&1

# 6. Restore the protected source before any docs commit.
#    git apply -R ROOT-SELECTOR-WORKLOAD-2026-11-17/driver.patch
#    git diff 18e582204eb3560b441f59fd089b689de14fdae8 -- crates   # must be empty
