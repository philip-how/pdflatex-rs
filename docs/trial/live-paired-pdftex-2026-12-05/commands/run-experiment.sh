#!/bin/bash
# Hardened bounded temporary cfg(test) paired live edit-to-bitmap benchmark
# driver: accepted latex-rs continuity preview (P6) vs pinned fresh pdfTeX (P6).
#
# Hardening fixes vs previous driver:
# 1. Clean expected-HEAD, clean worktree/index, zero competing compilers, pin
#    verification, patch --check, and pre_mutation storage gate ALL run BEFORE
#    arming the EXIT restore trap (so a dirty-tree/wrong-HEAD refusal never runs
#    destructive git reset/checkout).
# 2. The EXIT restore trap is armed IMMEDIATELY before `git apply`, checks every
#    restore command's exit status, verifies exact post-restore HEAD/crates/
#    cleanliness/protected-diff, and forces a nonzero exit if restoration fails.
# 3. Failing test exit codes are never masked by post-test storage gate logging.
# 4. Both formats (pdflatex.lfmt, pdflatex.fmt) and all executables (pdftex,
#    pdftoppm, pdftotext, pdfinfo) are pinned and SHA-256 verified before build.
set -uo pipefail

WORK=/home/philip/.t3/worktrees/latex-rs/t3-c39b0843-2f2f49b9496c1678
EVID_BASE=/var/tmp/lrs-paired-pdftex-benchmark-2026-12-05
STAGED_PATCH="${STAGED_PATCH:-$EVID_BASE/staging/temporary-cfgtest.patch}"
RUN_TAG="${RUN_TAG:-run-$(date -u +%Y%m%dT%H%M%SZ)}"
RUN_DIR="$EVID_BASE/$RUN_TAG"
CMD="$RUN_DIR/commands"
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target

ACCEPTED=41cc4554d22dbd793dc1fecab4f939ceb37da9df
EXPECTED_HEAD=ea42b346eb93b8891ae681496e879fcd03c9993b
EXPECTED_CRATES=475c6a7c95fa465717e14f961f71ddf933defe3e

LRS_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
LRS_FORMAT_SHA=a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea
PDFTEX_BIN=/home/philip/.TinyTeX/bin/x86_64-linux/pdftex
PDFTEX_BIN_SHA=1c5ff71156ee990c3a18402cf06d3671ecf748bd84fb3983dbd5d62b600bc40b
PDFTEX_FMT=/home/philip/.TinyTeX/texmf-var/web2c/pdftex/pdflatex.fmt
PDFTEX_FMT_SHA=4fb197f633d4b0924776913d11f87e29db1713d37e97b28e764d1e7c01260946
PDFTOPPM=/usr/bin/pdftoppm
PDFTOPPM_SHA=6c315e59db2a0829ecdfb6c791ad3f56bc9bd508266d20adc22238df447a74a3
PDFTOTEXT=/usr/bin/pdftotext
PDFTOTEXT_SHA=451784e28a4593637573e534d9be4c4487a3cccffae22a71e93162faa84de23c
PDFINFO=/usr/bin/pdfinfo
PDFINFO_SHA=5ca99a665d4655d10ba414bb48c76cf7a23335e5a8e2421104cd07069494580b

# Mandatory storage floors (bytes):
#   First build: >= 4 GiB + 1 GiB realistic build/experiment allowance = 5,368,709,120 B
#   Later stage: >= 3 GiB + 500 MiB allowance                          = 3,745,513,472 B
#   Hard stop:   <  1.5 GiB                                            = 1,610,612,736 B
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
RESTORE_ARMED=0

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

check_pin() {
  local label="$1"
  local path="$2"
  local expected="$3"
  if [ ! -f "$path" ]; then
    log "ERROR: pinned $label missing: $path"
    exit 11
  fi
  local actual
  actual=$(sha256sum "$path" | awk '{print $1}')
  if [ "$actual" != "$expected" ]; then
    log "ERROR: pinned $label sha256 mismatch: $actual != $expected ($path)"
    exit 11
  fi
  log "pin_ok $label=$actual ($path)"
}

gate_check() {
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
    return 2
  fi
  if [ "$free" -lt "$floor" ]; then
    printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\tSTORAGE_STOP\n" \
      "$utc" "$stage" "$free" "$floor" "$HARD_STOP_FLOOR" "$margin" "$allowance" >> "$GATES_TSV"
    log "STORAGE_STOP $stage free=$free < floor=$floor ($allowance); preserving WIP and aborting"
    return 2
  fi
  printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\tPASS\n" \
    "$utc" "$stage" "$free" "$floor" "$HARD_STOP_FLOOR" "$margin" "$allowance" >> "$GATES_TSV"
  log "gate $stage PASS free=$free floor=$floor margin=$margin ($allowance)"
  return 0
}

gate() {
  gate_check "$@" || exit $?
}

restore() {
  local rc=$?
  stop_build_tracer
  if [ "$RESTORE_ARMED" -ne 1 ]; then
    exit "$rc"
  fi
  local restore_fail=0
  {
    echo "=== restore trap fired $(date -u +%Y-%m-%dT%H:%M:%SZ) driver_exit=$rc ==="
    if ! cd "$WORK"; then
      echo "RESTORE_ERROR: cd $WORK failed"
      restore_fail=1
    else
      if ! git reset -q; then
        echo "RESTORE_ERROR: git reset failed"
        restore_fail=1
      fi
      if ! git checkout -q HEAD -- \
        crates/lrs-vm/src/pdf/mod.rs \
        crates/lrs-vm/src/pdf/object.rs \
        crates/lrs-vm/src/session/mod.rs; then
        echo "RESTORE_ERROR: git checkout failed"
        restore_fail=1
      fi
      if ! rm -f crates/lrs-vm/src/session/live_paired_pdftex_tests.rs; then
        echo "RESTORE_ERROR: rm live_paired_pdftex_tests.rs failed"
        restore_fail=1
      fi
      if [ -e crates/lrs-vm/src/session/live_paired_pdftex_tests.rs ]; then
        echo "RESTORE_ERROR: live_paired_pdftex_tests.rs still exists"
        restore_fail=1
      fi

      local head_after crates_after st_after diff_after cached_after prot_bytes
      head_after=$(git rev-parse HEAD)
      crates_after=$(git rev-parse HEAD:crates)
      st_after=$(git status --porcelain)
      diff_after=$(git diff --stat)
      cached_after=$(git diff --cached --stat)
      prot_bytes=$(git diff "$ACCEPTED" HEAD -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo | wc -c)

      echo "head_after=$head_after"
      echo "crates_after=$crates_after"
      echo "--- status after restore (must be empty) ---"
      [ -n "$st_after" ] && echo "$st_after"
      echo "--- diff stat after restore (must be empty) ---"
      [ -n "$diff_after" ] && echo "$diff_after"
      echo "--- cached diff stat after restore (must be empty) ---"
      [ -n "$cached_after" ] && echo "$cached_after"
      echo "protected_diff_41cc_to_HEAD_bytes=$prot_bytes"
      echo "free_after_restore=$(free_now)"

      if [ "$head_after" != "$EXPECTED_HEAD" ]; then
        echo "RESTORE_ERROR: head_after=$head_after != $EXPECTED_HEAD"
        restore_fail=1
      fi
      if [ "$crates_after" != "$EXPECTED_CRATES" ]; then
        echo "RESTORE_ERROR: crates_after=$crates_after != $EXPECTED_CRATES"
        restore_fail=1
      fi
      if [ -n "$st_after" ] || [ -n "$diff_after" ] || [ -n "$cached_after" ]; then
        echo "RESTORE_ERROR: worktree or index not clean after restore"
        restore_fail=1
      fi
      if [ "$prot_bytes" -ne 0 ]; then
        echo "RESTORE_ERROR: protected_diff_41cc_to_HEAD_bytes=$prot_bytes != 0"
        restore_fail=1
      fi
    fi

    if [ "$restore_fail" -ne 0 ]; then
      echo "RESTORE_VERIFICATION=FAILED"
    else
      echo "RESTORE_VERIFICATION=CLEAN_EXACT"
    fi
  } >> "$RESTORE_LOG" 2>&1

  if [ "$restore_fail" -ne 0 ]; then
    if [ "$rc" -eq 0 ]; then
      exit 98
    else
      exit "$rc"
    fi
  fi
  exit "$rc"
}

cd "$WORK" || exit 1

log "=== driver start $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
log "run_dir=$RUN_DIR"
log "worktree=$WORK"
log "staged_patch=$STAGED_PATCH"

# 1. Clean pre-mutation precheck (recorded and verified BEFORE arming restore trap!)
COMPETING=$(pgrep -xa 'cargo|rustc|cc1|cc1plus|ld|lrs-vm|pdftex|perf|lrsprof' || true)
{
  echo "=== clean pre-mutation precheck $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
  echo "pwd=$(pwd)"
  echo "branch=$(git branch --show-current)"
  echo "head=$(git rev-parse HEAD)"
  echo "crates_tree=$(git rev-parse HEAD:crates)"
  echo "accepted=$ACCEPTED"
  echo "protected_diff_41cc_to_HEAD_bytes=$(git diff "$ACCEPTED" HEAD -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo | wc -c)"
  echo "--- git status --porcelain (must be empty) ---"
  git status --porcelain
  echo "--- git diff --stat (must be empty) ---"
  git diff --stat
  echo "--- git diff --cached --stat (must be empty) ---"
  git diff --cached --stat
  echo "--- active compiler/engine processes (pgrep -xa exact comm) ---"
  if [ -n "$COMPETING" ]; then
    echo "$COMPETING"
  else
    echo "NONE"
  fi
  echo "loadavg=$(cat /proc/loadavg)"
  echo "free_before_mutation=$(free_now)"
} > "$CMD/pre-mutation-check.txt" 2>&1

ACTUAL_HEAD=$(git rev-parse HEAD)
ACTUAL_CRATES=$(git rev-parse HEAD:crates)
PROT_DIFF=$(git diff "$ACCEPTED" HEAD -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo | wc -c)
if [ "$ACTUAL_HEAD" != "$EXPECTED_HEAD" ]; then
  log "ERROR: HEAD=$ACTUAL_HEAD != expected $EXPECTED_HEAD (restore trap NOT armed; refusing untouched)"
  exit 3
fi
if [ "$ACTUAL_CRATES" != "$EXPECTED_CRATES" ]; then
  log "ERROR: HEAD:crates=$ACTUAL_CRATES != expected $EXPECTED_CRATES (restore trap NOT armed; refusing untouched)"
  exit 3
fi
if [ "$PROT_DIFF" -ne 0 ]; then
  log "ERROR: protected_diff_41cc_to_HEAD_bytes=$PROT_DIFF != 0 (restore trap NOT armed; refusing untouched)"
  exit 3
fi
if [ -n "$(git status --porcelain)" ] || [ -n "$(git diff)" ] || [ -n "$(git diff --cached)" ]; then
  log "ERROR: worktree/index not clean before mutation (restore trap NOT armed; refusing untouched)"
  exit 4
fi
if [ -n "$COMPETING" ]; then
  log "ERROR: competing compiler/engine process active: $COMPETING"
  exit 12
fi
if [ ! -f "$STAGED_PATCH" ]; then
  log "ERROR: staged patch missing: $STAGED_PATCH"
  exit 5
fi
git apply --check "$STAGED_PATCH" || { log "ERROR: git apply --check failed before mutation"; exit 6; }
log "pre_mutation_check=CLEAN_EXACT"

# 2. Verify and record ALL format, engine, renderer, and toolchain pins BEFORE mutation/build
check_pin lrs_format "$LRS_FORMAT" "$LRS_FORMAT_SHA"
check_pin pdftex_bin "$PDFTEX_BIN" "$PDFTEX_BIN_SHA"
check_pin pdftex_fmt "$PDFTEX_FMT" "$PDFTEX_FMT_SHA"
check_pin pdftoppm "$PDFTOPPM" "$PDFTOPPM_SHA"
check_pin pdftotext "$PDFTOTEXT" "$PDFTOTEXT_SHA"
check_pin pdfinfo "$PDFINFO" "$PDFINFO_SHA"

{
  echo "=== engine, format, renderer, and toolchain pins $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
  echo "--- sizes and sha256 ---"
  stat -c "%s %n" "$LRS_FORMAT" "$PDFTEX_BIN" "$PDFTEX_FMT" "$PDFTOPPM" "$PDFTOTEXT" "$PDFINFO"
  sha256sum "$LRS_FORMAT" "$PDFTEX_BIN" "$PDFTEX_FMT" "$PDFTOPPM" "$PDFTOTEXT" "$PDFINFO"
  echo "--- pdftex --version ---"
  "$PDFTEX_BIN" --version 2>&1 || true
  echo "--- pdftoppm -v ---"
  "$PDFTOPPM" -v 2>&1 || true
  echo "--- pdftoppm -h ---"
  "$PDFTOPPM" -h 2>&1 || true
  echo "--- pdftotext -v ---"
  "$PDFTOTEXT" -v 2>&1 || true
  echo "--- pdfinfo -v ---"
  "$PDFINFO" -v 2>&1 || true
  echo "--- toolchain ---"
  cargo --version
  rustc --version
  python3 --version
  python3 -c "import PIL, fitz; print('Pillow', PIL.__version__, 'PyMuPDF', fitz.__doc__.splitlines()[0])"
  uname -a
  echo "nproc=$(nproc)"
  echo "driver_affinity=$(taskset -cp $$)"
  echo "--- reproducible pdftex env ---"
  echo "SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C TMPDIR=/var/tmp"
} > "$CMD/renderer-and-engine-pins.txt" 2>&1
log "pins_recorded=$CMD/renderer-and-engine-pins.txt"

# 3. Storage gate BEFORE temporary mutation
gate pre_mutation "$FIRST_BUILD_FLOOR" "4GiB+1GiB_first_build"

# 4. Arm restore trap ONLY NOW (after clean expected-HEAD precheck, immediately BEFORE mutation!)
RESTORE_ARMED=1
trap restore EXIT
echo "=== restore trap armed $(date -u +%Y-%m-%dT%H:%M:%SZ) AFTER verified CLEAN_EXACT HEAD=$EXPECTED_HEAD and BEFORE git apply ===" > "$RESTORE_LOG"

git apply "$STAGED_PATCH" || { log "ERROR: git apply failed"; exit 6; }

# Pin exact diff without leaving any intent-to-add index entry behind.
git add -N crates/lrs-vm/src/session/live_paired_pdftex_tests.rs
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
  crates/lrs-vm/src/session/live_paired_pdftex_tests.rs; do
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

# 6. Extract exact release test executable from cargo JSON and freeze BEFORE execution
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

FROZEN="$CMD/frozen/lrs_vm-paired-pdftex-release"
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
log "test_list_paired_pdftex=$(grep -c 'live_paired_pdftex_tests' "$CMD/frozen/test-list.txt")"

# 7. Execute the two bounded tests serially pinned to CPU3, verifying hash & storage before EACH
export LRS_PAIRED_PDFTEX_PROOF=1
export LRS_SESSION_FORMAT="$LRS_FORMAT"
export LRS_PAIRED_PDFTEX_EXPECTED_CPU=3
export LRS_PAIRED_PDFTEX_PRIMARY_OUT="$RUN_DIR/primary"
export LRS_PAIRED_PDFTEX_CONTROLS_OUT="$RUN_DIR/controls"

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
    echo "exec_cmd=taskset -c 3 $FROZEN --exact session::live_paired_pdftex_tests::$name --test-threads=1 --nocapture"
  } | tee -a "$CMD/test-execution.log"
  taskset -c 3 "$FROZEN" --exact "session::live_paired_pdftex_tests::$name" \
    --test-threads=1 --nocapture 2>&1 | tee -a "$CMD/test-execution.log"
  local code=${PIPESTATUS[0]}
  echo "${name}_exit=$code" | tee -a "$CMD/test-execution.log" | tee -a "$LOG"
  echo "free_after_$name=$(free_now)" | tee -a "$LOG"
  local gate_rc=0
  gate_check "post_run_$name" "$LATER_STAGE_FLOOR" "3GiB+500MiB_later_stage" || gate_rc=$?
  # Never mask a nonzero test exit code with a post-run storage gate status.
  if [ "$code" -ne 0 ]; then
    return "$code"
  fi
  if [ "$gate_rc" -ne 0 ]; then
    return "$gate_rc"
  fi
  return 0
}

run_test live_paired_pdftex_primary_campaign || exit $?

# Extract pair-9 CAS PPM paths for BOTH Arm A and Arm B for controls test
REP_A_PPM=$(awk -F'\t' '$1 == "9" {print $4}' "$LRS_PAIRED_PDFTEX_PRIMARY_OUT/content-address.tsv")
REP_B_PPM=$(awk -F'\t' '$1 == "9" {print $6}' "$LRS_PAIRED_PDFTEX_PRIMARY_OUT/content-address.tsv")
if [ -z "$REP_A_PPM" ] || [ ! -f "$REP_A_PPM" ] || [ -z "$REP_B_PPM" ] || [ ! -f "$REP_B_PPM" ]; then
  log "ERROR: pair-9 representative PPM(s) not found: A=$REP_A_PPM B=$REP_B_PPM"
  exit 10
fi
export LRS_PAIRED_PDFTEX_REP_A_PPM="$REP_A_PPM"
export LRS_PAIRED_PDFTEX_REP_B_PPM="$REP_B_PPM"
log "rep_a_ppm_for_controls=$REP_A_PPM"
log "rep_b_ppm_for_controls=$REP_B_PPM"

run_test live_paired_pdftex_controls || exit $?

log "=== driver complete $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
