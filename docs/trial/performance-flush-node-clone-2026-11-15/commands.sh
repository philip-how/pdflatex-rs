#!/bin/sh
# Reproduction for docs/trial/performance-flush-node-clone-2026-11-15.
# Future reproduction from a clean isolated checkout at source/test commit 8efa96c0 or its
# docs-only descendant.  Binaries and run directories live in the HOME cache;
# the canonical target is reused, never duplicated.
set -eu
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 \
       TZ=UTC LC_ALL=C LANG=C
REPO=${REPO:-/home/philip/.t3/worktrees/latex-rs/t3-aff00d06-094733092068f8d4}
CACHE=$HOME/.cache/latex-rs-perf-flush-node-clone-2026-11-15
BASE_BIN=$HOME/.cache/latex-rs-perf-assignment-scan-2026-11-15/bin/lrs-vm-candidate
FMT=$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
DOC=$REPO/docs/trial/performance-flush-node-clone-2026-11-15
cd "$REPO"
mkdir -p "$CACHE/bin" "$CACHE/helpers" "$CACHE/logs" "$CACHE/counters"

# 0. Pins; no writer may be active in TARGET.
pgrep -af 'cargo|rustc|lrs-vm' || true
sha256sum "$BASE_BIN" "$FMT"
test "$(sha256sum "$BASE_BIN" | cut -d' ' -f1)" = \
  013df976913737fd3a722fd2d20b27e151d59e8ce1b3d367f5be7ae7c1525d9a
test "$(sha256sum "$FMT" | cut -d' ' -f1)" = \
  a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea

# 1. Future candidate build from committed source. Historical timing used the
# equivalent pre-commit tree; see REPRO.md for the reconstructed source hash.
CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 --target-dir "$TARGET" \
  >"$CACHE/logs/build-candidate.log" 2>&1
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-candidate"
sha256sum "$CACHE/bin/lrs-vm-candidate"   # 04fa1282...

# 2. Untimed counters.  Both patches apply to base 1e3827f5.
T=$(mktemp -d /var/tmp/flush-counter-check.XXXXXX)
git archive 1e3827f5 crates/lrs-vm/src | tar -x -C "$T"
(cd "$T" && git apply --check "$DOC/completeinstrumentation/base.patch" &&
 git apply --check "$DOC/completeinstrumentation/candidate.patch")
rm -rf "$T"

restore_counter_source() {
  git -C "$REPO" restore --source=8efa96c0 --staged --worktree -- crates/lrs-vm/src
  rm -f "$REPO/crates/lrs-vm/src/flushcount.rs"
}
trap restore_counter_source EXIT
for variant in base candidate; do
  git restore --source=1e3827f5 --staged --worktree -- crates/lrs-vm/src
  git apply "$DOC/completeinstrumentation/$variant.patch"
  cp "$DOC/completeinstrumentation/flushcount.rs" \
     crates/lrs-vm/src/flushcount.rs
  CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
    --target-dir "$TARGET" >"$CACHE/logs/build-counter-$variant.log" 2>&1
  cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-counter-$variant"
done
trap - EXIT
restore_counter_source

python3 "$DOC/completeinstrumentation/run_counter.py"
python3 "$DOC/completeinstrumentation/check_counter_gate.py"

# 3. Restore production source; ordinary rebuild identity.
git status --porcelain
CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 --target-dir "$TARGET" \
  >"$CACHE/logs/build-final.log" 2>&1
sha256sum "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-candidate"

# 4. Focused tests and trace diffs.
CARGO_INCREMENTAL=0 cargo test --release -p lrs-vm -j 1 --lib \
  --target-dir "$TARGET" flush_ >"$CACHE/logs/test-focused.log" 2>&1
for t in 05-grouping-basic 09-io-whatsits-showbox 09-io-whatsits-showlists \
         11-boxes-copy-box 11-boxes-leaders 11-boxes-leaders-copy-unbox \
         11-boxes-leaders-nested 11-boxes-leaders-adjust \
         11-boxes-leaders-math 11-boxes-margin-kern-unbox \
         11-boxes-margin-kern-level2 11-boxes-vsplit 13-math-accent \
         13-math-box; do
  LRS_VM="$CACHE/bin/lrs-vm-candidate" scripts/vm-diff.sh \
    "crates/lrs-vm/tests/trace/$t.tex"
done

# 5. Untimed byte/gate/font/CMap/aux/status/two-pass verification.
python3 "$DOC/verify_flush_node_clone.py" >"$CACHE/logs/verify.out" 2>&1

# 6. Matched fail-closed campaign, then the one replica (long + two papers).
python3 "$DOC/bench_flush_node_clone.py" >"$CACHE/logs/bench-primary.out" 2>&1
FLUSH_TAG=replica python3 "$DOC/bench_flush_node_clone.py" \
  long arxiv-2611.14493 arxiv-2401.02010 \
  >"$CACHE/logs/bench-replica.out" 2>&1

# 7. One final native suite; freeze the actual lib test helper and list it.
CARGO_INCREMENTAL=0 cargo test -j1 -p lrs-vm -p lrs-kpse --target-dir "$TARGET" \
  >"$CACHE/logs/full-suite.log" 2>&1
grep -h '^test result:' "$CACHE/logs/full-suite.log" | \
  awk -F'[ ;]+' '{p+=$4; f+=$6; i+=$8} END {print "passed",p,"failed",f,"ignored",i}'
CARGO_INCREMENTAL=0 cargo test -j1 -p lrs-vm --lib --no-run \
  --message-format=json --target-dir "$TARGET" >"$CACHE/logs/libtest-cargo.json"
# Select the lrs-vm lib test executable from libtest-cargo.json, copy it to
# "$CACHE/helpers/lrs_vm-libtest-flush", then run --list and require the two
# new test names plus existing names and a non-zero count.

# 8. Self-excluding evidence manifest, checked from a fresh git archive.
( cd "$DOC" && find . -type f ! -name MANIFEST.sha256 -print0 | sort -z | \
  xargs -0 sha256sum > MANIFEST.sha256 && sha256sum -c MANIFEST.sha256 >/dev/null )
sha256sum "$DOC/MANIFEST.sha256"

# JSON is authoritative; historical CSV exports normalized escaped CRLF text.
