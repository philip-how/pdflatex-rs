#!/usr/bin/env bash
set -eu
export PATH=/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C TMPDIR=/var/tmp
review_dir=/var/tmp/lrs-edit-lookup-repairs-2026-11-16/repro
helper=/var/tmp/lrs-edit-lookup-repairs-2026-11-16/helpers/lrs_vm-libtest-lookup-repair
for mode in stable-a stable-b bytechange retarget; do
  LRS_REVIEW_MODE=$mode gdb -q -batch -ex 'set pagination off' -ex "source $review_dir/late-probe.py" "$helper" > "$review_dir/late-$mode.log" 2>&1
done
for mode in absent appear present; do
  LRS_REVIEW_MODE=$mode TEXINPUTS="$review_dir/absence-$mode-search:" gdb -q -batch -ex 'set pagination off' -ex "source $review_dir/absence-probe.py" "$helper" > "$review_dir/absence-$mode.log" 2>&1
done
