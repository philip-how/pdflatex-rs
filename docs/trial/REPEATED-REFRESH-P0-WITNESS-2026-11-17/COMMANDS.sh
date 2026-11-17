#!/bin/sh
# Actual P0 witness verification. Exact committed source, canonical target,
# serial CARGO_INCREMENTAL=0, TMPDIR=/var/tmp, genuine format; no rebuild.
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
for name in \
  refresh_revision_witness_legal_shape_anchor_current_raw_and_overflow \
  refresh_ordinary_admission_carries_no_revision_witness \
  refresh_promoted_preamble_parentage_and_second_stage_refusal \
  refresh_derived_source_links_original_open_and_admitted_edit \
  refresh_green_stages_early_branch_promotes_and_selects_next_page \
  refresh_real_02010_early_stage_promote_late_selects_new_page \
  refresh_promoted_late_lookup_keeps_external_alias_provenance \
  refresh_staged_lifecycle_capacity_cancel_and_single_active
do
  run test --offline -j1 -p lrs-vm --lib "$name" -- --test-threads=1
done
