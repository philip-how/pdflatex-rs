#!/bin/sh
# Stage-3 arXiv native differential pilot, 2026-11-13.  The reference-only
# intake is immutable; this script verifies it, runs the retained reviewed
# native binary on the 11 reference-ready pristine sources, and compares every
# pass's auxiliary bytes and the final PDFs with public texbench APIs.  Raw
# candidate evidence stays outside git under HOME cache.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-9a6b1bc5
HERE="$ROOT/docs/trial/corpus-stage3-arxiv-native-pilot-2026-11-13"
STAGE3="$ROOT/docs/trial/corpus-expansion-stage3-arxiv-2026-11-13"
REF_CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-2026-11-13
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-native-pilot-2026-11-13
BINARY=/home/philip/.t3/worktrees/latex-rs/t3-26650b99/target/debug/lrs-vm
FORMAT=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
export TMPDIR=/var/tmp

# 0. Immutable inputs: current tree equals the tested engine source, retained
#    runtime hashes, schema-32 format header, stage-3 artifact hashes and the
#    complete stage-3 raw manifest (1,251 files, no self-entry).
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --name-only e7960bc2df6d12c6b174240a4cfc564243922e9d..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
test "$(sha256sum "$BINARY" | cut -d' ' -f1)" = \
  3b0d9e8183576930417ff5af09a2e948427b55b2943cbc5441c5d4d4a03fe95f
test "$(sha256sum "$FORMAT" | cut -d' ' -f1)" = \
  32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d
python3 -c 'import pathlib; d=pathlib.Path("'"$FORMAT"'").read_bytes(); assert d[:8]==b"LRSFMT01" and int.from_bytes(d[8:12],"little")==32'
sha256sum "$STAGE3"/source-lock.json "$STAGE3"/reference-results.json \
  "$STAGE3"/commands.sh "$STAGE3"/reference_inventory.py "$REF_CACHE"/logs/raw-sha256.txt
test "$(wc -l < "$REF_CACHE"/logs/raw-sha256.txt)" -eq 1251
! grep -q 'logs/raw-sha256.txt' "$REF_CACHE"/logs/raw-sha256.txt
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)

# 1. Preflight run lock.  Verifies all 20 pinned IDs are new/deduplicated,
#    11 ready / 8 unavailable / 1 XeLaTeX-excluded, 35 passes, 382 pages,
#    every native status still not_run, and every reference artifact hash.
python3 "$HERE/run_native_pilot.py" --preflight-only --output "$CACHE"

# 2. Native differential pilot.  Small cases first, largest last; serial, 120 s
#    per engine pass, no shell escape, locked reference pass schedule and
#    external-output installation timing.  The deadline starts no new case
#    after the bounded pilot window; already-started cases finish.
python3 "$HERE/run_native_pilot.py" --output "$CACHE" --timeout 120 \
  --deadline-utc 2026-11-13T10:58:00Z \
  --ids arxiv-2611.14415 arxiv-2611.14432 arxiv-2611.14337 arxiv-2611.14492 \
        arxiv-2611.14468 arxiv-2611.14511 arxiv-2611.14502 arxiv-2611.14032 \
        arxiv-2611.14140 arxiv-2611.14514 arxiv-2611.14226 \
  | tee "$CACHE/run.log"

# 3. Postflight: reference raw manifest again, candidate evidence manifest
#    excluding itself, and committed-artifact checksums.
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)
cd "$CACHE"
find cases repro-type1-14032 engine.json source-runtime.json run-lock.json \
  preflight.json postflight.json results.json verification.txt run.log -type f \
  ! -name raw-sha256.txt -print0 | sort -z | xargs -0 sha256sum > raw-sha256.txt
sha256sum raw-sha256.txt
cd "$ROOT"
sha256sum "$HERE"/run_native_pilot.py "$HERE"/run-lock.json \
  "$HERE"/results.json "$HERE"/commands.sh "$HERE"/repro-type1-14032.tex \
  "$ROOT"/docs/trial/CORPUS-STAGE3-ARXIV-NATIVE-PILOT-2026-11-13.md \
  > "$HERE/SHA256SUMS"
sha256sum "$HERE/SHA256SUMS"
