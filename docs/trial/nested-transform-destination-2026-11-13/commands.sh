#!/bin/sh
# Reduced probes and the locked 14505 baseline for the nested-destination
# investigation.  All raw output goes outside git under the HOME cache.
#
# This script does NOT edit the pristine stage-5 tree.  It copies the case
# source into the raw cache, starts without any .aux/.out/reference seed, and
# keeps the source-owned main.bbl (37797 B) as the legitimate pre-pass input.
set -eu

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-86debfb0
HERE="$ROOT/docs/trial/nested-transform-destination-2026-11-13"
REF_CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-arxiv-2026-11-13
CACHE=/home/philip/.cache/latex-rs-build-tmp/nested-transform-destination-2026-11-13
SOURCE="$REF_CACHE/sources/arxiv-2611.14505"
REFERENCE_PDF="$REF_CACHE/reference-work/arxiv-2611.14505/work/main.pdf"
BINARY=/home/philip/.cache/latex-rs-build-tmp/fontattr-base-fix-target/debug/lrs-vm
FORMAT=/home/philip/.cache/latex-rs-build-tmp/pdf-font-attributes-2026-11-13/pdflatex.lfmt
ORACLE="$HOME/.TinyTeX/bin/x86_64-linux/pdflatex"
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C TMPDIR=/var/tmp
mkdir -p "$CACHE"

test "$(sha256sum "$BINARY" | cut -d' ' -f1)" = \
  fc0d8bba245411a11d7ef24ff9c82ff3893db351b1b18cdd6643c1815b9d98af
test "$(sha256sum "$FORMAT" | cut -d' ' -f1)" = \
  a14707ec3fdda05f8bc4134374b36f204b33a7ab6c329d6888e3823aafb0c224
test "$(sha256sum "$REFERENCE_PDF" | cut -d' ' -f1)" = \
  db8cdaf87143f7dd6cbe70d5f61ca885226d9b49c222d9a2bc510f81895697a3

# 1. Reduced paired sources.  Oracle and native each compile once in an empty
#    directory; the first-pass PDF is read (rotating's page reference needs a
#    second pass and would change the allocation history under test).
for case in plain-rotatebox-1pt plain-rotatebox-hyperref sideways-min \
            sideways-adjustbox sideways-twin-fitr; do
  work="$CACHE/reduced/$case"
  rm -rf "$work"
  mkdir -p "$work/ref" "$work/cand"
  cp "$HERE/$case.tex" "$work/t.tex"
  (cd "$work/ref" && "$ORACLE" -interaction=nonstopmode ../t.tex >pass1.log 2>&1 || true)
  (cd "$work/cand" && "$BINARY" -fmt="$FORMAT" -no-shell-escape \
      -interaction=nonstopmode ../t.tex >pass1.log 2>&1 || true)
  echo "== $case"
  python3 "$HERE/probe_dest_matrix.py" "$work/ref/t.pdf" "$work/cand/t.pdf" \
    "$work/ref/t.aux" "$work/cand/t.aux"
done

# 2. Locked 14505 baseline on the current reviewed 548 runtime and genuine
#    schema-33 format.  Pristine source-only start (no .aux/.out/PDF seed);
#    source-owned main.bbl is present from the start.  Three serial passes;
#    all eleven auxiliary suffixes are snapshotted after each pass.
paper="$CACHE/paper-baseline"
rm -rf "$paper"
mkdir -p "$paper"
cp -a "$SOURCE/." "$paper/"
test ! -e "$paper/main.aux"
test ! -e "$paper/main.out"
test ! -e "$paper/main.pdf"
test "$(stat -c %s "$paper/main.bbl")" -eq 37797
for pass in 1 2 3; do
  (cd "$paper" && "$BINARY" -fmt="$FORMAT" -no-shell-escape \
      -interaction=nonstopmode main.tex > "engine-pass-$pass.txt" 2>&1)
  snap="$paper/aux-pass-$pass"
  mkdir -p "$snap"
  for suffix in .aux .bbl .bcf .idx .ind .lof .lot .nav .out .snm .toc; do
    if [ -e "$paper/main$suffix" ]; then
      printf '%s present %s %s\n' "$suffix" \
        "$(stat -c %s "$paper/main$suffix")" \
        "$(sha256sum "$paper/main$suffix" | cut -d' ' -f1)" >> "$snap/sidecars.txt"
      cp "$paper/main$suffix" "$snap/main$suffix"
    else
      printf '%s absent\n' "$suffix" >> "$snap/sidecars.txt"
    fi
  done
  cp "$paper/main.pdf" "$snap/main.pdf"
  sha256sum "$paper/main.pdf" >> "$paper/pdf-per-pass.txt"
done
echo "== paper-baseline"
cat "$paper/pdf-per-pass.txt"
cat "$paper/aux-pass-1/sidecars.txt" "$paper/aux-pass-2/sidecars.txt"
python3 "$HERE/probe_dest_matrix.py" "$REFERENCE_PDF" "$paper/main.pdf"
python3 - "$HERE" <<'PY'
import json, sys
case = json.load(open(
    "/home/philip/.cache/latex-rs-build-tmp/corpus-stage5-native-pilot-2026-11-13/"
    "cases/arxiv-2611.14505/case.json"))
print("reference aux snapshots:")
for snap in case["reference_aux_snapshots"]:
    print(" ", snap["pass"], snap["sha256"], snap["presence"])
PY

# 3. Self-excluded raw manifest (outside git).
cd "$CACHE"
find . -type f ! -name raw-sha256.txt -printf '%P\0' | sort -z | \
  xargs -0 sha256sum > raw-sha256.txt
! grep -q 'raw-sha256.txt' raw-sha256.txt
sha256sum -c raw-sha256.txt >/dev/null
sha256sum raw-sha256.txt
