#!/bin/sh
# Stage-2 native differential pilot, 2026-11-13.  Reference-only intake is
# immutable; this script verifies it, runs the retained reviewed native binary
# on the 12 reference-ready pristine sources, and compares with public texbench
# APIs.  Raw candidate evidence stays outside git under HOME cache.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-7590a7dd
HERE="$ROOT/docs/trial/corpus-stage2-native-pilot-2026-11-13"
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-native-pilot-2026-11-13
BINARY=/home/philip/.cache/latex-rs-build-tmp/pdf-infodict-target/release/lrs-vm
FORMAT=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
export TMPDIR=/var/tmp

# 0. Immutable inputs: source runtime tree, retained runtime hashes, reference
#    intake hashes.  Any mismatch stops before a candidate case runs.
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --name-only c8e214e..5f945e5 -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
test "$(sha256sum "$BINARY" | cut -d' ' -f1)" = \
  76fd59affe5dec18b4ab9b869dedb52084391b18dee8f3604c866353cc09a01a
test "$(sha256sum "$FORMAT" | cut -d' ' -f1)" = \
  32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d
sha256sum "$ROOT"/docs/trial/corpus-expansion-stage2-2026-11-13/source-lock.json \
  "$ROOT"/docs/trial/corpus-expansion-stage2-2026-11-13/reference-results.json \
  "$ROOT"/docs/trial/corpus-expansion-stage2-2026-11-13/reference_inventory.py \
  "$ROOT"/docs/trial/corpus-expansion-stage2-2026-11-13/commands.sh

# 1. Native differential pilot.  Small cases first, 80-page last; serial, 120 s
#    per engine pass, no shell escape, retained reference schedule/artifacts.
#    The pilot itself stopped before the 00:20Z report cutoff and 00:40Z
#    checkpoint; this replay has no artificial wall-clock deadline.
python3 "$HERE/run_native_pilot.py" --output "$CACHE" --timeout 120 \
  --ids arxiv-2611.14043 arxiv-2611.14483 arxiv-2611.14480 arxiv-2611.14464 \
        arxiv-2611.14465 arxiv-2611.14123 arxiv-2611.14333 arxiv-2611.14515 \
        arxiv-2611.14125 arxiv-2611.14469 arxiv-2611.14248 arxiv-2611.14517

# 2. Raw evidence checksums (candidate PDFs, every-pass logs, aux diffs, full
#    per-case reports, first-run determinism copy, repro) and the committed
#    summary-only report artifacts.
cd "$CACHE"
find cases first-run-cases repro-linebreak-14043 engine.json results.json \
  run.log verification.txt -type f ! -name raw-sha256.txt -print0 | \
  sort -z | xargs -0 sha256sum > raw-sha256.txt
sha256sum raw-sha256.txt
cd "$ROOT"
sha256sum "$HERE"/run_native_pilot.py "$HERE"/input-lock.json \
  "$HERE"/results.json "$HERE"/commands.sh "$HERE"/repro-linebreak-14043.tex \
  "$ROOT"/docs/trial/CORPUS-STAGE2-NATIVE-PILOT-2026-11-13.md > "$HERE/SHA256SUMS"
sha256sum "$HERE"/SHA256SUMS
