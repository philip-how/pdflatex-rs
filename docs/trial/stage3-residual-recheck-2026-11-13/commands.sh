#!/bin/sh
# Stage-3 residual CURRENT-engine recheck, 2026-11-13.
#
# Exactly five previously differing stage-3 papers are rechecked with the
# retained current repair-union debug engine.  The stage-3 reference intake is
# immutable and is verified, never recompiled.  Candidate work dirs are fresh
# source-only copies; locked reference pass counts and external BibTeX bytes
# are replayed at the exact locked pass numbers.  Raw evidence stays outside
# git under HOME cache.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-c7891500
HERE="$ROOT/docs/trial/stage3-residual-recheck-2026-11-13"
STAGE3="$ROOT/docs/trial/corpus-expansion-stage3-arxiv-2026-11-13"
REF_CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-2026-11-13
OLD_CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-native-pilot-2026-11-13
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-residual-recheck-2026-11-13
BINARY=/home/philip/.t3/worktrees/latex-rs/t3-a36c9ddf/target/debug/lrs-vm
FORMAT=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
export TMPDIR=/var/tmp

# 0. Actual UTC and immutable inputs.  Current trial head must have the tested
#    engine-relevant tree; retained runtime/format hashes and schema-32 header;
#    stage-3 artifacts and the complete 1,251-file raw manifest (no self-entry).
date -u +%Y-%m-%dT%H:%M:%SZ
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --name-only 4f6b3cd3a1ce3473aff7fedefba2d682108f169d..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
test "$(sha256sum "$BINARY" | cut -d' ' -f1)" = \
  72db51f270d17230ba5c49340f0ca964f05a096005902eb68cc24c14def12027
test "$(stat -c %s "$BINARY")" = 63537768
test "$(sha256sum "$FORMAT" | cut -d' ' -f1)" = \
  32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d
test "$(stat -c %s "$FORMAT")" = 11326128
python3 -c 'import pathlib; d=pathlib.Path("'"$FORMAT"'").read_bytes(); assert d[:8]==b"LRSFMT01" and int.from_bytes(d[8:12],"little")==32'
sha256sum "$STAGE3"/source-lock.json "$STAGE3"/reference-results.json \
  "$STAGE3"/commands.sh "$STAGE3"/reference_inventory.py "$REF_CACHE"/logs/raw-sha256.txt
test "$(wc -l < "$REF_CACHE"/logs/raw-sha256.txt)" -eq 1251
! grep -q 'logs/raw-sha256.txt' "$REF_CACHE"/logs/raw-sha256.txt
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)
sha256sum "$OLD_CACHE"/run-lock.json "$OLD_CACHE"/results.json "$OLD_CACHE"/raw-sha256.txt

# 1. Preflight run lock: exactly five ready IDs, 18 locked passes, 196 locked
#    reference pages, one BibTeX install at pass 1 per case, all reference
#    hashes.  No old pass and no 14032 is selected.
python3 "$HERE/run_residual_recheck.py" --preflight-only --output "$CACHE"

# 2. One serial CURRENT-engine run.  Candidate argv is the explicit
#    -no-shell-escape form resolved through texbench.runner.resolve_candidate;
#    120 s per pass, locked pass schedule, external BibTeX bytes installed at
#    the exact locked pass numbers, no external tools run by the candidate.
#    Actual run: 2026-11-13T11:41:50Z-11:47:00Z.
python3 "$HERE/run_residual_recheck.py" --output "$CACHE" --timeout 120 \
  --deadline-utc 2026-11-13T12:02:00Z \
  --ids arxiv-2611.14492 arxiv-2611.14468 arxiv-2611.14511 \
        arxiv-2611.14514 arxiv-2611.14140 \
  | tee "$CACHE/run.log"

# 3. Postflight: reference raw manifest again, old pilot evidence again, own
#    candidate evidence manifest excluding itself.  Then committed-artifact
#    checksums excluding SHA256SUMS itself.
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)
sha256sum "$OLD_CACHE"/run-lock.json "$OLD_CACHE"/results.json "$OLD_CACHE"/raw-sha256.txt
cd "$CACHE"
find cases engine.json source-runtime.json run-lock.json preflight.json \
  postflight.json results.json run.log -type f ! -name raw-sha256.txt -print0 \
  | sort -z | xargs -0 sha256sum > raw-sha256.txt
! grep -q 'raw-sha256.txt' raw-sha256.txt
wc -l raw-sha256.txt
sha256sum raw-sha256.txt
cd "$ROOT"
cp "$CACHE"/run-lock.json "$CACHE"/preflight.json "$CACHE"/postflight.json \
  "$CACHE"/results.json "$HERE"/
sha256sum docs/trial/stage3-residual-recheck-2026-11-13/run_residual_recheck.py \
  docs/trial/stage3-residual-recheck-2026-11-13/run-lock.json \
  docs/trial/stage3-residual-recheck-2026-11-13/preflight.json \
  docs/trial/stage3-residual-recheck-2026-11-13/postflight.json \
  docs/trial/stage3-residual-recheck-2026-11-13/results.json \
  docs/trial/stage3-residual-recheck-2026-11-13/commands.sh \
  docs/trial/STAGE3-RESIDUAL-RECHECK-2026-11-13.md \
  > "$HERE/SHA256SUMS"
! grep -q 'SHA256SUMS' "$HERE/SHA256SUMS"
sha256sum "$HERE/SHA256SUMS"
