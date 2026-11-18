#!/bin/sh
# Reproduce the retained sustained repeated-generation measurement.
# Temporary test-only driver; protected source is restored on every exit path.
set -eu
export PATH=/home/philip/.cargo/bin:$PATH
export CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp
export LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
WORK=/var/tmp/lrs-sustained-refresh-replay-work-$(date -u +%Y%m%dT%H%M%SZ)-$$
test ! -e "$WORK"
PKT=docs/trial/publication-continuity-contract-2026-11-16/SUSTAINED-REFRESH-LATENCY-2026-11-18
OUT=/var/tmp/lrs-sustained-refresh-replay-$(date -u +%Y%m%dT%H%M%SZ)-$$
PATCH=$PKT/driver.patch

# 0. Clean precheck: exact accepted protected source before applying anything.
git diff --quiet -- crates
test "$(git rev-parse HEAD:crates)" = "475c6a7c95fa465717e14f961f71ddf933defe3e"
git diff --quiet 41cc4554d22dbd793dc1fecab4f939ceb37da9df -- crates

# Always reverse the exact temporary patch on failure or interruption.
applied=0
restore_driver() {
  if [ "$applied" = 1 ]; then
    git apply -R "$PATCH" || { echo "Driver restore failed; preserve WIP" >&2; exit 1; }
    applied=0
  fi
}
trap restore_driver EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# Actual free space and the comparable measured build+run delta (~170 MB) were
# checked before the build; the canonical target is the only writer.
available=$(df -B1 --output=avail /var/tmp | tail -n1)
echo "free_before_build=$available"
test "$available" -ge 4794967296

# 1. Apply the research-only patch and build the lib test binary serially.
git apply "$PATCH"
applied=1
mkdir -p "$WORK"
cargo test --release -p lrs-vm --lib --no-run --offline -j1 --message-format=json > "$WORK/replay-build.jsonl"
BIN=$(python3 - "$WORK/replay-build.jsonl" <<'PY'
import json, sys
exe = None
for line in open(sys.argv[1]):
    try:
        o = json.loads(line)
    except Exception:
        continue
    if o.get("reason") == "compiler-artifact" and o.get("executable"):
        exe = o["executable"]
print(exe or "")
PY
)
test -n "$BIN" && test -x "$BIN"
mkdir -p "$WORK/helpers"
cp -p "$BIN" "$WORK/helpers/lrs_vm-sustained-replay"
sha256sum "$BIN" "$WORK/helpers/lrs_vm-sustained-replay"

available=$(df -B1 --output=avail /var/tmp | tail -n1)
echo "free_after_build=$available"
test "$available" -ge 3471225472

# 2. One run, CPU 3, unique output root; refuse an existing destination.
test ! -e "$OUT"
taskset -c 3 env \
  LRS_SUSTAINED_REFRESH_RUN=1 \
  LRS_SUSTAINED_REFRESH_OUT="$OUT" \
  RUST_MIN_STACK=16777216 \
  "$BIN" --exact session::sustained_refresh_tests::sustained_refresh_research --nocapture \
  > "$WORK/replay.log" 2>&1
sha256sum "$WORK/replay.log"

# 3. Independent exactness/retention check and compact summary tables.
python3 "$PKT/check-evidence.py" "$OUT" "$PKT" > "$WORK/replay-verification.txt"
python3 "$PKT/summarize.py" "$OUT" "$WORK" > "$WORK/replay-summary.json"

# 4. Restore the exact accepted source before any docs commit.
restore_driver
git diff --quiet -- crates
test "$(git rev-parse HEAD:crates)" = "475c6a7c95fa465717e14f961f71ddf933defe3e"
git diff --quiet 41cc4554d22dbd793dc1fecab4f939ceb37da9df -- crates
available=$(df -B1 --output=avail /var/tmp | tail -n1)
echo "free_after_run=$available"
test "$available" -ge 3471225472
