#!/bin/sh
# Stage-3 last-node engine recheck, 2026-11-13.
#
# Five prior stage-3 residuals are replayed once, serially, on the exact
# last-node engine source 435ed21.  The stage-3 reference intake is immutable
# and is verified, never recompiled.  Candidate work dirs are fresh source-only
# copies; every public auxiliary suffix is snapshotted on every locked pass and
# compared with the immutable reference pass snapshot.  Raw evidence stays
# outside git under HOME cache.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-91fd6267
HERE="$ROOT/docs/trial/stage3-lastnode-recheck-2026-11-13"
STAGE3="$ROOT/docs/trial/corpus-expansion-stage3-arxiv-2026-11-13"
REF_CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-arxiv-2026-11-13
OLD_CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-residual-recheck-2026-11-13
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage3-lastnode-recheck-2026-11-13
BINARY=/var/tmp/lrs-diag-target/debug/lrs-vm
FORMAT=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
export TMPDIR=/var/tmp

# 0. Actual UTC and immutable inputs.  Current trial head must have the exact
#    435ed21 engine/source-relevant tree; retained binary/format hashes and
#    schema-32 header; stage-3 artifacts and the complete 1,251-file raw
#    manifest with no self-entry; prior 581-file evidence unchanged.
date -u +%Y-%m-%dT%H:%M:%SZ
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --name-only 435ed218c799f06dcd514af75b27f2bbd6cc7564..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock bench/texbench
test "$(sha256sum "$BINARY" | cut -d' ' -f1)" = \
  856f4031a5a89fe483dfc20f53632a32d742b70efae81c3507f3ddc50a0235ca
test "$(stat -c %s "$BINARY")" = 63539592
test "$(sha256sum "$FORMAT" | cut -d' ' -f1)" = \
  32e8133c8fdcc42ef87b6d5ea7200519250c3e475670c00badd01746a707744d
test "$(stat -c %s "$FORMAT")" = 11326128
python3 -c 'import pathlib; d=pathlib.Path("'"$FORMAT"'").read_bytes(); assert d[:8]==b"LRSFMT01" and int.from_bytes(d[8:12],"little")==32'
sha256sum "$STAGE3"/source-lock.json "$STAGE3"/reference-results.json \
  "$STAGE3"/commands.sh "$STAGE3"/reference_inventory.py "$REF_CACHE"/logs/raw-sha256.txt
test "$(wc -l < "$REF_CACHE"/logs/raw-sha256.txt)" -eq 1251
! grep -q 'logs/raw-sha256.txt' "$REF_CACHE"/logs/raw-sha256.txt
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)
sha256sum "$OLD_CACHE"/raw-sha256.txt
test "$(wc -l < "$OLD_CACHE"/raw-sha256.txt)" -eq 581
! grep -q 'raw-sha256.txt' "$OLD_CACHE"/raw-sha256.txt
(cd "$OLD_CACHE" && sha256sum -c raw-sha256.txt >/dev/null)

# 1. Preflight run lock: exactly five ready IDs, 18 locked passes, 196 locked
#    reference pages, one reference BibTeX run at pass 1 per case, all
#    reference pass auxiliary/PDF/external hashes.
python3 "$HERE/run_lastnode_recheck.py" --preflight-only --output "$CACHE"

# 2. One serial campaign.  Candidate argv is the explicit -no-shell-escape
#    form resolved through texbench.runner.resolve_candidate; 120 s per pass;
#    locked pass schedule; external BibTeX bytes installed after each locked
#    pass and before the pass snapshot; no external tools run by the candidate.
#    Actual run: 2026-11-13T12:49:25Z-12:54:39Z.
python3 "$HERE/run_lastnode_recheck.py" --output "$CACHE" --timeout 120 \
  --deadline-utc 2026-11-13T13:04:00Z \
  --ids arxiv-2611.14468 arxiv-2611.14492 arxiv-2611.14511 \
        arxiv-2611.14514 arxiv-2611.14140 \
  | tee "$CACHE/run.log"

# 3. Read-only target first-difference windows from the retained PDFs.  The
#    engine is not rerun.
python3 "$HERE/diagnose_target.py" "$CACHE"

# 4. Postflight: immutable reference manifest, prior 581-file raw evidence,
#    then own candidate raw manifest excluding itself.
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)
(cd "$OLD_CACHE" && sha256sum -c raw-sha256.txt >/dev/null)
cd "$CACHE"
find cases engine.json source-runtime.json run-lock.json preflight.json \
  postflight.json results.json run.log target-diagnostics.json \
  -type f ! -name raw-sha256.txt -print0 \
  | sort -z | xargs -0 sha256sum > raw-sha256.txt
! grep -q 'raw-sha256.txt' raw-sha256.txt
wc -l raw-sha256.txt
sha256sum raw-sha256.txt
cd "$ROOT"
cp "$CACHE"/run-lock.json "$CACHE"/preflight.json "$CACHE"/postflight.json \
  "$CACHE"/results.json "$HERE"/
sha256sum \
  docs/trial/STAGE3-LASTNODETYPE-RECHECK-2026-11-13.md \
  docs/trial/stage3-lastnode-recheck-2026-11-13/run_lastnode_recheck.py \
  docs/trial/stage3-lastnode-recheck-2026-11-13/diagnose_target.py \
  docs/trial/stage3-lastnode-recheck-2026-11-13/commands.sh \
  docs/trial/stage3-lastnode-recheck-2026-11-13/run-lock.json \
  docs/trial/stage3-lastnode-recheck-2026-11-13/preflight.json \
  docs/trial/stage3-lastnode-recheck-2026-11-13/postflight.json \
  docs/trial/stage3-lastnode-recheck-2026-11-13/results.json \
  > "$HERE/SHA256SUMS"
! grep -q 'SHA256SUMS' "$HERE/SHA256SUMS"
sha256sum "$HERE/SHA256SUMS"
