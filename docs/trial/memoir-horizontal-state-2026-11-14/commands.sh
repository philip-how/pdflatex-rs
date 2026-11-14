#!/bin/sh
# Bounded evidence rerun.  Part A uses the retained V8 helper and builds
# nothing.  Part B applies the unapplied test-only diagnostic patch, builds
# one own target, runs the two modes, then restores the source tree.
set -eu
ROOT="$(git rev-parse --show-toplevel)"
HERE="$ROOT/docs/trial/memoir-horizontal-state-2026-11-14"
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp

# ---- Part A: aux-changing suffix edit, retained helper, no build ----
python3 "$HERE/driver.py" --part-a

# ---- Part B: pending-horizontal-paragraph State roundtrip ----
# Own target only; never point CARGO_TARGET_DIR at a retained evidence target.
git -C "$ROOT" apply "$HERE/diagnostic.patch"
trap 'git -C "$ROOT" checkout -- crates/lrs-vm/src/dispatch.rs crates/lrs-vm/src/fonts.rs crates/lrs-vm/src/snapshot.rs' EXIT INT TERM
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/horiz-state-target \
  cargo test -p lrs-vm --lib --no-run -j1 >/var/tmp/horiz-state-build.log 2>&1
BIN=$(ls -t /var/tmp/horiz-state-target/debug/deps/lrs_vm-* 2>/dev/null | grep -v '\.d$' | head -1)
test -x "$BIN"
for MODE in 0 1; do
  SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C \
  LRS_HORIZONTAL_AUGMENTED="$MODE" \
  LRS_HORIZONTAL_ROOT=/var/tmp/horiz-state-evidence \
  "$BIN" --exact snapshot::pending_para_tests::native_pending_horizontal_paragraph_state_roundtrip \
    --nocapture --test-threads=1
done
