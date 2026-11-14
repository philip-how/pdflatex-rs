#!/bin/sh
# Commands used for the manager repair. The retained red helper contains
# fc2b56bb production with the new regression tests; it is never rebuilt here.
set -eu
export PATH="/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp CARGO_INCREMENTAL=0
export SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C
export LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/v9-state-repair-2026-11-14/green-evidence
export CARGO_TARGET_DIR=/var/tmp/v9-state-repair-target
ARTIFACTS=/var/tmp/v9-state-repair-2026-11-14
BIN="$CARGO_TARGET_DIR/debug/deps/lrs_vm-a7deaa6d1f4f3644"
FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export LRS_CHECKPOINT_FORMAT="$FORMAT"

# New tests on old production: both exit 101 as recorded in red-results.json.
# Run manually in a separate evidence root if desired; these are expected RED.
# "$ARTIFACTS/baseline-test-helper" --exact checkpoint::loaded_para::payload_tests::paragraph_payloads_reject_pdf_stores_and_caches --nocapture --test-threads=1
# "$ARTIFACTS/baseline-test-helper" --exact checkpoint::tests::loaded_para_negatives_are_fail_closed --ignored --nocapture --test-threads=1

cargo test -j1 -p lrs-vm --lib --no-run > "$ARTIFACTS/build-green.log" 2>&1
"$BIN" --exact checkpoint::loaded_para::payload_tests::paragraph_payloads_reject_pdf_stores_and_caches --nocapture --test-threads=1 > "$ARTIFACTS/green-unit.log" 2>&1
"$BIN" checkpoint::tests::loaded_ --ignored --nocapture --test-threads=1 > "$ARTIFACTS/green-loaded.log" 2>&1
cargo test -j1 -p lrs-vm -p lrs-kpse > "$ARTIFACTS/green-full-suite.log" 2>&1
