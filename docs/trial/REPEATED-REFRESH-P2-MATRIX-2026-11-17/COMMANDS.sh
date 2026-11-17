#!/bin/sh
# Actual P2 verification on exact committed source 41cc4554.
# Canonical target, serial CARGO_INCREMENTAL=0, TMPDIR=/var/tmp, genuine format.
set -eu
run() {
  env -u RUST_MIN_STACK PATH=/home/philip/.cargo/bin:$PATH \
    CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target \
    CARGO_INCREMENTAL=0 TMPDIR=/var/tmp \
    LRS_SESSION_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt \
    cargo "$@"
}
run test --offline -j1 -p lrs-vm --no-run
run test --offline -j1 -p lrs-vm --lib -- --list > test-list.txt
export LRS_REFRESH_EVIDENCE_ROOT=/var/tmp/lrs-refresh-p2-final5-2026-11-17
run test --offline -j1 -p lrs-vm --lib session::refresh_tests -- --test-threads=1
run test --offline -j1 -p lrs-vm --lib session::retention_tests -- --test-threads=1
for f in refresh_closure_tests field_sensitive_scalar raw_digest_and_range_reads \
  enabled_size_and_date_seams_keep_full_stat_unchanged \
  field_sensitive_pdf_import_identity_keeps_full_stat \
  field_sensitive_size_and_date_probes_record_actual_scalar_results
do
  run test --offline -j1 -p lrs-vm --lib "$f" -- --test-threads=1
done
python3 verify_p2_evidence.py "$LRS_REFRESH_EVIDENCE_ROOT"
