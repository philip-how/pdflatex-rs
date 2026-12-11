#!/usr/bin/env bash
# Reproduce the crate-private V3 edit-aware checkpoint evidence.
#
# The ordinary V2 profile is untouched: this script exercises the separate
# V3 capsule/profile, a real on-disk suffix edit, a fresh-process resume that
# receives only the capsule and current source, and fresh-capture refusals.
#
# Environment:
#   CARGO_TARGET_DIR       own target directory (default /var/tmp/edit-aware-prod-target)
#   LRS_CHECKPOINT_EVIDENCE_ROOT  fresh evidence root (default /var/tmp/...)
#   FULL_SUITE_LOG         optional supplied full-suite log to archive
set -euo pipefail

ROOT=$(git rev-parse --show-toplevel)
TARGET=${CARGO_TARGET_DIR:-/var/tmp/edit-aware-prod-target}
EVIDENCE=${LRS_CHECKPOINT_EVIDENCE_ROOT:-/var/tmp/edit-aware-production-evidence-2026-11-14}
DOCS="$ROOT/docs/trial/edit-aware-checkpoint-production-2026-11-14"
FULL_SUITE_LOG=${FULL_SUITE_LOG:-/var/tmp/edit-aware-prod-full-suite.log}
RETAINED_FORMAT=${LRS_REAL_FORMAT:-/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt}
export PATH="$HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin"
export TMPDIR=${TMPDIR:-/var/tmp}
export CARGO_INCREMENTAL=0

rm -rf "$EVIDENCE"
mkdir -p "$EVIDENCE"

echo "edit-aware evidence: root=$ROOT target=$TARGET tmp=$TMPDIR"
echo "edit-aware evidence: git=$(git rev-parse HEAD)"
CARGO_TARGET_DIR="$TARGET" LRS_CHECKPOINT_EVIDENCE_ROOT="$EVIDENCE" \
  cargo test --locked --offline -j1 -p pdflatex-rs --lib checkpoint:: -- \
  --test-threads=1 --nocapture 2>&1 | tee "$EVIDENCE/results.log"

if ! grep -q "test result: ok. 15 passed; 0 failed" "$EVIDENCE/results.log"; then
  echo "edit-aware evidence: focused controls did not report 15 passed" >&2
  exit 1
fi

if [[ -f "$RETAINED_FORMAT" ]]; then
  LRS_REAL_FORMAT="$RETAINED_FORMAT" CARGO_TARGET_DIR="$TARGET" \
    cargo test --locked --offline -j1 -p pdflatex-rs --test format \
    actual_real_format_map_and_primitives -- --ignored --nocapture \
    2>&1 | tee "$EVIDENCE/retained-format.log"
else
  echo "edit-aware evidence: retained schema-33 format not found at $RETAINED_FORMAT" >&2
  exit 1
fi

rm -rf "$DOCS"
mkdir -p "$DOCS"
cp -a "$EVIDENCE/edit-prefix-reuse" "$DOCS/"
cp -a "$EVIDENCE/edit-cross-crlf" "$DOCS/"
cp -a "$EVIDENCE/edit-cross-trailing-spaces" "$DOCS/"
cp -a "$EVIDENCE/edit-cross-no-final-newline" "$DOCS/"
for name in \
  edit-neg-consumed-whitespace \
  edit-neg-current-buffer \
  edit-neg-bad-cursor \
  edit-neg-frame-corruption \
  edit-neg-env \
  edit-neg-resource \
  edit-neg-absent-vf \
  edit-neg-existing-output \
  edit-neg-late-lookup \
  edit-owned-output
do
  cp -a "$EVIDENCE/$name" "$DOCS/"
done
cp "$EVIDENCE/results.log" "$DOCS/results.log"
cp "$EVIDENCE/retained-format.log" "$DOCS/retained-format.log"
if [[ -f "$FULL_SUITE_LOG" ]]; then
  cp "$FULL_SUITE_LOG" "$DOCS/full-suite.log"
fi
(
  cd "$DOCS"
  find . -type f ! -name MANIFEST.sha256 ! -name HASHES.sha256 -print0 \
    | LC_ALL=C sort -z \
    | xargs -0 -r sha256sum > HASHES.sha256
)
"$ROOT/scripts/checkpoint/write-manifest.sh" "$DOCS"
echo "edit-aware evidence: archived under $DOCS"
