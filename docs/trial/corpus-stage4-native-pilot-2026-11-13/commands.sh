#!/bin/sh
# Stage-4 arXiv native differential pilot, 2026-11-13.  The reference-only
# intake is immutable; this script verifies it, runs the retained reviewed
# schema-33 native binary on the 16 reference-ready pristine sources, and
# compares every pass's auxiliary bytes and suffix presence and the final PDFs
# with public texbench APIs.  Raw candidate evidence stays outside git under
# HOME cache.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-3e87e7cd
HERE="$ROOT/docs/trial/corpus-stage4-native-pilot-2026-11-13"
STAGE4="$ROOT/docs/trial/corpus-expansion-stage4-arxiv-2026-11-13"
REF_CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage4-arxiv-2026-11-13
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage4-native-pilot-2026-11-13
BINARY=/home/philip/.t3/worktrees/latex-rs/t3-2ccfddca/target/debug/lrs-vm
FORMAT=/home/philip/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt
export TMPDIR=/var/tmp

# 0. Immutable inputs: current tree equals the tested engine source, retained
#    runtime hashes, schema-33 format header, stage-4 artifact hashes and the
#    complete stage-4 raw manifest (790 files, no self-entry).
git -C "$ROOT" rev-parse HEAD
git -C "$ROOT" diff --name-only e45894c133e1237730de896cd07458b74ff70a12..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
git -C "$ROOT" diff --name-only 82a9c91108e5de99905cf37145ff3dee31d0cd39..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
git -C "$ROOT" diff --name-only 1842d5e1cd667c77db3758519755933b3e9b973b..HEAD -- \
  crates/lrs-vm/src crates/lrs-kpse/src vendor Cargo.toml Cargo.lock
test "$(sha256sum "$BINARY" | cut -d' ' -f1)" = \
  5fc6f50623c83b6a7fe3966fbfd1eaa62373d6f179219f97daffb479797bedd4
test "$(sha256sum "$FORMAT" | cut -d' ' -f1)" = \
  c68b939ef723ece33dff1c283a2596311de646b27d5e2f9ed03262892e7d2c96
test "$(stat -c %s "$BINARY")" -eq 63819208
test "$(stat -c %s "$FORMAT")" -eq 11326404
python3 -c 'import pathlib; d=pathlib.Path("'"$FORMAT"'").read_bytes(); assert d[:8]==b"LRSFMT01" and int.from_bytes(d[8:12],"little")==33'
sha256sum "$STAGE4"/source-lock.json "$STAGE4"/reference-results.json \
  "$STAGE4"/commands.sh "$STAGE4"/reference_inventory.py "$REF_CACHE"/logs/raw-sha256.txt
test "$(wc -l < "$REF_CACHE"/logs/raw-sha256.txt)" -eq 790
! grep -q 'logs/raw-sha256.txt' "$REF_CACHE"/logs/raw-sha256.txt
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)

# 1. Preflight run lock.  Verifies all 20 pinned IDs are new/deduplicated,
#    16 ready / 3 unavailable / 1 XeLaTeX-excluded, 45 passes, 352 pages,
#    7 reference BibTeX runs, 2 legitimate upstream source .bbl cases, every
#    native status still not_run, and every reference artifact hash.
python3 "$HERE/run_native_pilot.py" --preflight-only --output "$CACHE"

# 2. Native differential pilot.  The cheapest 2-pass ready case 14421 runs
#    first as a one-time validation and is counted in all totals.  Remaining
#    cases run serially, smallest first, largest last; 120 s per engine pass,
#    explicit no-shell-escape, locked reference pass schedule and external
#    output installation timing.  The deadline starts no new case after the
#    bounded pilot window; already-started cases finish.
python3 "$HERE/run_native_pilot.py" --output "$CACHE" --timeout 120 \
  --deadline-utc 2026-11-13T14:44:00Z \
  --ids arxiv-2611.14421 arxiv-2611.14443 arxiv-2611.14241 arxiv-2611.14481 \
        arxiv-2611.13464 arxiv-2611.14073 arxiv-2611.14198 arxiv-2611.14290 \
        arxiv-2611.14316 arxiv-2611.13754 arxiv-2611.13962 arxiv-2611.14162 \
        arxiv-2611.13657 arxiv-2611.13492 arxiv-2611.14167 arxiv-2611.14463 \
  | tee "$CACHE/run.log"

# 3. Postflight: reference raw manifest again, candidate evidence manifest
#    excluding itself, and committed-artifact checksums.
(cd "$REF_CACHE" && sha256sum -c logs/raw-sha256.txt >/dev/null)
cd "$CACHE"
find cases engine.json source-runtime.json run-lock.json preflight.json \
  postflight.json progress.json results.json verification.txt run.log \
  -type f ! -name raw-sha256.txt -print0 | sort -z | xargs -0 sha256sum > raw-sha256.txt
sha256sum raw-sha256.txt
cd "$ROOT"
sha256sum "$HERE"/run_native_pilot.py "$HERE"/run-lock.json \
  "$HERE"/results.json "$HERE"/commands.sh \
  "$ROOT"/docs/trial/CORPUS-STAGE4-NATIVE-PILOT-2026-11-13.md \
  > "$HERE/SHA256SUMS"
sha256sum "$HERE/SHA256SUMS"
