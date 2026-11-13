#!/bin/sh
# Stage-7 arXiv native differential pilot, 2026-11-13.  Exact commands used for
# the completed bounded pilot.  The stage-7 reference-only intake is immutable
# and is never recompiled here.  The retained reviewed schema-33 native binary
# runs on the 19 reference-ready pristine sources; every locked pass's
# auxiliary bytes and suffix presence and the final PDF are compared with the
# unchanged public texbench comparer.  Raw evidence stays outside git under the
# HOME cache.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-0d19797f
HERE="$ROOT/docs/trial/corpus-stage7-native-pilot-2026-11-13"
STAGE7="$ROOT/docs/trial/corpus-expansion-stage7-arxiv-2026-11-13"
REF_CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage7-arxiv-2026-11-13
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage7-native-pilot-2026-11-13
BINARY=/home/philip/.cache/latex-rs-build-tmp/bibline-05280-target/debug/lrs-vm
FORMAT=/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt
export TMPDIR=/var/tmp

# 0. Immutable inputs: current tree equals the tested engine source and the
#    reviewed harness, retained runtime hashes, schema-33 format header, stage-7
#    artifact hashes and the complete stage-7 raw manifest (610 files, no
#    self-entry).  The Monday 2026-11-16T00:55:00Z pause was checked before the
#    run: enabled=true, boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47,
#    nextRunAt=2026-11-16T00:55:00.000Z.
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --name-only 520826cf4a3eb9a7ce492254ced3c2ae426aef4e..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
git -C "$ROOT" diff --name-only 5b8d6b4ca1b30d4506222410cf4e9c63fe5732d7..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
git -C "$ROOT" diff --name-only b88bcaf3071916135ff849d2189cc0bc80fa8807..HEAD -- \
  bench/texbench/texbench bench/texbench/tests
test "$(sha256sum "$BINARY" | cut -d' ' -f1)" = \
  caf5fe6ebd66891fe0de71a672398229078f3b416b451bcdab121162cf1146a9
test "$(sha256sum "$FORMAT" | cut -d' ' -f1)" = \
  a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224
test "$(stat -c %s "$BINARY")" -eq 64310136
test "$(stat -c %s "$FORMAT")" -eq 11326528
python3 -c 'import pathlib; d=pathlib.Path("'"$FORMAT"'").read_bytes(); assert d[:8]==b"LRSFMT01" and int.from_bytes(d[8:12],"little")==33'
test "$(sha256sum "$STAGE7"/source-lock.json | cut -d' ' -f1)" = \
  59ef57a1a57ca80e28fe8eee6e829804114266eaa9fd3d2705fea590413b227c
test "$(sha256sum "$STAGE7"/reference-results.json | cut -d' ' -f1)" = \
  dd0e0663166e4c26c4eda836be377b345b58abade22c6a1be4d19e5b962bded1
test "$(sha256sum "$STAGE7"/commands.sh | cut -d' ' -f1)" = \
  832e3b5c977fcb0104509a1f6948484b11b86f1cdf7dcd09ab39d3f6f9ac4273
test "$(sha256sum "$STAGE7"/reference_inventory.py | cut -d' ' -f1)" = \
  81682cde356883888a80dcba38274746450c408514e6793504806238f7c16f77
test "$(sha256sum "$STAGE7"/new-catalogue-metadata.json | cut -d' ' -f1)" = \
  f4c9b81a1751ef06d27b99d9db40da82ee23dd5491ae8cd1ec86e4116cd5d1b9
test "$(sha256sum "$REF_CACHE"/logs/raw-sha256.txt | cut -d' ' -f1)" = \
  ace2f5a2d2b38c0881465637abeeda0ab881375cb9b3b469cafbba7da97f49ac
test "$(wc -l < "$REF_CACHE"/logs/raw-sha256.txt)" -eq 610
! grep -q 'logs/raw-sha256.txt' "$REF_CACHE"/logs/raw-sha256.txt
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)

# 1. Preflight run lock.  Verifies all 30 intake IDs: 19 reference-ready / 11
#    reference-unavailable, 47 passes, 510 pages, exactly 1 reference external
#    BibTeX invocation, 3 pinned source-owned .bbl cases, every native status
#    still not_run, and every reference artifact hash.
python3 "$HERE/run_native_pilot.py" --preflight-only --output "$CACHE"

# 2. One-time evidence-path validation: the cheapest ready case 2302.07105 was
#    run first (2 passes, 5 pages) and is counted once as part of the 19.
#    There was no second full pilot and no repeat of this case.
python3 "$HERE/run_native_pilot.py" --output "$CACHE" --timeout 120 \
  --deadline-utc 2026-11-13T23:00:00Z --ids arxiv-2302.07105

# 3. Remaining cases, serial, smallest first, largest last; 120 s per engine
#    pass, explicit -no-shell-escape, exact locked pass schedule, locked
#    external bytes installed after the associated pass and before that pass's
#    snapshot.  The runner skips the already-recorded validation case.  The
#    generated 2401.01129 .bbl is installed only after reference pass 1, never
#    before the pass-1 engine run.
python3 "$HERE/run_native_pilot.py" --output "$CACHE" --timeout 120 \
  --deadline-utc 2026-11-13T23:00:00Z

# 4. ONE cheap read-only diagnostic over the retained PDFs/logs only (no engine,
#    build, comparer or reference rerun): the 2401.02010 first target
#    content-stream instruction and the 2401.01700 first actual TeX/fatal lines.
python3 "$CACHE"/diag/read_only_diag.py > "$CACHE"/diag/read-only-diag.txt

# 5. Complete read-only per-pass auxiliary evidence for the failed 2401.01700:
#    copy the two locked reference passes' aux bytes from the immutable intake
#    and the candidate's observed post-failure pass-1 aux bytes.  No rerun and
#    no result change; aux-index.json/case.json are left untouched.
python3 "$CACHE"/diag/complete_failed_evidence.py

# 6. Final raw manifest after the diagnostic/evidence completion, self-excluded,
#    every listed entry verified.  The driver's 607-file post-run manifest is
#    superseded by this final 617-file manifest; results/run-lock are unchanged.
python3 - "$CACHE" <<'PY'
import sys
sys.path.insert(0, "/home/philip/.t3/worktrees/latex-rs/t3-0d19797f/docs/trial/corpus-stage7-native-pilot-2026-11-13")
import run_native_pilot
from pathlib import Path
print(run_native_pilot.write_raw_manifest(Path(sys.argv[1])))
PY
(cd "$CACHE" && sha256sum -c raw-sha256.txt >/dev/null)
test "$(wc -l < "$CACHE"/raw-sha256.txt)" -eq 617
test "$(python3 -c 'import json,sys; d=json.load(open("'"$CACHE"'/postflight.json")); print(d["manifest"]["passed"], d["manifest"]["files"], d["manifest"]["self_entries"])')" = "True 610 0"

# 7. Postflight reference manifest and committed-artifact checksums.
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)
cd "$ROOT"
sha256sum "$HERE"/run_native_pilot.py "$HERE"/run-lock.json \
  "$HERE"/results.json "$HERE"/commands.sh \
  "$ROOT"/docs/trial/CORPUS-STAGE7-NATIVE-PILOT-2026-11-13.md \
  > "$HERE/SHA256SUMS"
sha256sum "$HERE/SHA256SUMS"
