#!/usr/bin/env bash
set -euo pipefail

ROOT=/home/philip/.t3/worktrees/latex-rs/t3-44a65405-255dcb858b50cbe2
EVID="$ROOT/docs/evidence/pdf-shell-checkpoint-2026-11-14"
FORMAT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
export PATH=/home/philip/.cargo/bin:/home/philip/.TinyTeX/bin/x86_64-linux:$PATH
export CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS=1
export TMPDIR=/var/tmp
export CARGO_TARGET_DIR=/var/tmp/v10-pdf-shell-target
export LRS_CHECKPOINT_FORMAT="$FORMAT"

cd "$ROOT"

# Focused unit tests.
cargo test -j1 -p lrs-vm --lib loaded_pdf::unit_tests \
  > "$EVID/raw/unit-console.txt" 2>&1

# Independent-process positive proof and semantic/retry/rollback negatives.
export LRS_CHECKPOINT_EVIDENCE_ROOT="$EVID"
cargo test -j1 -p lrs-vm --lib loaded_pdf_shell_independent_process_resume \
  -- --ignored --nocapture --test-threads=1 > "$EVID/raw/positive-console.txt" 2>&1
cargo test -j1 -p lrs-vm --lib loaded_pdf_shell_negatives_and_retry_are_fail_closed \
  -- --ignored --nocapture --test-threads=1 > "$EVID/raw/negative-console.txt" 2>&1

# Affected retained controls, each once.
LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/v10-retained-controls \
  cargo test -j1 -p lrs-vm --lib loaded_format_article_independent_process_resume \
  -- --ignored --nocapture --test-threads=1 > "$EVID/raw/retained-v6-console.txt" 2>&1
LRS_CHECKPOINT_EVIDENCE_ROOT=/var/tmp/v10-retained-controls \
  cargo test -j1 -p lrs-vm --lib loaded_para_open_paragraph_second_pass_edit \
  -- --ignored --nocapture --test-threads=1 > "$EVID/raw/retained-v9-console.txt" 2>&1

# One final native suite.  Unset the evidence root so ordinary test roots do
# not leak into this evidence directory.
unset LRS_CHECKPOINT_EVIDENCE_ROOT
cargo test -j1 -p lrs-vm -p lrs-kpse > "$EVID/raw/full-suite.log" 2>&1

# Self-excluding evidence manifest.
cd "$EVID"
find . -type f ! -name MANIFEST.sha256 -print0 \
  | sort -z | xargs -0 sha256sum > MANIFEST.sha256
