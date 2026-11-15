#!/bin/bash
# Reproduction commands for the 2026-11-15 current warm-compile bundle.
# Run from the evidence checkout.  The counter section temporarily applies
# evidence/diagnostic.patch and must restore the source afterwards.
set -euo pipefail
export PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
ROOT=$(git rev-parse --show-toplevel)
CACHE=${CURRENT_CACHE:-/home/philip/.cache/latex-rs-perf-current-warm-2026-11-15}
TARGET=/home/philip/.cache/latex-rs-build-tmp/perf-current-warm-2026-11-15-target
FMT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
PDFTEX=/home/philip/.TinyTeX/bin/x86_64-linux/pdftex
PDFTEX_FMT=/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C
export TMPDIR=/var/tmp CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1
mkdir -p "$CACHE"/{logs,bin,raw,verification,profile}

# 1. Ordinary release (timed binary).
CARGO_TARGET_DIR=$TARGET cargo build --release -p lrs-vm --locked --offline \
  > "$CACHE/logs/build-uninstrumented.log" 2>&1
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-release-7517ed63"

# 2. Frame-pointer/debug profile build (never timed).
RUSTFLAGS='-C force-frame-pointers=yes' CARGO_PROFILE_RELEASE_DEBUG=1 \
  CARGO_PROFILE_RELEASE_STRIP=false \
  CARGO_TARGET_DIR=$TARGET cargo build --release -p lrs-vm --locked --offline \
  > "$CACHE/logs/build-profile.log" 2>&1
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-profile-7517ed63"

# 3. Primary matched matrix (8 rows, n=7, two warmups).
LRS_VM=$CACHE/bin/lrs-vm-release-7517ed63 \
  python3 "$ROOT/docs/trial/performance-current-warm-2026-11-15/bench_current.py" \
  > "$CACHE/logs/bench-current.out" 2>&1

# 4. Untimed correctness verification.
LRS_VM=$CACHE/bin/lrs-vm-release-7517ed63 \
  python3 "$ROOT/docs/trial/performance-current-warm-2026-11-15/verify_current.py" \
  > "$CACHE/logs/verify-current.out" 2>&1

# 5. Bounded anomaly replica (clearly secondary; not part of the primary table).
CURRENT_CACHE=/var/tmp/perf-current-replica-2026-11-15 \
  BENCH_REPS=7 BENCH_WARMUPS=2 \
  LRS_VM=$CACHE/bin/lrs-vm-release-7517ed63 \
  python3 "$ROOT/docs/trial/performance-current-warm-2026-11-15/bench_current.py" \
  arxiv-2611.14493 macro-csname \
  > "$CACHE/logs/bench-replica-anomaly.out" 2>&1

# 6. SIGPROF profiles (perf_event_open is blocked by
#    kernel.perf_event_paranoid=4; no policy change).
cc -O2 -fPIC -shared \
  "$ROOT/docs/trial/profiling-2026-11-11/tools/lrsprof.c" \
  -o /var/tmp/perf-current-profile-2026-11-15/bin/lrsprof.so -ldl
# Create fresh input dirs and run, for example:
#   LRS_PROF_OUT=$d/stacks.txt LD_PRELOAD=.../lrsprof.so \
#   taskset -c 3 $CACHE/bin/lrs-vm-profile-7517ed63 \
#     -interaction=batchmode -no-shell-escape -fmt=$FMT \
#     -jobname=main -progname=pdflatex main.tex
python3 "$ROOT/docs/trial/performance-current-warm-2026-11-15/symbolize_batch.py" \
  "$CACHE/bin/lrs-vm-profile-7517ed63" \
  /var/tmp/perf-current-profile-2026-11-15/long/r*/stacks.txt \
  > "$CACHE/profile/long-symbolized.txt"

# 7. Counter binary (diagnostic only; never timed).
git apply "$ROOT/docs/trial/performance-current-warm-2026-11-15/evidence/diagnostic.patch"
CARGO_TARGET_DIR=$TARGET cargo build --release -p lrs-vm --locked --offline \
  > "$CACHE/logs/build-counter.log" 2>&1
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-counter2-7517ed63"
git checkout -- crates/lrs-vm/src
rm -f crates/lrs-vm/src/perfcount.rs

# 8. Self-excluding evidence manifest, verified from a fresh git archive.
cd "$ROOT/docs/trial/performance-current-warm-2026-11-15"
find . -type f ! -name MANIFEST.sha256 -print0 | sort -z | \
  xargs -0 sha256sum > evidence/MANIFEST.sha256
