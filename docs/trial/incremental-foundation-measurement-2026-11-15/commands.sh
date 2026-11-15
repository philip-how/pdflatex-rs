#!/bin/bash
# Reproduction commands for the 2026-11-15 incremental-foundation slice.
# Run from the feature checkout.  The diagnostic patch is applied only for
# this build; the commands restore crates/ before the final clean check.
set -euo pipefail

ROOT=$(git rev-parse --show-toplevel)
DOC="$ROOT/docs/trial/incremental-foundation-measurement-2026-11-15"
CACHE=${CACHE:-/home/philip/.cache/latex-rs-incremental-foundation-2026-11-15}
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
FROZEN=/home/philip/.cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate
FMT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
DIAG="$CACHE/bin/lrs-vm-diag-3d658f8f"

export PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
export CARGO_TARGET_DIR="$TARGET" CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1
export TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800

mkdir -p "$CACHE/bin" "$CACHE/raw"

# 0. Frozen inputs unchanged.
sha256sum "$FROZEN" "$FMT"
# expected:
# 04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a  lrs-vm-candidate
# a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea  pdflatex.lfmt

# 1. Apply the exact diagnostic patch to the clean engine tree.
git apply --check "$DOC/instrumentation/instrumentation.patch"
git apply "$DOC/instrumentation/instrumentation.patch"

# 2. Release diagnostic build.  Only lrs-vm is rebuilt in the canonical
#    target; deps are reused.  Never use this target's existing binary as a
#    baseline.
cargo build --release -p lrs-vm --locked --offline
cp "$TARGET/release/lrs-vm" "$DIAG"
sha256sum "$DIAG"

# 3. Fixed-sample E1 and destructive E2 probe campaign (seeds, 3 reps,
#    frozen/diag/diag-off controls).  It writes only into $CACHE.
python3 "$DOC/measure.py" > "$CACHE/raw/campaign.log" 2>&1

# 4. Read-only analysis of the retained records.
python3 "$DOC/analyze.py" > "$CACHE/raw/analyze.out" 2>&1

# 5. Restore all engine source and verify the protected tree is byte-clean.
git checkout -- \
  crates/lrs-vm/src/dispatch.rs \
  crates/lrs-vm/src/dump.rs \
  crates/lrs-vm/src/eqtb.rs \
  crates/lrs-vm/src/input.rs \
  crates/lrs-vm/src/lib.rs \
  crates/lrs-vm/src/main.rs \
  crates/lrs-vm/src/nodes.rs \
  crates/lrs-vm/src/pdf/mod.rs \
  crates/lrs-vm/src/pdf/object.rs \
  crates/lrs-vm/src/pdf/shipout.rs
rm -f crates/lrs-vm/src/diag.rs
git diff --quiet -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo
git diff --quiet -- docs/trial/MANAGER-NOTES.md docs/trial/PLAN.md
echo "protected tree and manager/PLAN clean"

# 6. Optional: verify the retained patch still applies to the clean tree.
git apply --check "$DOC/instrumentation/instrumentation.patch"
echo "diagnostic patch applies cleanly"
