#!/bin/sh
# Reproduction commands for docs/trial/PERFORMANCE-BASELINE-2026-11-14.md.
# Raw output is deliberately outside git; this script only writes under the
# HOME cache.  Run from the repository root.
set -eu
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export HOME=/home/philip TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800
REPO=${REPO:-/home/philip/.t3/worktrees/latex-rs/t3-381111f5}
CACHE=${BASELINE_CACHE:-$HOME/.cache/latex-rs-perf-baseline-2026-11-14}
TARGET=$HOME/.cache/latex-rs-build-tmp/perf-baseline-2026-11-14-target
PROFILE_TARGET=$HOME/.cache/latex-rs-build-tmp/perf-baseline-2026-11-14-profile-target
FMT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
PDFTEX=/home/philip/.TinyTeX/bin/x86_64-linux/pdftex
PDFTEX_FMT=/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt
CORPUS=/home/philip/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13
cd "$REPO"
mkdir -p "$CACHE/logs"

# 1. One uninstrumented release build (jobs=1, isolated target).
CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
  cargo build --release -p lrs-vm -j 1 >"$CACHE/logs/build.log" 2>&1

# 2. Six fixed workloads: paired fresh processes, alternating order, CPU 3,
#    2-3 discarded warmups, n=7-15.  Writes raw JSON/CSV and fresh run dirs.
LRS_WORKTREE="$REPO" LRS_VM="$TARGET/release/lrs-vm" LRS_FMT="$FMT" \
  PDFTEX="$PDFTEX" PDFTEX_FMT="$PDFTEX_FMT" \
  python3 docs/trial/performance-baseline-2026-11-14/bench_baseline.py

# 3. Gates outside the timed samples: strict PDF gate on every page,
#    text/fonts/CMap, aux equality, two-pass gx, feature-status probe.
LRS_WORKTREE="$REPO" LRS_VM="$TARGET/release/lrs-vm" LRS_FMT="$FMT" \
  python3 docs/trial/performance-baseline-2026-11-14/verify_baseline.py

# 4. Two locked real cases: warm-aux one-pass only (same converged pass-3
#    aux from the immutable 108-case snapshot for both engines).
CORPUS_SNAPSHOT="$CORPUS" LRS_WORKTREE="$REPO" \
  LRS_VM="$TARGET/release/lrs-vm" LRS_FMT="$FMT" \
  python3 docs/trial/performance-baseline-2026-11-14/bench_real_cases.py
CORPUS_SNAPSHOT="$CORPUS" LRS_WORKTREE="$REPO" \
  python3 docs/trial/performance-baseline-2026-11-14/verify_real_cases.py

# 5. Optional separate profile build (never used for timed numbers).
CARGO_TARGET_DIR="$PROFILE_TARGET" TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
CARGO_PROFILE_RELEASE_DEBUG=1 CARGO_PROFILE_RELEASE_STRIP=false \
RUSTFLAGS='-C force-frame-pointers=yes' \
  cargo build --release -p lrs-vm -j 1 >"$CACHE/logs/build-profile.log" 2>&1
TMPDIR=/var/tmp gcc -O2 -shared -fPIC -o "$CACHE/liblrsprof.so" \
  docs/trial/profiling-2026-11-11/tools/lrsprof.c -ldl
rm -rf "$CACHE/profile"; mkdir -p "$CACHE/profile"
for i in 1 2 3; do
  d="$CACHE/profile/run$i"; mkdir -p "$d"
  cp docs/trial/benchmark-2026-11-11/fixtures/long.tex "$d/"
  ( cd "$d" && SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC \
      LC_ALL=C TMPDIR=/var/tmp LRS_PROF_OUT="$d/stacks.txt" \
      LD_PRELOAD="$CACHE/liblrsprof.so" taskset -c 3 \
      "$PROFILE_TARGET/release/lrs-vm" -interaction=batchmode \
      -no-shell-escape -fmt="$FMT" -jobname=long -progname=pdflatex long.tex \
      >stdout.txt 2>stderr.txt )
done
python3 docs/trial/profiling-2026-11-11/tools/symbolize.py \
  "$PROFILE_TARGET/release/lrs-vm" "$CACHE"/profile/run*/stacks.txt \
  >"$CACHE/profile/profile-leaves.txt"

# 6. Self-excluding raw evidence manifest.
( cd "$CACHE" && find . -type f ! -name raw-sha256.txt -print0 | sort -z |
  xargs -0 sha256sum > raw-sha256.txt && sha256sum -c raw-sha256.txt >/dev/null )
sha256sum "$CACHE/raw-sha256.txt"
