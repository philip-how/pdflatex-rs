#!/bin/sh
# Reproduction commands for docs/trial/performance-scanner-token-buffer-2026-11-15.
# Run from this worktree; binaries, raw timed dirs and logs live in HOME caches.
set -eu
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp
REPO=${REPO:-/home/philip/.t3/worktrees/latex-rs/t3-31200005-3ad39bd7ee69d546}
CACHE=${SCANBUF_CACHE:-$HOME/.cache/latex-rs-perf-scanner-buffer-2026-11-15}
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
BASELINE=$HOME/.cache/latex-rs-perf-macro-argument-2026-11-15/bin/lrs-vm-candidate-361ce818
FMT=$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
CORPUS=$HOME/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13
DOC=$REPO/docs/trial/performance-scanner-token-buffer-2026-11-15
cd "$REPO"
mkdir -p "$CACHE/bin" "$CACHE/logs"

# 1. Final ordinary release from the exact committed source, in the reused
#    inactive canonical target, jobs=1, no incremental cache.
CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
  CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
  >"$CACHE/logs/build-final.log" 2>&1
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-candidate"
sha256sum "$CACHE/bin/lrs-vm-candidate"

# 2. Untimed counters. BOTH patches start from base 749e8c5d; the
#    candidate patch also contains the ownership optimization. Modules are
#    separate retained files, not included in either patch. Clean checkout only.
(
  test ! -e "$REPO/crates/lrs-vm/src/scancount.rs"
  restore_counter_source() {
    git -C "$REPO" checkout HEAD -- crates/lrs-vm/src
    rm -f "$REPO/crates/lrs-vm/src/scancount.rs"
  }
  trap restore_counter_source EXIT
  for variant in base candidate; do
    git -C "$REPO" checkout 749e8c5d -- crates/lrs-vm/src
    git -C "$REPO" apply "$DOC/evidence/instrumentation/$variant.patch"
    cp "$DOC/evidence/instrumentation/$variant-scancount.rs" \
       "$REPO/crates/lrs-vm/src/scancount.rs"
    CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
      CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
      >"$CACHE/logs/build-counter-$variant.log" 2>&1
    cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-counter-$variant-rebuilt"
  done
)
# Run counters on identical prepared real inputs/aux; retained outputs and
# the frozen flags are in evidence/counters/ and the report. Never time them.

# 3. Paired baseline-vs-candidate fresh processes, CPU 3, alternating order,
#    2 discarded warmups, n=7, warm converged pass-3 aux for real cases.
LRS_WORKTREE="$REPO" python3 "$DOC/bench_scanner_buffer.py" \
  >"$CACHE/logs/bench-primary.out" 2>&1
SCANBUF_TAG=repl LRS_WORKTREE="$REPO" python3 "$DOC/bench_scanner_buffer.py" \
  arxiv-2611.14493 arxiv-2401.02010 long gx macro-csname macro-ifx \
  >"$CACHE/logs/bench-repl.out" 2>&1

# 4. New differential trace fixture and focused diagnostic diffs.
LRS_VM="$CACHE/bin/lrs-vm-candidate" scripts/vm-diff.sh \
  crates/lrs-vm/tests/trace/07-edef-nested-scan-runaway.tex
# Regenerate its oracle log if needed:
# scripts/vm-oracle.sh crates/lrs-vm/tests/trace/07-edef-nested-scan-runaway.tex

# 5. Untimed byte/gate/font/CMap/aux/status verification.
LRS_WORKTREE="$REPO" python3 "$DOC/verify_scanner_buffer.py" \
  >"$CACHE/logs/verify.out" 2>&1

# 6. One full native suite at the stable final source.
CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp CARGO_INCREMENTAL=0 \
  cargo test -j1 -p lrs-vm -p lrs-kpse \
  >"$CACHE/logs/full-suite.out" 2>&1

# 7. Self-excluding evidence manifest, verified from a fresh git archive.
( cd "$DOC" && find . -type f ! -name MANIFEST.sha256 -print0 | sort -z |
  xargs -0 sha256sum > MANIFEST.sha256 && sha256sum -c MANIFEST.sha256 >/dev/null )
sha256sum "$DOC/MANIFEST.sha256"
