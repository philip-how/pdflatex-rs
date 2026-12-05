#!/bin/bash
# Bounded temporary cfg(test) paired live edit-to-RGBA research driver.
# Installs an unconditional EXIT restore trap BEFORE any worktree mutation,
# records a clean pre-mutation precheck, applies the staged cfg(test) patch,
# enforces mandatory storage gates before every stage/invocation, builds ONLY
# `-p lrs-vm --lib --release --no-run -j1` in the sole canonical target,
# freezes and hashes the helper BEFORE execution (and re-hashes before each
# test), runs both tests serially pinned to CPU3, propagates nonzero exit
# codes, and restores the worktree and index exactly to accepted HEAD.
set -uo pipefail

WORK=/home/philip/.t3/worktrees/latex-rs/t3-33d92ba2-bdf4c05166a68fc9
EVID_BASE=/var/tmp/lrs-live-paired-raster-2026-12-05
STAGED_PATCH="${STAGED_PATCH:-$EVID_BASE/staging/temporary-cfgtest.patch}"
RUN_TAG="${RUN_TAG:-run-$(date -u +%Y%m%dT%H%M%SZ)}"
RUN_DIR="$EVID_BASE/$RUN_TAG"
CMD="$RUN_DIR/commands"
FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
ACCEPTED=41cc4554d22dbd793dc1fecab4f939ceb37da9df
EXPECTED_HEAD=a151f186c529dab841269e9753692cec6d56d8de
EXPECTED_CRATES=475c6a7c95fa465717e14f961f71ddf933defe3e

# Mandatory storage floors (bytes):
#   First build: >= 4 GiB + 1 GiB anticipated peak = 5,368,709,120 B
#   Later stage: >= 3 GiB + 500 MiB evidence       = 3,745,513,472 B
#   Hard stop:   <  1.5 GiB                        = 1,610,612,736 B
FIRST_BUILD_FLOOR=5368709120
LATER_STAGE_FLOOR=3745513472
HARD_STOP_FLOOR=1610612736

export PATH="$HOME/.cargo/bin:$PATH"

if [ -e "$RUN_DIR" ]; then
  echo "REFUSING to reuse existing RUN_DIR: $RUN_DIR" >&2
  exit 99
fi
mkdir -p "$CMD/frozen"

LOG="$CMD/driver.log"
GATES_TSV="$CMD/storage-stage-gates.tsv"
RESTORE_LOG="$CMD/restore-trap.log"
BUILD_TRACE_PID=""

printf "utc\tstage\tfree_bytes\tfloor_bytes\thard_stop_bytes\tmargin_bytes\tallowance\tresult\n" > "$GATES_TSV"

log() {
  echo "$@" | tee -a "$LOG"
}

free_now() {
  df -B1 /var/tmp | tail -1 | awk '{print $4}'
}

stop_build_tracer() {
  if [ -n "$BUILD_TRACE_PID" ]; then
    kill "$BUILD_TRACE_PID" 2>/dev/null || true
    wait "$BUILD_TRACE_PID" 2>/dev/null || true
    BUILD_TRACE_PID=""
  fi
}

restore() {
  local rc=$?
  stop_build_tracer
  cd "$WORK" || true
  {
    echo "=== restore trap fired $(date -u +%Y-%m-%dT%H:%M:%SZ) driver_exit=$rc ==="
    git reset -q
    git checkout -q HEAD -- \
      crates/lrs-vm/src/pdf/mod.rs \
      crates/lrs-vm/src/pdf/object.rs \
      crates/lrs-vm/src/session/mod.rs
    rm -f crates/lrs-vm/src/session/live_paired_raster_tests.rs
    echo "head_after=$(git rev-parse HEAD)"
    echo "crates_after=$(git rev-parse HEAD:crates)"
    echo "--- status after restore (must be empty) ---"
    git status --porcelain
    echo "--- diff stat after restore (must be empty) ---"
    git diff --stat
    echo "--- cached diff stat after restore (must be empty) ---"
    git diff --cached --stat
    echo "protected_diff_41cc_to_HEAD_bytes=$(git diff $ACCEPTED HEAD -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo | wc -c)"
    echo "free_after_restore=$(free_now)"
  } >> "$RESTORE_LOG" 2>&1
  exit "$rc"
}

# Install restore trap BEFORE any worktree mutation!
trap restore EXIT
echo "=== restore trap installed $(date -u +%Y-%m-%dT%H:%M:%SZ) BEFORE any mutation ===" > "$RESTORE_LOG"

gate() {
  local stage="$1"
  local floor="$2"
  local allowance="$3"
  local utc free margin
  utc=$(date -u +%Y-%m-%dT%H:%M:%SZ)
  free=$(free_now)
  margin=$((free - floor))
  if [ "$free" -lt "$HARD_STOP_FLOOR" ]; then
    printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\tHARD_STOP\n" \
      "$utc" "$stage" "$free" "$floor" "$HARD_STOP_FLOOR" "$margin" "$allowance" >> "$GATES_TSV"
    log "HARD_STOP $stage free=$free < hard_stop=$HARD_STOP_FLOOR; preserving WIP and aborting"
    exit 2
  fi
  if [ "$free" -lt "$floor" ]; then
    printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\tSTORAGE_STOP\n" \
      "$utc" "$stage" "$free" "$floor" "$HARD_STOP_FLOOR" "$margin" "$allowance" >> "$GATES_TSV"
    log "STORAGE_STOP $stage free=$free < floor=$floor ($allowance); preserving WIP and aborting"
    exit 2
  fi
  printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\tPASS\n" \
    "$utc" "$stage" "$free" "$floor" "$HARD_STOP_FLOOR" "$margin" "$allowance" >> "$GATES_TSV"
  log "gate $stage PASS free=$free floor=$floor margin=$margin ($allowance)"
}

cd "$WORK" || exit 1

log "=== driver start $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
log "run_dir=$RUN_DIR"
log "worktree=$WORK"
log "staged_patch=$STAGED_PATCH"

# 1. Clean pre-mutation precheck (recorded BEFORE any mutation)
{
  echo "=== clean pre-mutation precheck $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
  echo "pwd=$(pwd)"
  echo "branch=$(git branch --show-current)"
  echo "head=$(git rev-parse HEAD)"
  echo "crates_tree=$(git rev-parse HEAD:crates)"
  echo "accepted=$ACCEPTED"
  echo "protected_diff_41cc_to_HEAD_bytes=$(git diff $ACCEPTED HEAD -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo | wc -c)"
  echo "--- git status --porcelain (must be empty) ---"
  git status --porcelain
  echo "--- git diff --stat (must be empty) ---"
  git diff --stat
  echo "--- git diff --cached --stat (must be empty) ---"
  git diff --cached --stat
  echo "--- active cargo/rustc/cc1/ld check ---"
  pgrep -fa '(^|/)(cargo|rustc|cc1|ld)(\s|$)' || echo "NONE"
  echo "free_before_mutation=$(free_now)"
} > "$CMD/pre-mutation-check.txt" 2>&1

ACTUAL_HEAD=$(git rev-parse HEAD)
ACTUAL_CRATES=$(git rev-parse HEAD:crates)
if [ "$ACTUAL_HEAD" != "$EXPECTED_HEAD" ]; then
  log "ERROR: HEAD=$ACTUAL_HEAD != expected $EXPECTED_HEAD"
  exit 3
fi
if [ "$ACTUAL_CRATES" != "$EXPECTED_CRATES" ]; then
  log "ERROR: HEAD:crates=$ACTUAL_CRATES != expected $EXPECTED_CRATES"
  exit 3
fi
if [ -n "$(git status --porcelain)" ]; then
  log "ERROR: worktree not clean before mutation!"
  exit 4
fi
if [ ! -f "$STAGED_PATCH" ]; then
  log "ERROR: staged patch missing: $STAGED_PATCH"
  exit 5
fi
log "pre_mutation_check=CLEAN_EXACT"

# 2. Record renderer version/help/hash and toolchain pins BEFORE build/execution
{
  echo "=== renderer and toolchain pin $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
  echo "--- binary hashes ---"
  sha256sum /usr/bin/pdftoppm /usr/bin/pdftotext
  echo "--- pdftoppm -v ---"
  /usr/bin/pdftoppm -v 2>&1 || true
  echo "--- pdftoppm -h ---"
  /usr/bin/pdftoppm -h 2>&1 || true
  echo "--- pdftotext -v ---"
  /usr/bin/pdftotext -v 2>&1 || true
  echo "--- toolchain ---"
  cargo --version
  rustc --version
  uname -a
  echo "nproc=$(nproc)"
  echo "driver_affinity=$(taskset -cp $$)"
  echo "--- genuine format ---"
  stat -c "%s %n" "$FORMAT"
  sha256sum "$FORMAT"
} > "$CMD/renderer-pin.txt" 2>&1
log "renderer_pin_recorded=$CMD/renderer-pin.txt"

# 3. Storage gate BEFORE temporary mutation
gate pre_mutation "$FIRST_BUILD_FLOOR" "4GiB+1GiB_first_build"

# 4. Apply staged temporary cfg(test) patch and pin exact patch + patched file hashes
git apply --check "$STAGED_PATCH" || { log "ERROR: git apply --check failed"; exit 6; }
git apply "$STAGED_PATCH" || { log "ERROR: git apply failed"; exit 6; }

# Pin exact diff without leaving any intent-to-add index entry behind.
git add -N crates/lrs-vm/src/session/live_paired_raster_tests.rs
git diff > "$CMD/temporary-cfgtest.patch"
git reset -q

PATCH_SHA=$(sha256sum "$CMD/temporary-cfgtest.patch" | awk '{print $1}')
PATCH_BYTES=$(stat -c %s "$CMD/temporary-cfgtest.patch")
log "patch_sha256=$PATCH_SHA"
log "patch_bytes=$PATCH_BYTES"

for f in \
  crates/lrs-vm/src/pdf/mod.rs \
  crates/lrs-vm/src/pdf/object.rs \
  crates/lrs-vm/src/session/mod.rs \
  crates/lrs-vm/src/session/live_paired_raster_tests.rs; do
  sha256sum "$f"
done > "$CMD/worktree-patched-file-sha256.txt"
log "patched_file_hashes_recorded=$(wc -l < "$CMD/worktree-patched-file-sha256.txt")"

if git apply --check --reverse "$CMD/temporary-cfgtest.patch" 2>/dev/null; then
  log "patch_reverse_applicability=OK"
else
  log "ERROR: patch_reverse_applicability=FAILED"
  exit 7
fi

# 5. First-build storage gate + serial release build (-p lrs-vm --lib only)
gate release_build "$FIRST_BUILD_FLOOR" "4GiB+1GiB_first_build"

FREE_PRE_BUILD=$(free_now)
BUILD_TRACE="$CMD/build-space-trace.tsv"
printf "utc\tfree_bytes\n" > "$BUILD_TRACE"
(
  while true; do
    printf "%s\t%s\n" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$(df -B1 /var/tmp | tail -1 | awk '{print $4}')" >> "$BUILD_TRACE"
    sleep 1
  done
) &
BUILD_TRACE_PID=$!

BUILD_CMD="CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=$TARGET TMPDIR=/var/tmp cargo test -p lrs-vm --lib --release --no-run -j1 --message-format=json-render-diagnostics"
log "build_cmd=$BUILD_CMD"
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp \
  cargo test -p lrs-vm --lib --release --no-run -j1 --message-format=json-render-diagnostics \
  > "$CMD/cargo-release-artifacts.jsonl" \
  2> "$CMD/cargo-release-build.log"
BUILD_RC=$?

stop_build_tracer
FREE_POST_BUILD=$(free_now)
MIN_FREE_BUILD=$(awk 'NR>1 {if (min=="" || $2<min) min=$2} END {print (min=="" ? 0 : min)}' "$BUILD_TRACE")
PEAK_DROP=$((FREE_PRE_BUILD - MIN_FREE_BUILD))
log "release_build_exit=$BUILD_RC"
log "free_pre_build=$FREE_PRE_BUILD free_min_during_build=$MIN_FREE_BUILD free_post_build=$FREE_POST_BUILD observed_peak_drop_bytes=$PEAK_DROP"
if [ "$BUILD_RC" -ne 0 ]; then
  log "ERROR: release build failed with rc=$BUILD_RC; see $CMD/cargo-release-build.log"
  exit "$BUILD_RC"
fi

# 6. Extract exact release test executable from cargo JSON messages and freeze it BEFORE execution
BIN=$(python3 - "$CMD/cargo-release-artifacts.jsonl" <<'PY'
import json, sys
exe = None
with open(sys.argv[1]) as fh:
    for line in fh:
        line = line.strip()
        if not line:
            continue
        obj = json.loads(line)
        if obj.get("reason") == "compiler-artifact":
            tgt = obj.get("target", {})
            prof = obj.get("profile", {})
            if tgt.get("name") in ("lrs_vm", "lrs-vm") and "lib" in tgt.get("kind", []) and prof.get("test") is True:
                if obj.get("executable"):
                    exe = obj["executable"]
if not exe:
    sys.exit(1)
print(exe)
PY
)
if [ -z "$BIN" ] || [ ! -x "$BIN" ]; then
  log "ERROR: release helper executable not found in cargo JSON"
  exit 8
fi
log "release_helper_source=$BIN"

gate pre_freeze "$LATER_STAGE_FLOOR" "3GiB+500MiB_later_stage"

FROZEN="$CMD/frozen/lrs_vm-live-paired-raster-release"
cp "$BIN" "$FROZEN"
chmod 755 "$FROZEN"
FROZEN_SHA=$(sha256sum "$FROZEN" | awk '{print $1}')
sha256sum "$FROZEN" > "$CMD/frozen/frozen-sha256.txt"
log "frozen_helper=$FROZEN"
log "frozen_sha256=$FROZEN_SHA"
log "frozen_bytes=$(stat -c %s "$FROZEN")"
date -u +"frozen_utc=%Y-%m-%dT%H:%M:%SZ" | tee "$CMD/frozen/freeze-time.txt" | tee -a "$LOG"

taskset -c 3 "$FROZEN" --list > "$CMD/frozen/test-list.txt" 2>&1
LIST_RC=$?
log "test_list_exit=$LIST_RC"
if [ "$LIST_RC" -ne 0 ]; then
  log "ERROR: --list failed with rc=$LIST_RC"
  exit "$LIST_RC"
fi
log "test_list_total=$(grep -c ': test' "$CMD/frozen/test-list.txt")"
log "test_list_live_paired_raster=$(grep -c 'live_paired_raster_tests' "$CMD/frozen/test-list.txt")"

# 7. Execute the two bounded tests serially pinned to CPU3, verifying hash & storage before EACH
export LRS_LIVE_RASTER_PROOF=1
export LRS_SESSION_FORMAT="$FORMAT"
export LRS_LIVE_RASTER_EXPECTED_CPU=3
export LRS_LIVE_RASTER_PRIMARY_OUT="$RUN_DIR/primary"
export LRS_LIVE_RASTER_CONTROLS_OUT="$RUN_DIR/controls"

run_test() {
  local name="$1"
  gate "pre_run_$name" "$LATER_STAGE_FLOOR" "3GiB+500MiB_later_stage"
  local pre_sha
  pre_sha=$(sha256sum "$FROZEN" | awk '{print $1}')
  if [ "$pre_sha" != "$FROZEN_SHA" ]; then
    log "ERROR: frozen helper sha mismatch before $name: $pre_sha != $FROZEN_SHA"
    exit 9
  fi
  {
    echo "=== test $name start $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
    echo "pre_exec_frozen_sha256=$pre_sha"
    echo "pre_exec_loadavg=$(cat /proc/loadavg)"
    echo "exec_cmd=taskset -c 3 $FROZEN --exact session::live_paired_raster_tests::$name --test-threads=1 --nocapture"
  } | tee -a "$CMD/test-execution.log"
  taskset -c 3 "$FROZEN" --exact "session::live_paired_raster_tests::$name" \
    --test-threads=1 --nocapture 2>&1 | tee -a "$CMD/test-execution.log"
  local code=${PIPESTATUS[0]}
  echo "${name}_exit=$code" | tee -a "$CMD/test-execution.log" | tee -a "$LOG"
  echo "free_after_$name=$(free_now)" | tee -a "$LOG"
  gate "post_run_$name" "$LATER_STAGE_FLOOR" "3GiB+500MiB_later_stage"
  return "$code"
}

run_test live_paired_raster_primary_campaign || exit $?

# Extract pair-9 CAS PPM path from content-address.tsv for parser controls
REP_PPM=$(awk -F'\t' '$1 == "9" {print $4}' "$LRS_LIVE_RASTER_PRIMARY_OUT/content-address.tsv")
if [ -z "$REP_PPM" ] || [ ! -f "$REP_PPM" ]; then
  log "ERROR: pair-9 representative PPM not found: $REP_PPM"
  exit 10
fi
export LRS_LIVE_RASTER_REPRESENTATIVE_PPM="$REP_PPM"
log "representative_ppm_for_controls=$REP_PPM"

run_test live_paired_raster_parser_controls || exit $?

log "=== driver complete $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
