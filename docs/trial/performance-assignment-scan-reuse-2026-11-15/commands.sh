#!/bin/sh
# Reproduction for docs/trial/performance-assignment-scan-reuse-2026-11-15.
# Run from the feature worktree at source/test commit 7ecb5bf6 or its docs
# descendant.  Binaries, raw benchmark runs and instrumentation builds live in
# HOME caches; the canonical target is reused, never duplicated.
set -eu
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 \
       TZ=UTC LC_ALL=C LANG=C
REPO=${REPO:-/home/philip/.t3/worktrees/latex-rs/t3-fe81557e-190d715cf744201a}
CACHE=$HOME/.cache/latex-rs-perf-assignment-scan-2026-11-15
BASE_BIN=$HOME/.cache/latex-rs-perf-csname-assembly-2026-11-15/bin/lrs-vm-candidate
FMT=$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
DOC=$REPO/docs/trial/performance-assignment-scan-reuse-2026-11-15
cd "$REPO"
mkdir -p "$CACHE/bin" "$CACHE/helpers" "$CACHE/logs"

# 0. Pins and source identities.  No writer may be active in TARGET.
pgrep -af 'cargo|rustc|lrs-vm' || true
sha256sum "$BASE_BIN" "$FMT"
test "$(sha256sum "$BASE_BIN" | cut -d' ' -f1)" = \
  31ba09034fc852847f71e9425ecc8d005cb6f926c3d7609771cbf773605f3c96
test "$(sha256sum "$FMT" | cut -d' ' -f1)" = \
  a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea

# 1. Final ordinary release from the committed source (jobs 1, no incremental).
CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 --target-dir "$TARGET" \
  >"$CACHE/logs/build-candidate.log" 2>&1
cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-candidate"
sha256sum "$CACHE/bin/lrs-vm-candidate"   # 013df9...

# 2. Untimed counters.  Both patches apply to base 84dd3a7f.
T=$(mktemp -d /var/tmp/assign-counter-check.XXXXXX)
git archive 84dd3a7f crates/lrs-vm/src | tar -x -C "$T"
(cd "$T" && git apply --check "$DOC/evidence/instrumentation/base.patch" &&
 git apply --check "$DOC/evidence/instrumentation/candidate.patch")
rm -rf "$T"

restore_counter_source() {
  git -C "$REPO" checkout -- crates/lrs-vm/src
  rm -f "$REPO/crates/lrs-vm/src/scancount.rs"
}
trap restore_counter_source EXIT
for variant in base candidate; do
  git checkout 84dd3a7f -- crates/lrs-vm/src
  git apply "$DOC/evidence/instrumentation/$variant.patch"
  cp "$DOC/evidence/instrumentation/$variant-source/scancount.rs" \
     crates/lrs-vm/src/scancount.rs
  CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 \
    --target-dir "$TARGET" >"$CACHE/logs/build-counter-$variant.log" 2>&1
  cp "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-counter-$variant"
done
trap - EXIT
restore_counter_source

# Run counters on the two real papers (never timed).
SCANASSIGN_CACHE="$CACHE" python3 "$DOC/evidence/instrumentation/run_counter.py" base
SCANASSIGN_CACHE="$CACHE" python3 "$DOC/evidence/instrumentation/run_counter.py" candidate
python3 "$DOC/check_counter_gate.py"

# 3. Restore production source and prove the ordinary rebuild identity.
git status --porcelain
CARGO_INCREMENTAL=0 cargo build --release -p lrs-vm -j 1 --target-dir "$TARGET" \
  >"$CACHE/logs/build-final.log" 2>&1
sha256sum "$TARGET/release/lrs-vm" "$CACHE/bin/lrs-vm-candidate"

# 4. Frozen focused trace diffs.
LRS_VM="$CACHE/bin/lrs-vm-candidate" scripts/vm-diff.sh \
  crates/lrs-vm/tests/trace/07-assignment-scan-buffer.tex

# 5. Matched fail-closed campaign, then one target-family replication.
python3 "$DOC/bench_assignment_scan.py" >"$CACHE/logs-bench-primary.out" 2>&1
SCANASSIGN_TAG=replica python3 "$DOC/bench_assignment_scan.py" \
  arxiv-2611.14493 arxiv-2401.02010 long gx macro-csname macro-ifx \
  >"$CACHE/logs-bench-replica.out" 2>&1

# 6. Untimed byte/gate/font/CMap/aux/status/two-pass verification.
python3 "$DOC/verify_assignment_scan.py" >"$CACHE/logs-verify.out" 2>&1

# 7. One final native suite at the frozen source.
CARGO_INCREMENTAL=0 cargo test -j1 -p lrs-vm -p lrs-kpse --target-dir "$TARGET" \
  >"$CACHE/logs-full-suite.out" 2>&1
grep -h '^test result:' "$CACHE/logs-full-suite.out" | \
  awk -F'[ ;]+' '{p+=$4; f+=$6; i+=$8} END {print "passed",p,"failed",f,"ignored",i}'

# 8. Self-excluding evidence manifest, checked from a fresh git archive.
( cd "$DOC" && find . -type f ! -name MANIFEST.sha256 -print0 | sort -z | \
  xargs -0 sha256sum > MANIFEST.sha256 && sha256sum -c MANIFEST.sha256 >/dev/null )
sha256sum "$DOC/MANIFEST.sha256"
