#!/bin/sh
# Reproduction commands for docs/trial/performance-macro-back-input-2026-11-14.
# Run from this worktree.  Build outputs and raw evidence go to HOME caches.
set -eu
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp
REPO=${REPO:-/home/philip/.t3/worktrees/latex-rs/t3-056d6911-27e3dd4fddb51d78}
CACHE=${MACRO_CACHE:-$HOME/.cache/latex-rs-perf-macro-2026-11-14}
TARGET=$HOME/.cache/latex-rs-build-tmp/perf-macro-2026-11-14-target
BASELINE=$HOME/.cache/latex-rs-build-tmp/perf-fontfor-candidate-2026-11-14-target/release/lrs-vm
FMT=$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
CORPUS=$HOME/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13
cd "$REPO"
mkdir -p "$CACHE/logs"

# 1. Candidate release: uninstrumented, own isolated target, jobs=1.
CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
  CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
  >"$CACHE/logs/build-candidate.log" 2>&1

# 2. Paired baseline-vs-candidate fresh processes, CPU 3, alternating order,
#    2 discarded warmups, n=9 fixed / n=7 real, warm-aux one-pass real cases.
MACRO_CACHE="$CACHE" LRS_WORKTREE="$REPO" LRS_BASELINE="$BASELINE" \
  LRS_CANDIDATE="$TARGET/release/lrs-vm" LRS_FMT="$FMT" \
  CORPUS_SNAPSHOT="$CORPUS" \
  python3 docs/trial/performance-macro-back-input-2026-11-14/bench_paired.py \
  >"$CACHE/logs/bench-paired.out" 2>&1

# 3. Optional key-row replication (writes raw-paired-repl.json).
MACRO_TAG=repl MACRO_CACHE="$CACHE" LRS_WORKTREE="$REPO" \
  LRS_BASELINE="$BASELINE" LRS_CANDIDATE="$TARGET/release/lrs-vm" \
  LRS_FMT="$FMT" CORPUS_SNAPSHOT="$CORPUS" \
  python3 docs/trial/performance-macro-back-input-2026-11-14/bench_paired.py \
  macro-csname macro-ifx arxiv-2611.14493 \
  >"$CACHE/logs/bench-paired-repl.out" 2>&1

# 4. Untimed correctness: byte equality to baseline/retained candidates,
#    strict pdf-verify against fresh pinned pdfTeX and locked references,
#    fonts/CMap/aux/status probe.
MACRO_CACHE="$CACHE" LRS_WORKTREE="$REPO" LRS_BASELINE="$BASELINE" \
  LRS_CANDIDATE="$TARGET/release/lrs-vm" LRS_FMT="$FMT" \
  PDFTEX="$HOME/.TinyTeX/bin/x86_64-linux/pdftex" \
  PDFTEX_FMT="$HOME/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt" \
  CORPUS_SNAPSHOT="$CORPUS" \
  python3 docs/trial/performance-macro-back-input-2026-11-14/verify_candidate.py \
  >"$CACHE/logs/verify-candidate.out" 2>&1

# 5. Full suite once at the final source head (TMPDIR=/var/tmp).
cargo test -j1 -p lrs-vm -p lrs-kpse >"$CACHE/logs/full-suite.log" 2>&1

# 6. Self-excluding raw manifest.
( cd "$CACHE" && find . -type f ! -name raw-sha256.txt -print0 | sort -z |
  xargs -0 sha256sum > raw-sha256.txt && sha256sum -c raw-sha256.txt >/dev/null )
sha256sum "$CACHE/raw-sha256.txt"
