#!/usr/bin/env bash
# Exact commands for the 2026-11-14 loaded-checkpoint overhead measurement.
# Measurement only: no source change, optimisation, format rebuild or suite run.
set -euo pipefail

WORK=/home/philip/.t3/worktrees/latex-rs/t3-0da13b6b-855d16c5c6222a0c
BASE_CHECKOUT=/home/philip/.t3/worktrees/latex-rs/t3-bed229f8-d40869584d38f7de
CACHE=/home/philip/.cache/latex-rs-perf-loaded-2026-11-14
TARGET_BASE=/home/philip/.cache/latex-rs-build-tmp/perf-loaded-baseline-2026-11-14-target
TARGET_CAND=/home/philip/.cache/latex-rs-build-tmp/perf-loaded-candidate-2026-11-14-target
FMT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
TOOLCHAIN_PATH=/home/philip/.cargo/bin:/usr/bin:/bin

# 1. Proving the retained baseline checkout is the requested engine tree.
git -C "$BASE_CHECKOUT" status --porcelain
git -C "$BASE_CHECKOUT" rev-parse HEAD
git -C "$BASE_CHECKOUT" diff --quiet 00d5b7423c396c6623f5e735da1432867f080c7d \
  -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo
git -C "$WORK" diff --quiet e3b442f1d4c5ad3b2282b5bc0294fcb6e3a52109 de04df1 \
  -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo

# 2. Serial release builds, one target each, offline/locked/jobs1.
cd "$BASE_CHECKOUT"
env PATH="$TOOLCHAIN_PATH" CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 \
  TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
  CARGO_TARGET_DIR="$TARGET_BASE" \
  /home/philip/.cargo/bin/cargo build --release -p lrs-vm -j1 --locked --offline \
  --manifest-path "$BASE_CHECKOUT/Cargo.toml"

cd "$WORK"
env PATH="$TOOLCHAIN_PATH" CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 \
  TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
  CARGO_TARGET_DIR="$TARGET_CAND" \
  /home/philip/.cargo/bin/cargo build --release -p lrs-vm -j1 --locked --offline \
  --manifest-path "$WORK/Cargo.toml"

# 3. One candidate release unit-test helper (needed for crate-private roles).
env PATH="$TOOLCHAIN_PATH" CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 \
  TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
  CARGO_TARGET_DIR="$TARGET_CAND" \
  /home/philip/.cargo/bin/cargo test --release -p lrs-vm --no-run \
  --locked --offline -j1

# 4. Paired ordinary compilation baseline vs candidate.
cd "$WORK/docs/trial/performance-loaded-checkpoint-2026-11-14"
LOADED_TAG=primary python3 bench_paired.py
LOADED_TAG=replica1 python3 bench_paired.py macro-csname macro-ifx

# 5. Untimed output verification (PDF/aux union/fonts/CMap/oracle).
python3 verify_outputs.py

# 6. Private loaded-checkpoint restart cost on the unchanged minimal article.
python3 bench_restart.py

# 7. Identities and self-excluding manifests.
sha256sum "$TARGET_BASE/release/lrs-vm" \
  "$TARGET_CAND/release/lrs-vm" \
  "$TARGET_CAND/release/deps/lrs_vm-2e9ad020dd81c7a8" "$FMT"
( cd "$WORK/docs/trial/performance-loaded-checkpoint-2026-11-14" && \
  find . -type f ! -name MANIFEST.sha256 ! -path './__pycache__/*' -print0 | \
  sort -z | xargs -0 sha256sum > MANIFEST.sha256 )
( cd "$CACHE" && find . -type f ! -name raw-sha256.txt -print0 | \
  sort -z | xargs -0 sha256sum > raw-sha256.txt )
