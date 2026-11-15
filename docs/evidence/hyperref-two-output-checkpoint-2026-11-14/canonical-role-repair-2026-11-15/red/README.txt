Runtime RED procedure (old production, new tests)

1. Start from exact 3a3f4ab7 in the own checkout.
2. Temporarily restore only the production files from d80265c7:
     git show d80265c7:crates/lrs-vm/src/eqtb.rs \
       > crates/lrs-vm/src/eqtb.rs
     git show d80265c7:crates/lrs-vm/src/checkpoint/loaded_two_output.rs \
       > crates/lrs-vm/src/checkpoint/loaded_two_output.rs
   Keep crates/lrs-vm/src/checkpoint/tests.rs from 3a3f4ab7.
3. Build in the own target with CARGO_INCREMENTAL=0, CARGO_BUILD_JOBS=1,
   TMPDIR=/var/tmp, RUST_MIN_STACK unset.
4. Save the old-code helper outside the target before rebuilding:
     /var/tmp/hyperref-canonical-role-2026-11-15/helpers/lrs_vm-red-d80265c7-old-source
     90911016 B
     SHA-256 cdff24e6361e522328597a9c48787008fbdd063c54ba18976170111a31fb1667
5. Run the new negative process test with the retained format:
     BIN=.../lrs_vm-red-d80265c7-old-source
     "$BIN" --exact checkpoint::tests::loaded_two_output_negatives_are_fail_closed \
       --nocapture --test-threads=1 --ignored
   The pass-1 renamed-register retarget is accepted (exit 0), the new test
   fails expecting exit 40, and the output divergence is in divergence/.
6. Restore exact 3a3f4ab7:
     git restore --source=HEAD -- crates/lrs-vm/src/eqtb.rs \
       crates/lrs-vm/src/checkpoint/loaded_two_output.rs
   Rebuild; the final helper is byte-identical to the pre-RED helper.

RED result: RED_EXIT=101; PDF/aux native-equal; .out 0 B vs native 251 B;
log preserves \@outlinefile=\write3 and contains the two \BOOKMARK lines.
