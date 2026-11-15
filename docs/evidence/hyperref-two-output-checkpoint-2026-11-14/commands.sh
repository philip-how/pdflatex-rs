#!/usr/bin/env bash
# HISTORICAL: d80265c7 evidence commands (2026-11-15T02:47Z-02:54Z).
# The exact-source 3a3f4ab7 verification is in
# canonical-role-repair-2026-11-15/commands.sh.
set -euo pipefail
cd "$(dirname "$0")/../../.."

export PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
export CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS=1
export TMPDIR=/var/tmp
export CARGO_TARGET_DIR=/var/tmp/hyperref-feature-target
export LRS_CHECKPOINT_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export SOURCE_DATE_EPOCH=1763000000
export FORCE_SOURCE_DATE=1
export LRS_CHECKPOINT_EVIDENCE_ROOT="$PWD/docs/evidence/hyperref-two-output-checkpoint-2026-11-14/raw"
mkdir -p "$LRS_CHECKPOINT_EVIDENCE_ROOT"
# The final proof uses the normal process/test-thread stack.
unset RUST_MIN_STACK

cargo build -p lrs-vm --tests
BIN=""
for f in "$CARGO_TARGET_DIR"/debug/deps/lrs_vm-*; do
  case "$f" in *.d) continue;; esac
  if "$f" --list 2>/dev/null | grep 'checkpoint::tests::loaded_two_output' >/dev/null; then
    BIN="$f"
    break
  fi
done
test -n "$BIN"
echo "BIN=$BIN"

"$BIN" --exact checkpoint::tests::loaded_two_output_hyperref_first_and_second_pass_resume \
  --nocapture --test-threads=1 --ignored 2>&1 | tee "$LRS_CHECKPOINT_EVIDENCE_ROOT/primary-console.txt"
"$BIN" --exact checkpoint::tests::loaded_two_output_negatives_are_fail_closed \
  --nocapture --test-threads=1 --ignored 2>&1 | tee "$LRS_CHECKPOINT_EVIDENCE_ROOT/negatives-console.txt"
"$BIN" --exact checkpoint::tests::loaded_two_output_append_failures_retry_and_late_lookup_rollback \
  --nocapture --test-threads=1 --ignored 2>&1 | tee "$LRS_CHECKPOINT_EVIDENCE_ROOT/retry-console.txt"
"$BIN" --exact checkpoint::tests::loaded_two_output_outline_attr_is_owned_end_to_end \
  --nocapture --test-threads=1 --ignored 2>&1 | tee "$LRS_CHECKPOINT_EVIDENCE_ROOT/attr-console.txt"

for t in \
  loaded_format_article_independent_process_resume \
  loaded_edit_suffix_reuse_matches_clean_edited_rebuild \
  loaded_aux_second_pass_matches_clean_edited_rebuild \
  loaded_para_open_paragraph_second_pass_edit \
  loaded_pdf_shell_independent_process_resume
do
  "$BIN" --exact "checkpoint::tests::$t" --nocapture --test-threads=1 --ignored \
    | tee "$LRS_CHECKPOINT_EVIDENCE_ROOT/control-$t.txt"
done

cargo test -j1 -p lrs-vm -p lrs-kpse 2>&1 | tee "$LRS_CHECKPOINT_EVIDENCE_ROOT/full-suite.log"

sha256sum "$BIN" "$LRS_CHECKPOINT_FORMAT"
