#!/bin/sh
# Reproduce the V12 positive and negative independent-process proofs using the
# frozen libtest executable and the retained genuine format.  Does not build,
# does not touch the canonical target, and writes evidence outside git.
set -eu

EXE=${EXE:-/var/tmp/hyperref-suffix-edit-v12-2026-11-15/frozen/helpers/lrs_vm-libtest-v12-bf1831eb}
FORMAT=${FORMAT:-$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt}
ROOT=${ROOT:-/var/tmp/hyperref-suffix-edit-v12-2026-11-15}

export LRS_CHECKPOINT_FORMAT="$FORMAT"
export LRS_CHECKPOINT_EVIDENCE_ROOT="$ROOT"
export SOURCE_DATE_EPOCH=1763000000
export FORCE_SOURCE_DATE=1

"$EXE" --exact checkpoint::tests::loaded_two_output_edit_suffix_reuse_matches_clean_edited_pass2 \
  --ignored --nocapture --test-threads=1
"$EXE" --exact checkpoint::tests::loaded_two_output_edit_negatives_are_fail_closed \
  --ignored --nocapture --test-threads=1
