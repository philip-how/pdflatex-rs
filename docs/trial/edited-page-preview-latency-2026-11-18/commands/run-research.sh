#!/bin/bash
# Temporary research driver: builds the RELEASE libtest helper for the
# bounded cfg(test) edit-to-decoded-bitmap latency research, freezes it
# (sha256 + --list) BEFORE execution, then runs the two untimed controls,
# the primary measured row and the untimed 02010 page-25/late-edit probe
# serially pinned to CPU3, and restores protected source EXACTLY to the
# accepted tree via an unconditional EXIT trap.  No cleanup of anything
# else; all failed/dev runs are retained elsewhere.
set -uo pipefail
EVID=/var/tmp/lrs-preview-latency-2026-11-18-1056
WORK=/home/philip/.t3/worktrees/latex-rs/t3-3f357e37-6c57090a36a786b9
FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
ACCEPTED=41cc4554d22dbd793dc1fecab4f939ceb37da9df
LOG="$EVID/commands/run-driver.log"
export PATH="$HOME/.cargo/bin:$PATH"
cd "$WORK"

restore() {
  {
    echo "=== restore trap fired $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
    git reset -q
    git checkout -q HEAD -- crates/lrs-vm/src/pdf/mod.rs crates/lrs-vm/src/pdf/object.rs crates/lrs-vm/src/session/mod.rs
    rm -f crates/lrs-vm/src/session/preview_latency_tests.rs
    echo "--- status after restore (must be empty) ---"
    git status --porcelain
    echo "--- diff stat after restore (must be empty) ---"
    git diff --stat
    git diff --cached --stat
    echo "protected_diff_41cc_to_HEAD_bytes=$(git diff $ACCEPTED HEAD -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo | wc -c)"
  } >> "$EVID/commands/restore-trap.log" 2>&1
}
trap restore EXIT

log() { echo "$@" | tee -a "$LOG"; }
free_now() { df -B1 /var/tmp | tail -1 | awk '{print $4}'; }

gate() {
  # $1 = stage label, $2 = floor bytes
  local free
  free=$(free_now)
  log "gate $1 free=$free floor=$2"
  if [ "$free" -lt "$2" ]; then
    log "STORAGE_STOP $1 free=$free below floor=$2; preserving WIP and stopping"
    exit 2
  fi
}

mkdir -p "$EVID/commands/frozen"

{
  echo "=== driver start $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
  echo "worktree=$WORK"
  echo "head=$(git rev-parse HEAD)"
  echo "branch=$(git branch --show-current)"
  echo "accepted=$ACCEPTED"
  echo "crates_at_head=$(git ls-tree HEAD crates | awk '{print $3}')"
  echo "protected_diff_41cc_to_HEAD_bytes=$(git diff $ACCEPTED HEAD -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo | wc -c)"
  echo "--- dirty cfg(test) paths (expected: 4) ---"
  git status --porcelain
  echo "--- renderer versions ---"
  pdftoppm -v 2>&1 | head -1
  pdftotext -v 2>&1 | head -1
  echo "free_at_start=$(free_now)"
} >> "$LOG" 2>&1

# Patch identity, pinned BEFORE the release build and every run.
git add -N crates/lrs-vm/src/session/preview_latency_tests.rs
git diff > "$EVID/commands/temporary-cfgtest.patch"
log "patch_sha256=$(sha256sum "$EVID/commands/temporary-cfgtest.patch" | awk '{print $1}')"
log "patch_bytes=$(stat -c %s "$EVID/commands/temporary-cfgtest.patch")"
for f in \
  crates/lrs-vm/src/pdf/mod.rs \
  crates/lrs-vm/src/pdf/object.rs \
  crates/lrs-vm/src/session/mod.rs \
  crates/lrs-vm/src/session/preview_latency_tests.rs; do
  sha256sum "$f"
done > "$EVID/commands/worktree-patched-file-sha256.txt"
log "patched_file_hashes_recorded=$(wc -l < "$EVID/commands/worktree-patched-file-sha256.txt")"
git apply --check --reverse "$EVID/commands/temporary-cfgtest.patch" 2>/dev/null \
  && log "patch_reverse_applicability=OK" \
  || log "patch_reverse_applicability=CHECK_FAILED"

# Release build: sole canonical target, serial, no incremental.
gate release_build 3745513472
CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp \
  cargo test --lib --release --no-run -j1 2>&1 | tee "$EVID/commands/cargo-release-build.log"
build_status=${PIPESTATUS[0]}
log "release_build_exit=$build_status"
[ "$build_status" -eq 0 ] || exit "$build_status"
log "free_after_release_build=$(free_now)"

# Locate the freshly built release test binary and freeze it.
BIN=""
for f in $(ls -t "$TARGET"/release/deps/lrs_vm-* 2>/dev/null); do
  if [ -x "$f" ] && [ ! -f "$f.d" ] || [ -x "$f" ]; then
    case "$f" in *.d) continue ;; esac
    BIN="$f"
    break
  fi
done
if [ -z "$BIN" ] || [ ! -x "$BIN" ]; then
  log "RELEASE_HELPER_NOT_FOUND"
  exit 3
fi
log "release_helper_source=$BIN"
FROZEN="$EVID/commands/frozen/lrs_vm-preview-latency-release"
cp "$BIN" "$FROZEN"
sha256sum "$FROZEN" | tee "$EVID/commands/frozen/frozen-sha256.txt" | tee -a "$LOG"
log "frozen_bytes=$(stat -c %s "$FROZEN")"
date -u +"frozen_utc=%Y-%m-%dT%H:%M:%SZ" | tee "$EVID/commands/frozen/freeze-time.txt" | tee -a "$LOG"
taskset -c 3 "$FROZEN" --list > "$EVID/commands/frozen/test-list.txt" 2>&1
list_status=$?
log "test_list_exit=$list_status"
log "test_list_total=$(grep -c ': test' "$EVID/commands/frozen/test-list.txt")"
log "test_list_preview_latency=$(grep -c 'preview_latency_tests' "$EVID/commands/frozen/test-list.txt")"
[ "$list_status" -eq 0 ] || exit "$list_status"

export LRS_PREVIEW_LATENCY_PROOF=1
export LRS_SESSION_FORMAT="$FORMAT"
export LRS_PREVIEW_LATENCY_CONTROL_OUT="$EVID/control"
export LRS_PREVIEW_LATENCY_STALE_OUT="$EVID/stale"
export LRS_PREVIEW_LATENCY_OUT="$EVID/primary"
export LRS_PREVIEW_LATENCY_PROBE_OUT="$EVID/probe"

run_test() {
  local name="$1"
  gate "run_$name" 3745513472
  echo "=== test $name start $(date -u +%Y-%m-%dT%H:%M:%SZ) ===" | tee -a "$EVID/commands/test-execution.log"
  sha256sum "$FROZEN" >> "$EVID/commands/test-execution.log"
  taskset -c 3 "$FROZEN" --exact "session::preview_latency_tests::$name" \
    --test-threads=1 --nocapture 2>&1 | tee -a "$EVID/commands/test-execution.log"
  local code=${PIPESTATUS[0]}
  echo "${name}_exit=$code" | tee -a "$EVID/commands/test-execution.log" | tee -a "$LOG"
  echo "free_after_$name=$(free_now)" | tee -a "$LOG"
  return "$code"
}

run_test edited_preview_latency_two_export_determinism_control || exit 1
run_test edited_preview_latency_stale_same_byte_request_control || exit 1
run_test edited_preview_latency_primary_row || exit 1
run_test edited_preview_late_02010_page25_checkpoint_probe || exit 1

log "=== driver complete $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
