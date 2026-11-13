#!/bin/sh
# Stage-6 arXiv native differential pilot, 2026-11-13.  Record of the exact
# commands used for the completed bounded pilot.  The stage-6 reference-only
# intake is immutable and is never recompiled here.  The retained reviewed
# schema-33 native binary runs on the 13 reference-ready pristine sources; every
# locked pass's auxiliary bytes and suffix presence and the final PDF are
# compared with the public texbench comparer.  Raw evidence stays outside git
# under the HOME cache.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-a6f1cd3f
HERE="$ROOT/docs/trial/corpus-stage6-native-pilot-2026-11-13"
STAGE6="$ROOT/docs/trial/corpus-expansion-stage6-arxiv-2026-11-13"
REF_CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-arxiv-2026-11-13
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage6-native-pilot-2026-11-13
BINARY=/home/philip/.cache/latex-rs-build-tmp/fontattr-base-fix-target/debug/lrs-vm
FORMAT=/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt
export TMPDIR=/var/tmp

# 0. Immutable inputs: current tree equals the tested engine source and the
#    reviewed harness, retained runtime hashes, schema-33 format header, stage-6
#    artifact hashes and the complete stage-6 raw manifest (827 files, no
#    self-entry).  The Monday 2026-11-16T00:55:00Z pause was checked before the
#    run: enabled=true, boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47,
#    nextRunAt=2026-11-16T00:55:00.000Z.
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --name-only dbb4afebaa06c7d22e053d8d6b73d70504eaf83e..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
git -C "$ROOT" diff --name-only eda34a812fc63741c95572653d69d1f2911b9c8b..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
git -C "$ROOT" diff --name-only b88bcaf3071916135ff849d2189cc0bc80fa8807..HEAD -- \
  bench/texbench/texbench bench/texbench/tests
test "$(sha256sum "$BINARY" | cut -d' ' -f1)" = \
  fc0d8bba245411a11d7ef24ff9c82ff3893db351b1b18cdd6643c1815b9d98af
test "$(sha256sum "$FORMAT" | cut -d' ' -f1)" = \
  a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224
test "$(stat -c %s "$BINARY")" -eq 64309568
test "$(stat -c %s "$FORMAT")" -eq 11326528
python3 -c 'import pathlib; d=pathlib.Path("'"$FORMAT"'").read_bytes(); assert d[:8]==b"LRSFMT01" and int.from_bytes(d[8:12],"little")==33'
test "$(sha256sum "$STAGE6"/source-lock.json | cut -d' ' -f1)" = \
  d386771e4e95b0ac966a0f2a75f7a084bf9e37b2123d4f5e5e0d74198ed7c43a
test "$(sha256sum "$STAGE6"/reference-results.json | cut -d' ' -f1)" = \
  c4269de3777fcbda306341ac35591fe782be3dbc9ea80fcb8aa478e2daf531ad
test "$(sha256sum "$STAGE6"/commands.sh | cut -d' ' -f1)" = \
  893ac46b4283659dacb6a0c68ab774a8d4d1c98c2065590d72c356215b2e2395
test "$(sha256sum "$STAGE6"/reference_inventory.py | cut -d' ' -f1)" = \
  e4dab5239997f10103b98462bb198b8e8db34094f801b3c4d3f5eab5d9f4370d
test "$(sha256sum "$REF_CACHE"/logs/raw-sha256.txt | cut -d' ' -f1)" = \
  6ff26fec0ba791279dcd7af77c97fd96461b459d030916fec0ecb2449f365be3
test "$(wc -l < "$REF_CACHE"/logs/raw-sha256.txt)" -eq 827
! grep -q 'logs/raw-sha256.txt' "$REF_CACHE"/logs/raw-sha256.txt
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)

# 1. Preflight run lock.  Verifies all 30 intake IDs: 13 reference-ready / 17
#    reference-unavailable, 30 passes, 218 pages, 0 reference external-tool
#    runs, 3 pinned source-owned .bbl cases, every native status still not_run,
#    and every reference artifact hash.
python3 "$HERE/run_native_pilot.py" --preflight-only --output "$CACHE"

# 2. One-time evidence-path validation: the cheapest ready case 2301.06224 was
#    run first (2 passes, 11 pages) and is counted once as part of the 13.
#    There was no second full pilot and no repeat of this case.
python3 "$HERE/run_native_pilot.py" --output "$CACHE" --timeout 120 \
  --deadline-utc 2026-11-13T20:22:00Z --ids arxiv-2301.06224

# 3. Remaining cases, serial, smallest first, largest last; 120 s per engine
#    pass, explicit -no-shell-escape, exact locked pass schedule, external
#    installs after the associated pass and before that pass's snapshot.  The
#    runner skips the already-recorded validation case.
python3 "$HERE/run_native_pilot.py" --output "$CACHE" --timeout 120 \
  --deadline-utc 2026-11-13T20:22:00Z

# 4. One cheap read-only diagnostic over the retained PDFs only (no engine or
#    comparison rerun): the 2301.05280 first canonical target window and the
#    unchanged 500000-instruction form-budget pages for 2301.08149.
python3 "$CACHE"/diag/read_only_diag.py > "$CACHE"/diag/read-only-diag.txt

# 5. Final raw manifest, self-excluded, every listed entry verified.
python3 - "$CACHE" <<'PY'
import sys
sys.path.insert(0, "/home/philip/.t3/worktrees/latex-rs/t3-a6f1cd3f/docs/trial/corpus-stage6-native-pilot-2026-11-13")
import run_native_pilot
from pathlib import Path
print(run_native_pilot.write_raw_manifest(Path(sys.argv[1])))
PY
(cd "$CACHE" && sha256sum -c raw-sha256.txt >/dev/null)

# 6. Postflight reference manifest and committed-artifact checksums.
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)
cd "$ROOT"
sha256sum "$HERE"/run_native_pilot.py "$HERE"/run-lock.json \
  "$HERE"/results.json "$HERE"/commands.sh \
  "$ROOT"/docs/trial/CORPUS-STAGE6-NATIVE-PILOT-2026-11-13.md \
  > "$HERE/SHA256SUMS"
sha256sum "$HERE/SHA256SUMS"
