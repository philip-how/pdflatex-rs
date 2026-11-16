#!/bin/bash
# Executed environment and commands; scratch paths must be fresh for a rerun.
export PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
export TZ=UTC SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 LRS_SNAPSHOT_PROOF=1
review=/var/tmp/review-continuity-root-recheck-9ac3de7a
new_helper=/var/tmp/lrs-continuity-root-identity-2026-11-16/helpers/lrs_vm-libtest-root-identity
held_helper=/var/tmp/lrs-continuity-root-repair-2026-11-16/helpers/lrs_vm-libtest-continuity-final
TMPDIR=$review/scratch LRS_CONTINUITY_P2_EVIDENCE=$review/proof "$new_helper" session::continuity_tests:: --nocapture --test-threads=1 > "$review/focused.log" 2>&1
TMPDIR=$review/scratch "$new_helper" session::observation_tests:: session::observation::tests::local_baseline session::edit_admission_tests::edit_negative_new_local_baseline_file_refused session::tests::review_absent_target_parent_retarget_refuses_before_publication session::tests::review_replaced_parent_directory_refuses_before_publication --nocapture --test-threads=1 > "$review/neighbours.log" 2>&1
# The individual invocations below were run separately, with these bindings.
TMPDIR=$review/root-probe-scratch gdb -q -batch -x "$review/root-replacement.gdb" "$new_helper" > "$review/root-replacement.log" 2>&1
TMPDIR=$review/post-admission-root-scratch gdb -q -batch -x "$review/post-admission-root.gdb" "$new_helper" > "$review/post-admission-root.log" 2>&1
for probe in head-probe owner-probe post-owner-probe before-commit-root; do
 TMPDIR=$review/$probe-scratch gdb -q -batch -x "$review/$probe.gdb" "$new_helper" > "$review/$probe.log" 2>&1
done
TMPDIR=$review/held-control/root-probe-scratch gdb -q -batch -x "$review/held-control/root-replacement.gdb" "$held_helper" > "$review/held-control/root-replacement.log" 2>&1
TMPDIR=$review/held-control/post-admission-root-scratch gdb -q -batch -x "$review/held-control/post-admission-root.gdb" "$held_helper" > "$review/held-control/post-admission-root.log" 2>&1
