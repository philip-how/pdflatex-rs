#!/usr/bin/env bash
# Reproduce the 2026-11-11 long-document profile evidence.
# Run from the repository root.  Uses a private cargo target dir so the
# retained benchmark binary is not overwritten.  Warm filesystem cache only.
set -euo pipefail

export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
WORKTREE="$(pwd)"
FIXTURE="$WORKTREE/docs/trial/benchmark-2026-11-11/fixtures/long.tex"
FORMAT="${LRS_FMT:-/tmp/lrs-vm-latex-fmt.8znikW/ours/pdflatex.lfmt}"
SCRATCH="${LRS_PROFILE_SCRATCH:-$HOME/.cache/lrs-prof-repro}"
BENCH_BIN="$SCRATCH/bench-target/release/lrs-vm"
PROFILE_BIN="$SCRATCH/profile-target/release/lrs-vm"

mkdir -p "$SCRATCH"

# Uninstrumented release binary, identical build flags to the report.
CARGO_TARGET_DIR="$SCRATCH/bench-target" cargo build --release -p lrs-vm -j 1 \
    >"$SCRATCH/build-bench.log" 2>&1
sha256sum "$BENCH_BIN"

# Profile-only build: same optimiser, symbols and frame pointers.
CARGO_TARGET_DIR="$SCRATCH/profile-target" \
CARGO_PROFILE_RELEASE_DEBUG=1 CARGO_PROFILE_RELEASE_STRIP=false \
RUSTFLAGS='-C force-frame-pointers=yes' \
    cargo build --release -p lrs-vm -j 1 >"$SCRATCH/build-profile.log" 2>&1

# Baseline timings (long case only; writes raw/ under the scratch bench root).
mkdir -p "$SCRATCH/bench"
ln -sfn "$WORKTREE/docs/trial/benchmark-2026-11-11/fixtures" \
    "$SCRATCH/bench/fixtures"
BENCH_ROOT="$SCRATCH/bench" \
LRS_WORKTREE="$WORKTREE" LRS_VM="$BENCH_BIN" LRS_FMT="$FORMAT" \
    python3 docs/trial/benchmark-2026-11-11/bench.py long

# Profile sampling; three fresh processes, extra fixture copy per run.
gcc -O2 -shared -fPIC -o "$SCRATCH/liblrsprof.so" \
    docs/trial/profiling-2026-11-11/tools/lrsprof.c -ldl
mkdir -p "$SCRATCH/run-profile"
for i in 1 2 3; do
    d="$SCRATCH/run-profile/run$i"
    rm -rf "$d"; mkdir -p "$d"
    cp "$FIXTURE" "$d/long.tex"
    ( cd "$d" && \
      LRS_PROF_OUT="$d/stacks.txt" \
      LD_PRELOAD="$SCRATCH/liblrsprof.so" \
      taskset -c 3 "$PROFILE_BIN" -interaction=batchmode -fmt="$FORMAT" \
        -jobname=long -progname=pdflatex long.tex >/dev/null 2>&1 )
done
python3 docs/trial/profiling-2026-11-11/tools/symbolize.py \
    "$PROFILE_BIN" "$SCRATCH"/run-profile/run*/stacks.txt \
    >"$SCRATCH/profile-leaves.txt"
echo "profile summary: $SCRATCH/profile-leaves.txt"
