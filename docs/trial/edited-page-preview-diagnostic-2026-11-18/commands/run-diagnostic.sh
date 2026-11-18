#!/bin/bash
# Temporary diagnostic driver: executes the frozen debug libtest for the two
# bounded cfg(test) proofs, then restores protected source EXACTLY to the
# accepted state via an unconditional EXIT trap. No cleanup of anything else.
set -uo pipefail
EVID=/var/tmp/lrs-edited-preview-diagnostic-2026-11-18-1012
WORK=/home/philip/.t3/worktrees/latex-rs/t3-a3b7480b-ba376547e0a33d8a
FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
FROZEN="$EVID/commands/frozen/lrs_vm-edited-preview-debug"
LOG="$EVID/commands/test-execution.log"
cd "$WORK"

restore() {
  {
    echo "=== restore trap fired $(date -u +%Y-%m-%dT%H:%M:%SZ) ==="
    git reset -q
    git checkout -q HEAD -- crates/lrs-vm/src/pdf/mod.rs crates/lrs-vm/src/pdf/object.rs crates/lrs-vm/src/session/mod.rs
    rm -f crates/lrs-vm/src/session/edited_preview_tests.rs
    echo "--- status after restore (must be empty) ---"
    git status --porcelain
    echo "--- diff stat after restore (must be empty) ---"
    git diff --stat
    git diff --cached --stat
    echo "protected_diff_41cc_to_HEAD_bytes=$(git diff 41cc4554d22dbd793dc1fecab4f939ceb37da9df HEAD -- crates scripts bench Cargo.toml Cargo.lock vendor .cargo | wc -c)"
  } >> "$EVID/commands/restore-trap.log" 2>&1
}
trap restore EXIT

export LRS_EDITED_PREVIEW_PROOF=1
export LRS_SESSION_FORMAT="$FORMAT"
export LRS_EDITED_PREVIEW_OUT="$EVID/primary"
export LRS_EDITED_PREVIEW_CONTROL_OUT="$EVID/control"

echo "=== frozen helper $(date -u +%Y-%m-%dT%H:%M:%SZ) ===" >> "$LOG"
sha256sum "$FROZEN" >> "$LOG" 2>&1
echo "=== test 1: primary edited-continuity proof ===" >> "$LOG"
df -B1 /var/tmp | tail -1 | awk '{print "free_before_test1="$4}' >> "$LOG"
"$FROZEN" --exact session::edited_preview_tests::edited_continuity_staged_snapshot_preview_and_same_owner_commit --test-threads=1 --nocapture 2>&1 | tee -a "$LOG"
echo "test1_exit=${PIPESTATUS[0]}" | tee -a "$LOG"
df -B1 /var/tmp | tail -1 | awk '{print "free_after_test1="$4}' >> "$LOG"
echo "=== test 2: stale-request control ===" >> "$LOG"
df -B1 /var/tmp | tail -1 | awk '{print "free_before_test2="$4}' >> "$LOG"
"$FROZEN" --exact session::edited_preview_tests::edited_continuity_newer_same_byte_request_refuses_before_durable_effects --test-threads=1 --nocapture 2>&1 | tee -a "$LOG"
echo "test2_exit=${PIPESTATUS[0]}" | tee -a "$LOG"
df -B1 /var/tmp | tail -1 | awk '{print "free_after_test2="$4}' >> "$LOG"
echo "=== driver complete $(date -u +%Y-%m-%dT%H:%M:%SZ) ===" >> "$LOG"
