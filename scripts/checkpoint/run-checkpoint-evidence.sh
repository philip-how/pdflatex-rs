#!/usr/bin/env bash
# Reproduce the independent-process checkpoint evidence for the crate-private
# experimental profile.  This is a test-only entry point: the ordinary CLI has
# no checkpoint flag or per-token hook.
#
# Environment:
#   CARGO_TARGET_DIR  own target directory (default /var/tmp/live-checkpoint-target)
#   TMPDIR            defaults to /var/tmp
set -euo pipefail

ROOT=$(git rev-parse --show-toplevel)
TARGET=${CARGO_TARGET_DIR:-/var/tmp/live-checkpoint-target}
EVIDENCE=${LRS_CHECKPOINT_EVIDENCE_ROOT:-/var/tmp/live-checkpoint-evidence-r1}
DOCS="$ROOT/docs/trial/live-checkpoint-foundation-2026-11-14/evidence-r1-2026-11-14"
FULL_SUITE_LOG=${FULL_SUITE_LOG:-/var/tmp/r1-full-suite.log}
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=${TMPDIR:-/var/tmp}
export CARGO_INCREMENTAL=0

rm -rf "$EVIDENCE"
mkdir -p "$EVIDENCE"

echo "checkpoint evidence: root=$ROOT target=$TARGET tmp=$TMPDIR"
echo "checkpoint evidence: git=$(git rev-parse HEAD)"
CARGO_TARGET_DIR="$TARGET" LRS_CHECKPOINT_EVIDENCE_ROOT="$EVIDENCE" \
  cargo test -j1 -p pdflatex-rs --lib checkpoint:: -- \
  --test-threads=1 --nocapture 2>&1 | tee "$EVIDENCE/results.log"

if ! grep -q "test result: ok. 9 passed; 0 failed" "$EVIDENCE/results.log"; then
  echo "checkpoint evidence: focused controls did not report 9 passed" >&2
  exit 1
fi

rm -rf "$DOCS"
mkdir -p "$DOCS"
cp -a "$EVIDENCE/." "$DOCS/"
if [[ -f "$FULL_SUITE_LOG" ]]; then
  cp "$FULL_SUITE_LOG" "$DOCS/full-suite.log"
fi
"$ROOT/scripts/checkpoint/write-manifest.sh" "$DOCS"
echo "checkpoint evidence: archived under $DOCS"
