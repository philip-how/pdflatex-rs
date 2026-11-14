#!/usr/bin/env bash
# Reproduce the bounded V7 fresh-process restart diagnosis.
#
# Preconditions: clean trial source at the recorded commit, the retained
# baseline libtest binary and retained schema-33 format unchanged.  Applies
# the scratch cfg(test) diagnostic patch, builds one release libtest binary in
# a separate target, runs the phase/wall driver, then reverses the patch.
# Measurement output goes to /var/tmp by default so the committed evidence is
# not overwritten; set V7_RESTART_OUT to compare a fresh run.
set -euo pipefail

HERE=$(cd "$(dirname "$0")" && pwd)
REPO=${V7_RESTART_REPO:-/home/philip/.t3/worktrees/latex-rs/t3-87ad77db-22a5fe039ffdffad}
EVID="$REPO/docs/trial/performance-v7-restart-diagnosis-2026-11-14"
CACHE=${V7_RESTART_CACHE:-/home/philip/.cache/latex-rs-v7-restart-2026-11-14}
OUT=${V7_RESTART_OUT:-/var/tmp/v7-restart-raw-diagnostic.json}
TARGET=/var/tmp/v7-restart-diag-target
DIAG="$TARGET/release/deps/lrs_vm-2e9ad020dd81c7a8"
BASE=/var/tmp/v7-suffix-measure-target/release/deps/lrs_vm-2e9ad020dd81c7a8
FMT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt

test "$(git -C "$REPO" rev-parse HEAD)" = a5413bab8af63663055f503d472789ab8038837d
test -z "$(git -C "$REPO" status --porcelain -- crates/lrs-vm/src)"
test "$(sha256sum "$BASE" | cut -d' ' -f1)" = \
  99f41e3e1c678056a1c945e50538952e5a2922fe62ed07bc303ff54254f4d395
test "$(sha256sum "$FMT" | cut -d' ' -f1)" = \
  a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea

export PATH=/home/philip/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 TMPDIR=/var/tmp
trap 'git -C "$REPO" apply -R "$EVID/diagnostic-source.patch" 2>/dev/null || true' EXIT

git -C "$REPO" apply "$EVID/diagnostic-source.patch"
( cd "$REPO" && CARGO_TARGET_DIR="$TARGET" \
  cargo test -p lrs-vm --lib --release --no-run --locked --offline )
test "$(sha256sum "$DIAG" | cut -d' ' -f1)" = \
  6744d90561403d45b5e630c57377261a9287f9431fd4844072ed8e4d3835b745

V7_RESTART_REPO="$REPO" V7_RESTART_CACHE="$CACHE" V7_RESTART_OUT="$OUT" \
  V7_DIAG_BIN="$DIAG" V7_BASE_BIN="$BASE" \
  python3 "$EVID/diagnose_v7_restart.py"

echo "wrote $OUT; source patch reversed"
