#!/bin/sh
# Stage-5 arXiv native differential pilot, 2026-11-13.  The stage-5
# reference-only intake is immutable.  This script verifies it, runs the
# retained reviewed schema-33 native binary on the 11 reference-ready pristine
# sources, and compares every pass's auxiliary bytes and suffix presence and the
# final PDFs with public texbench APIs.  Raw candidate evidence stays outside
# git under the HOME cache.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-8ef92f96
HERE="$ROOT/docs/trial/corpus-stage5-native-pilot-2026-11-13"
STAGE5="$ROOT/docs/trial/corpus-expansion-stage5-arxiv-2026-11-13"
REF_CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-native-pilot-2026-11-13
BINARY=/home/philip/.t3/worktrees/latex-rs/t3-c82afa97/target/debug/lrs-vm
FORMAT=/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt
export TMPDIR=/var/tmp

# 0. Immutable inputs: current tree equals the tested engine source, retained
#    runtime hashes, schema-33 format header, stage-5 artifact hashes and the
#    complete stage-5 raw manifest (1576 files, no self-entry).
#    The Monday 2026-11-16T00:55:00Z pause was checked through the T3 tool:
#    enabled=true, boundThreadId=c5ec5f34-3310-45d2-a5f1-ab3c9e8e6a47.
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --name-only 8aff6133eb5186dfda5a076e78a3fd5fdb409ea1..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
git -C "$ROOT" diff --name-only 4ed967997d80a23fb87e2d0b69c68b219910e581..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
test "$(sha256sum "$BINARY" | cut -d' ' -f1)" = \
  252ce05c60fc3282d89b688229bf8a39befb39de2868baf59f9993ad7affab18
test "$(sha256sum "$FORMAT" | cut -d' ' -f1)" = \
  c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96
test "$(stat -c %s "$BINARY")" -eq 63820968
test "$(stat -c %s "$FORMAT")" -eq 11326404
python3 -c 'import pathlib; d=pathlib.Path("'"$FORMAT"'").read_bytes(); assert d[:8]==b"LRSFMT01" and int.from_bytes(d[8:12],"little")==33'
sha256sum "$STAGE5"/source-lock.json "$STAGE5"/reference-results.json \
  "$STAGE5"/commands.sh "$STAGE5"/reference_inventory.py "$REF_CACHE"/logs/raw-sha256.txt
test "$(wc -l < "$REF_CACHE"/logs/raw-sha256.txt)" -eq 1576
! grep -q 'logs/raw-sha256.txt' "$REF_CACHE"/logs/raw-sha256.txt
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)

# 1. Preflight run lock.  Verifies all 20 pinned IDs are new/deduplicated,
#    11 ready / 7 unavailable / 2 XeLaTeX-excluded, 33 passes, 302 pages,
#    5 reference BibTeX runs, 4 legitimate upstream source .bbl cases, every
#    native status still not_run, and every reference artifact hash.
python3 "$HERE/run_native_pilot.py" --preflight-only --output "$CACHE"

# 2. One-time evidence-path validation: the first ready case actually run was
#    arxiv-2611.13433 (4 passes), counted in all totals.  It is not a separate
#    batch and there was no full pilot repeat.
python3 "$HERE/run_native_pilot.py" --output "$CACHE" --timeout 120 \
  --deadline-utc 2026-11-13T15:53:00Z --ids arxiv-2611.13433

# 3. Native differential pilot.  Remaining cases run serially, smallest first,
#    largest last; 120 s per engine pass, explicit no-shell-escape, locked
#    reference pass schedule and external-output installation timing.  The
#    deadline starts no new case after the bounded pilot window; already-started
#    cases finish.  The runner skips the already-recorded 13433 case.
python3 "$HERE/run_native_pilot.py" --output "$CACHE" --timeout 120 \
  --deadline-utc 2026-11-13T15:50:00Z

# 4. Postflight: reference raw manifest again, candidate evidence manifest
#    excluding itself (996 entries), and committed-artifact checksums.
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)
cd "$CACHE"
find . -type f ! -name raw-sha256.txt -printf '%P\0' | sort -z | xargs -0 \
  sha256sum > raw-sha256.txt
test "$(wc -l < raw-sha256.txt)" -eq 996
! grep -q 'raw-sha256.txt' raw-sha256.txt
sha256sum -c raw-sha256.txt >/dev/null
sha256sum raw-sha256.txt
cd "$ROOT"
sha256sum "$HERE"/run_native_pilot.py "$HERE"/run-lock.json \
  "$HERE"/results.json "$HERE"/commands.sh \
  "$ROOT"/docs/trial/CORPUS-STAGE5-NATIVE-PILOT-2026-11-13.md \
  > "$HERE/SHA256SUMS"
sha256sum "$HERE/SHA256SUMS"
