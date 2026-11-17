#!/bin/sh
# Actual focused commands, source beed3fc5. Run from the feature checkout.
set -eu
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
run() {
  CARGO_INCREMENTAL=0 CARGO_TARGET_DIR="$TARGET" TMPDIR=/var/tmp \
    CARGO_BUILD_JOBS=1 cargo test -p lrs-vm --lib --offline "$@"
}
run 'session::observation_tests'
run 'session::edit_admission_tests'
run 'session::continuity_tests'
run 'session::tests::raw_utilities_cover_missing_zero_length_source_and_ranges'
run 'session::tests::imported_pdf_stat_and_reread_between_attempts'
# Frozen helper representative proofs (no recompilation):
H=/var/tmp/lrs-field-sensitive-p2-2026-11-17/helpers/lrs_vm-field-sensitive-p2
LRS_CONTINUITY_P2_EVIDENCE=/var/tmp/lrs-field-sensitive-p2-2026-11-17/evidence/normal-aux \
  "$H" --exact session::continuity_tests::continuity_field_sensitive_normal_aux_c_p0_e1_e2
LRS_CONTINUITY_P2_EVIDENCE=/var/tmp/lrs-field-sensitive-p2-2026-11-17/evidence/real-02010 \
  "$H" --exact session::continuity_tests::continuity_field_sensitive_real_article_02010_control
