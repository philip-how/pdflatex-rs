#!/usr/bin/env bash
# Exact commands for the 2026-11-14 opt-in loaded-checkpoint tracking change.
# One engine+evidence delta: no format rebuild, no public CLI, no PR.
set -euo pipefail

WORK=/home/philip/.t3/worktrees/latex-rs/t3-8422567c-c6f7d2b7c543c5b3
CACHE=/home/philip/.cache/latex-rs-perf-loaded-optin-2026-11-14
TARGET=/home/philip/.cache/latex-rs-build-tmp/perf-loaded-optin-2026-11-14-target
OLD=/home/philip/.cache/latex-rs-build-tmp/perf-loaded-candidate-2026-11-14-target/release/lrs-vm
FMT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
PATH=/home/philip/.cargo/bin:/usr/bin:/bin
export PATH CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800 CARGO_TARGET_DIR="$TARGET"

mkdir -p "$TARGET" "$CACHE"
cd "$WORK"

# 1. One release build of the final engine source in a new target.
cargo build --release -p lrs-vm -j1 --locked --offline

# 2. Final native full suite (once on final source).
cargo test -p lrs-vm -p lrs-kpse --locked --offline 2>&1 | tee "$CACHE/full-suite.log"

# 3. Existing loaded controls + the new opt-in ordinary/tracked control.
cargo test -p lrs-vm --lib checkpoint::tests::loaded --locked --offline -- \
  --ignored --test-threads=1 2>&1 | tee "$CACHE/loaded-focused.log"
cargo test -p lrs-vm --lib \
  checkpoint::tests::ordinary_mode_is_untracked_while_tracked_mode_records_receipts \
  --locked --offline -- --ignored --test-threads=1 2>&1 | \
  tee "$CACHE/tracking-optin-test.log"

# 4. Paired ordinary compilation: pre-opt-in V6 c641df56 vs final opt-in build.
cd "$WORK/docs/trial/performance-loaded-checkpoint-optin-2026-11-14"
LOADED_TAG=primary python3 bench_paired.py 2>&1 | tee "$CACHE/primary.log"
LOADED_TAG=replica1 python3 bench_paired.py macro-csname macro-ifx 2>&1 | \
  tee "$CACHE/replica1.log"

# 5. Untimed PDF/font/CMap/aux-union/status equivalence.
python3 verify_outputs.py 2>&1 | tee "$CACHE/verify.log"

# 6. Identities and self-excluding evidence/manifests.
sha256sum "$OLD" "$TARGET/release/lrs-vm" "$FMT"
( cd "$WORK/docs/trial/performance-loaded-checkpoint-optin-2026-11-14" && \
  find . -type f ! -name MANIFEST.sha256 ! -path './__pycache__/*' -print0 | \
  sort -z | xargs -0 sha256sum > MANIFEST.sha256 )
( cd "$CACHE" && find . -type f ! -name raw-sha256.txt ! -path './bench/runs/*' \
  ! -path './verification/runs/*' -print0 | sort -z | \
  xargs -0 sha256sum > raw-sha256.txt )

# 7. Archive check for the committed evidence directory.
git -C "$WORK" ls-files docs/trial/performance-loaded-checkpoint-optin-2026-11-14
