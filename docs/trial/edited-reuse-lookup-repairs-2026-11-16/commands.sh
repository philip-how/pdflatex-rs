#!/usr/bin/env bash
set -euo pipefail
export PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
export CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LRS_SNAPSHOT_PROOF=1
# Root ran the focused module and one final full suite on source1c1e5845.
cargo test -j1 -p lrs-vm --lib session::edit_admission_tests:: -- --nocapture --test-threads=1
cargo test -j1 -p lrs-vm -p lrs-kpse -- --test-threads=1
# Frozen normal-stack final helper; no build needed for independent recheck.
/var/tmp/lrs-edit-lookup-repairs-2026-11-16/helpers/lrs_vm-libtest-lookup-repair --list
bash /var/tmp/lrs-edit-lookup-repairs-2026-11-16/repro/run-probes.sh
