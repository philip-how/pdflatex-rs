#!/bin/sh
# Reproduction commands for docs/trial/performance-macro-argument-copy-2026-11-15.
# Run from this worktree; build output and raw evidence go to HOME caches.
set -eu
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp
REPO=${REPO:-/home/philip/.t3/worktrees/latex-rs/t3-21df698f-0578bcb44151cde6}
CACHE=${MACROARG_CACHE:-$HOME/.cache/latex-rs-perf-macro-argument-2026-11-15}
TARGET=$HOME/.cache/latex-rs-build-tmp/perf-current-warm-2026-11-15-target
BASELINE=$HOME/.cache/latex-rs-perf-current-warm-2026-11-15/bin/lrs-vm-release-7517ed63
FMT=$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
CORPUS=$HOME/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13
DOC=$REPO/docs/trial/performance-macro-argument-copy-2026-11-15
cd "$REPO"
mkdir -p "$CACHE/bin" "$CACHE/logs"

# 1. Final uninstrumented candidate release (source head 2a9aa33e), own
#    inactive target reused serially, jobs=1, no incremental cache.
CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
  CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
  >"$CACHE/logs/build-final.log" 2>&1
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-candidate-361ce818"
sha256sum "$CACHE/bin/lrs-vm-candidate-361ce818"

# 2. Untimed allocation counters.  The retained instrumented diff is relative
#    to the source base 37e6e42b (candidate + temporary perfcount).  Restore
#    the base source files, apply it, build, run once per workload, then
#    restore the committed candidate source exactly.
git -C "$REPO" checkout 37e6e42b -- crates/lrs-vm/src
git -C "$REPO" apply "$DOC/evidence/diagnostic/counter-instrumentation.diff"
cp "$DOC/evidence/diagnostic/perfcount.rs" "$REPO/crates/lrs-vm/src/perfcount.rs"
cp "$DOC/evidence/diagnostic/counter-instrumentation.diff" "$CACHE/logs/counter-instrumentation.diff"
CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 \
  CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
  >"$CACHE/logs/build-counter.log" 2>&1
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-counter-9255e7be"
LRS_WORKTREE="$REPO" python3 "$DOC/count_arguments.py" \
  >"$CACHE/logs/counters.out" 2>&1
git -C "$REPO" checkout HEAD -- crates/lrs-vm/src
rm -f "$REPO/crates/lrs-vm/src/perfcount.rs"

# 3. Paired baseline-vs-candidate fresh processes, CPU 3, alternating order,
#    2 discarded warmups, n=7, warm converged pass-3 aux for real cases.
LRS_WORKTREE="$REPO" LRS_BASELINE="$BASELINE" \
  LRS_CANDIDATE="$CACHE/bin/lrs-vm-candidate-361ce818" LRS_FMT="$FMT" \
  CORPUS_SNAPSHOT="$CORPUS" \
  python3 "$DOC/bench_macro_argument.py" \
  >"$CACHE/logs/bench-paired.out" 2>&1

# 4. Key-row replication (real cases, long, gx, csname) and a clean ifx-only
#    replication after the primary control's clock shift.
MACROARG_TAG=repl LRS_WORKTREE="$REPO" LRS_BASELINE="$BASELINE" \
  LRS_CANDIDATE="$CACHE/bin/lrs-vm-candidate-361ce818" LRS_FMT="$FMT" \
  CORPUS_SNAPSHOT="$CORPUS" \
  python3 "$DOC/bench_macro_argument.py" \
  arxiv-2611.14493 arxiv-2401.02010 long gx macro-csname \
  >"$CACHE/logs/bench-paired-repl.out" 2>&1
MACROARG_TAG=ifxrepl LRS_WORKTREE="$REPO" LRS_BASELINE="$BASELINE" \
  LRS_CANDIDATE="$CACHE/bin/lrs-vm-candidate-361ce818" LRS_FMT="$FMT" \
  CORPUS_SNAPSHOT="$CORPUS" \
  python3 "$DOC/bench_macro_argument.py" macro-ifx \
  >"$CACHE/logs/bench-ifx-repl.out" 2>&1

# 5. Untimed byte/gate/font/CMap/aux/status verification.
LRS_WORKTREE="$REPO" LRS_BASELINE="$BASELINE" \
  LRS_CANDIDATE="$CACHE/bin/lrs-vm-candidate-361ce818" LRS_FMT="$FMT" \
  PDFTEX="$HOME/.TinyTeX/bin/x86_64-linux/pdftex" \
  PDFTEX_FMT="$HOME/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt" \
  CORPUS_SNAPSHOT="$CORPUS" \
  python3 "$DOC/verify_macro_argument.py" \
  >"$CACHE/logs/verify-macro-argument.out" 2>&1

# 6. One full suite at the stable final source (reuse the inactive finished
#    test target serially).
CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target \
  TMPDIR=/var/tmp CARGO_INCREMENTAL=0 \
  cargo test -j1 -p lrs-vm -p lrs-kpse >"$CACHE/logs/full-suite.log" 2>&1

# 7. Self-excluding evidence manifest.
( cd "$DOC" && find . -type f ! -name MANIFEST.sha256 -print0 | sort -z |
  xargs -0 sha256sum > MANIFEST.sha256 && sha256sum -c MANIFEST.sha256 >/dev/null )
sha256sum "$DOC/MANIFEST.sha256"
