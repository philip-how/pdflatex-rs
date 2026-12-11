#!/usr/bin/env bash
# Test-only edit-aware prefix reuse experiment.  This does not change the
# production checkpoint contract: the ordinary resume path still requires the
# complete source to be byte-identical.
set -euo pipefail

ROOT=$(git rev-parse --show-toplevel)
TARGET=${CARGO_TARGET_DIR:-/var/tmp/edit-reuse-target}
EVIDENCE=${LRS_CHECKPOINT_EVIDENCE_ROOT:-/var/tmp/edit-reuse-evidence}
DOCS="$ROOT/docs/trial/edit-aware-prefix-reuse-repair-2026-11-14"
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=${TMPDIR:-/var/tmp}
export CARGO_INCREMENTAL=0

rm -rf "$EVIDENCE"
mkdir -p "$EVIDENCE"

echo "edit-reuse evidence: root=$ROOT target=$TARGET tmp=$TMPDIR"
echo "edit-reuse evidence: git=$(git rev-parse HEAD)"
CARGO_TARGET_DIR="$TARGET" LRS_CHECKPOINT_EVIDENCE_ROOT="$EVIDENCE" \
  cargo test -j1 -p pdflatex-rs --lib checkpoint:: -- \
  --test-threads=1 --nocapture 2>&1 | tee "$EVIDENCE/results.log"

if ! grep -q "test result: ok. 12 passed; 0 failed" "$EVIDENCE/results.log"; then
  echo "edit-reuse evidence: focused checkpoint controls did not report 12 passed" >&2
  exit 1
fi

rm -rf "$DOCS"
mkdir -p "$DOCS"
cp -a "$EVIDENCE/edit-suffix-reuse" "$DOCS/"
cp -a "$EVIDENCE/edit-plan-cross-capsule" "$DOCS/"
cp "$EVIDENCE/results.log" "$DOCS/results.log"
(
  cd "$DOCS"
  find . -type f ! -name MANIFEST.sha256 ! -name HASHES.sha256 -print0 \
    | LC_ALL=C sort -z \
    | xargs -0 -r sha256sum > HASHES.sha256
)
"$ROOT/scripts/checkpoint/write-manifest.sh" "$DOCS"
echo "edit-reuse evidence: archived under $DOCS"
