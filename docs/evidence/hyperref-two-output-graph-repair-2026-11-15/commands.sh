#!/usr/bin/env bash
# Verification commands for the V11 destination/outline graph repair.
# Run from this worktree; output paths are the retained evidence run paths.
set -euo pipefail
cd "$(dirname "$0")/../../../.."

export PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
export CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS=1
export TMPDIR=/var/tmp
export CARGO_TARGET_DIR=/var/tmp/hyperref-canonical-role-2026-11-15/target
export LRS_CHECKPOINT_FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export SOURCE_DATE_EPOCH=1763000000
export FORCE_SOURCE_DATE=1
export LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/hyperref-graph-repair-2026-11-15/green-evidence
unset RUST_MIN_STACK

# Exact source identity.
git rev-parse HEAD
git rev-parse HEAD^{tree}
git rev-parse HEAD:crates
git status --porcelain=v1

# Build and save a distinct helper (do not overwrite retained helpers).
cargo build -p lrs-vm --tests 2>&1 | tee /var/tmp/hyperref-graph-repair-2026-11-15/raw/build.log
cp -p /var/tmp/hyperref-canonical-role-2026-11-15/target/debug/deps/lrs_vm-a7deaa6d1f4f3644 \
  /var/tmp/hyperref-graph-repair-2026-11-15/helpers/lrs_vm-graph-0e4502b4
sha256sum /var/tmp/hyperref-graph-repair-2026-11-15/helpers/lrs_vm-graph-0e4502b4 \
  /var/tmp/hyperref-canonical-role-2026-11-15/helpers/lrs_vm-final-3a3f4ab7 \
  /home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt \
  | tee /var/tmp/hyperref-graph-repair-2026-11-15/raw/helper-hashes.txt

# One normal library unit run (covers both new units and affected old units).
cargo test -j1 -p lrs-vm --lib 2>&1 | tee /var/tmp/hyperref-graph-repair-2026-11-15/raw/lib-unit-tests.log

BIN=/var/tmp/hyperref-graph-repair-2026-11-15/helpers/lrs_vm-graph-0e4502b4
OUT=/var/tmp/hyperref-graph-repair-2026-11-15/raw

# Four focused ignored V11 tests, once, on the retained genuine format.
for t in \
  loaded_two_output_hyperref_first_and_second_pass_resume \
  loaded_two_output_negatives_are_fail_closed \
  loaded_two_output_append_failures_retry_and_late_lookup_rollback \
  loaded_two_output_outline_attr_is_owned_end_to_end
do
  "$BIN" --exact "checkpoint::tests::$t" --nocapture --test-threads=1 --ignored \
    2>&1 | tee "$OUT/$t.txt"
done

# Five affected V6-V10 positives, once.
for t in \
  loaded_format_article_independent_process_resume \
  loaded_edit_suffix_reuse_matches_clean_edited_rebuild \
  loaded_aux_second_pass_matches_clean_edited_rebuild \
  loaded_para_open_paragraph_second_pass_edit \
  loaded_pdf_shell_independent_process_resume
do
  "$BIN" --exact "checkpoint::tests::$t" --nocapture --test-threads=1 --ignored \
    2>&1 | tee "$OUT/control-$t.txt"
done

# Independent byte-equality and PDF-semantics parsing of the fresh positives.
python3 /var/tmp/hyperref-graph-repair-2026-11-15/raw/positive-bytes.py \
  2>&1 | tee /var/tmp/hyperref-graph-repair-2026-11-15/raw/positive-bytes.log

# Exact reviewer mutators on the fresh pass-2 capsule; new-helper refusal and
# retained old-helper acceptance in the genuine bound job directory.
python3 /var/tmp/hyperref-graph-repair-2026-11-15/raw/mutation-runs.py \
  2>&1 | tee /var/tmp/hyperref-graph-repair-2026-11-15/raw/mutation-runs.log

# Preserved old evidence manifests and reviewer originals.
(cd docs/evidence/hyperref-two-output-checkpoint-2026-11-14 && sha256sum -c MANIFEST.sha256)
(cd docs/evidence/hyperref-two-output-checkpoint-2026-11-14/canonical-role-repair-2026-11-15 && sha256sum -c MANIFEST.sha256)
(cd /var/tmp/review-v11-ed05c697 && sha256sum -c SHA256SUMS)

# Self-excluded manifest and fresh-archive verification after the evidence commit.
(cd docs/evidence/hyperref-two-output-graph-repair-2026-11-15 && \
  find . -type f ! -name MANIFEST.sha256 -print0 | sort -z | xargs -0 sha256sum > MANIFEST.sha256)
rm -rf /var/tmp/hyperref-graph-repair-2026-11-15/archive-verify
mkdir -p /var/tmp/hyperref-graph-repair-2026-11-15/archive-verify
git archive HEAD | tar -x -C /var/tmp/hyperref-graph-repair-2026-11-15/archive-verify
(cd /var/tmp/hyperref-graph-repair-2026-11-15/archive-verify/docs/evidence/hyperref-two-output-graph-repair-2026-11-15 && \
  sha256sum -c MANIFEST.sha256)
