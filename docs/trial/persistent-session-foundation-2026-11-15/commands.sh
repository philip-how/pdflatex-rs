#!/bin/bash
# Reproduction for the persistent-session foundation slice.
# Run from the feature checkout.  No network, manager/PLAN edits, PR, worktree,
# format build or full corpus/reference campaign.
set -euo pipefail

ROOT=$(git rev-parse --show-toplevel)
DOC="$ROOT/docs/trial/persistent-session-foundation-2026-11-15"
TARGET=${CARGO_TARGET_DIR:-/var/tmp/hyperref-canonical-role-2026-11-15/target}
RELEASE="$TARGET/release/lrs-vm"
FROZEN="$HOME/.cache/latex-rs-perf-flush-node-clone-2026-11-15/bin/lrs-vm-candidate"
FMT="$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"

export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export CARGO_TARGET_DIR="$TARGET" CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 TMPDIR=/var/tmp

# Frozen inputs.
sha256sum "$FROZEN" "$FMT"
# expected:
# 04fa128243ebb060f78aa195b4249bcfada310bba3763da682ebd88fdb73671a  lrs-vm-candidate
# a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea  pdflatex.lfmt

# Focused session tests (all 32 always-on tests).
cargo test -p lrs-vm --lib session::tests -- --test-threads=1

# Six fixed cases, three sequential attempts, release helper.  The campaign
# test returns immediately when LRS_SESSION_CAMPAIGN is unset.
rm -rf /var/tmp/lrs-session-campaign-release-2026-11-16
LRS_SESSION_CAMPAIGN=1 \
LRS_SESSION_CAMPAIGN_ROOT=/var/tmp/lrs-session-campaign-release-2026-11-16 \
cargo test --release -p lrs-vm --lib \
  session::tests::fixed_six_case_three_attempt_campaign \
  -- --nocapture --test-threads=1

# Ordinary CLI representative regression against the frozen reviewed binary.
LRS_SESSION_RELEASE_BIN="$RELEASE" python3 "$DOC/ordinary-gates.py"

# Final required suite.  Run serially.
cargo test -j1 -p lrs-vm -p lrs-kpse

# Record the unit-test inventory separately, if desired:
# cargo test -p lrs-vm --lib -- --list | tail -1
