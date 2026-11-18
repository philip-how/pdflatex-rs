#!/bin/bash
# Research driver for the bounded raster-transport campaign.
# Runs the frozen release helper with CPU pin 3, serially, one exact test
# per invocation, fresh out roots. Unconditionally restores the protected
# engine tree to EXACTLY the accepted 41cc4554 content at EXIT.
set -u
export PATH="$HOME/.cargo/bin:$PATH"
ROOT=/var/tmp/lrs-raster-transport-2026-11-18
REPO=/home/philip/.t3/worktrees/latex-rs/t3-2087aee5-06d43f0cefd0133e
HELPER="$ROOT/commands/frozen/lrs_vm-raster-transport-release"
cd "$REPO"

restore() {
  {
    date -u +"restore_utc=%Y-%m-%dT%H:%M:%SZ"
    git checkout -- crates/lrs-vm/src/session/mod.rs
    rm -f crates/lrs-vm/src/session/raster_transport_tests.rs
    echo "git_status_after_restore: [$(git status --porcelain)]"
    echo "protected_diff_bytes_vs_41cc=$(git diff 41cc4554d22dbd793dc1fecab4f939ceb37da9df -- crates legacy src | wc -c)"
    date -u +"restore_done_utc=%Y-%m-%dT%H:%M:%SZ"
  } >> "$ROOT/restore-trap.log" 2>&1
}
trap restore EXIT

date -u +"run_stage_start_utc=%Y-%m-%dT%H:%M:%SZ"
df -B1 /var/tmp | tail -1 | awk '{print "free_before_runs="$4}'

echo "=== frozen helper pin before every execution ==="
sha256sum "$HELPER"

echo "=== run 1: primary edit9 ==="
taskset -c 3 env LRS_TRANSPORT_PROOF=1 \
  LRS_TRANSPORT_PRIMARY_OUT="$ROOT/primary-out" \
  "$HELPER" --exact session::raster_transport_tests::raster_transport_primary_edit9 \
  > "$ROOT/commands/test-primary.log" 2>&1
echo "primary_exit=$?"

echo "=== run 2: probe page27 ==="
taskset -c 3 env LRS_TRANSPORT_PROOF=1 \
  LRS_TRANSPORT_PROBE_OUT="$ROOT/probe-out" \
  "$HELPER" --exact session::raster_transport_tests::raster_transport_probe_page27 \
  > "$ROOT/commands/test-probe.log" 2>&1
echo "probe_exit=$?"

echo "=== run 3: parser negative controls (+ representative PPM positive control) ==="
taskset -c 3 env LRS_TRANSPORT_PROOF=1 \
  LRS_TRANSPORT_CONTROLS_OUT="$ROOT/controls-out" \
  LRS_TRANSPORT_REPRESENTATIVE_PPM="$ROOT/primary-out/ppm-representative-pair-09.ppm" \
  "$HELPER" --exact session::raster_transport_tests::raster_transport_parser_negative_controls \
  > "$ROOT/commands/test-controls.log" 2>&1
echo "controls_exit=$?"

date -u +"run_stage_end_utc=%Y-%m-%dT%H:%M:%SZ"
df -B1 /var/tmp | tail -1 | awk '{print "free_after_runs="$4}'
echo "driver_complete"
