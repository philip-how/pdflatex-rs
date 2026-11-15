#!/bin/sh
# Reproduction for docs/trial/node-access-clone-research-2026-11-15.
# Research-only: the counter and prototype builds are diagnostic, never timed.
# Run from the checkout at base 83ccc029 (source 7ecb5bf6).
set -eu
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 \
       TZ=UTC LC_ALL=C LANG=C
REPO=${REPO:-/home/philip/.t3/worktrees/latex-rs/t3-0fb3a12e-ecf33b8ab47e7bea}
CACHE=$HOME/.cache/latex-rs-node-access-clone-2026-11-15
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
DOC=$REPO/docs/trial/node-access-clone-research-2026-11-15
FMT=$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
CAND=$HOME/.cache/latex-rs-perf-assignment-scan-2026-11-15/bin/lrs-vm-candidate
cd "$REPO"

# 0. Pins, clean source, no simultaneous writer in the reused target.
test "$(git rev-parse HEAD)" = 83ccc02996a906f18266c19757aed6c9ad3e6035
git diff --quiet HEAD -- crates/lrs-vm/src
test "$(sha256sum "$CAND" | cut -d' ' -f1)" = \
  013df976913737fd3a722fd2d20b27e151d59e8ce1b3d367f5be7ae7c1525d9a
test "$(sha256sum "$FMT" | cut -d' ' -f1)" = \
  a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea
pgrep -af 'cargo|rustc|lrs-vm|pdftex' || true

# 1. Untimed counter build and three-case run.
git apply "$DOC/completeinstrumentation/nodecount.patch"
CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
  --target-dir "$TARGET" >"$CACHE/logs/build-counter.log" 2>&1
mkdir -p "$CACHE/bin"
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-nodecount"
sha256sum "$CACHE/bin/lrs-vm-nodecount"   # a796be5e...
python3 "$DOC/completeinstrumentation/run_counter.py"

# 2. Untimed source-faithful prototype: flush clone removal only.
git checkout -- crates/lrs-vm/src
git apply "$DOC/completeinstrumentation/flush-prototype.patch"
CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
  --target-dir "$TARGET" >"$CACHE/logs/build-prototype.log" 2>&1
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-flush-prototype"
sha256sum "$CACHE/bin/lrs-vm-flush-prototype" # a582c518...
python3 "$DOC/completeinstrumentation/run_prototype.py"

# 3. Focused trace checks with the prototype (not a full suite).
export LRS_VM="$CACHE/bin/lrs-vm-flush-prototype"
for t in 05-grouping-basic 05-grouping-afterassignment \
         09-io-whatsits-showbox 09-io-whatsits-showlists \
         11-boxes-copy-box 11-boxes-leaders-copy-unbox \
         11-boxes-leaders-nested 11-boxes-leaders-adjust \
         11-boxes-leaders-math 11-boxes-margin-kern-unbox \
         11-boxes-margin-kern-level2 11-boxes-vsplit \
         13-math-accent 13-math-box; do
  scripts/vm-diff.sh "crates/lrs-vm/tests/trace/$t.tex"
done

# 4. Restore source and prove the patches apply to a fresh archive.
git checkout -- crates/lrs-vm/src
git diff --quiet HEAD -- crates/lrs-vm/src
T=$(mktemp -d /var/tmp/node-access-patch-check.XXXXXX)
git archive HEAD crates/lrs-vm/src | tar -x -C "$T"
(cd "$T" && \
  git apply --check "$DOC/completeinstrumentation/nodecount.patch" && \
  git apply --check "$DOC/completeinstrumentation/flush-prototype.patch")
rm -rf "$T"

# 5. Self-excluding manifest, verified from a fresh git archive.
(cd "$DOC" && find . -type f ! -name MANIFEST.sha256 -print0 | sort -z | \
  xargs -0 sha256sum > MANIFEST.sha256 && sha256sum -c MANIFEST.sha256 >/dev/null)
sha256sum "$DOC/MANIFEST.sha256"
