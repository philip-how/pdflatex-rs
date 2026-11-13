#!/usr/bin/env bash
# Exact commands used for the bounded 2611.14162 investigation.
# Run from the feature worktree root. No command was run through a shell
# escape inside the engine; -no-shell-escape is explicit.
set -euo pipefail

export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800
export FORCE_SOURCE_DATE=1
export TZ=UTC
export LC_ALL=C

# Full required source test suites (541 passed / 0 failed / 21 ignored).
# New focused test is RED without the fix and GREEN with it.
cargo test -p lrs-vm --lib pre_display
cargo test -p lrs-vm -p lrs-kpse --offline

# Build the feature binary (do not overwrite the retained baseline binary).
cargo build -p lrs-vm --offline

# Exact source-only paper replay: two locked passes, no external tools,
# every-pass auxiliary bytes retained by the report-local script.
python3 docs/trial/stage4-14162-vertical-link-residual-2026-11-13/replay_14162.py

# Immutable reference-intake and pilot raw manifests (both must pass).
(cd "$HOME/.cache/latex-rs-build-tmp/corpus-stage4-arxiv-2026-11-13" \
  && sha256sum -c logs/raw-sha256.txt >/dev/null)
(cd "$HOME/.cache/latex-rs-build-tmp/corpus-stage4-native-pilot-2026-11-13" \
  && sha256sum -c raw-sha256.txt >/dev/null)

# Retained hashes (must remain):
sha256sum \
  "$HOME/.t3/worktrees/latex-rs/t3-4570e39a/target/debug/lrs-vm" \
  "$HOME/.cache/latex-rs-build-tmp/letterspacing-identity-fix-2026-11-13/pdflatex.lfmt" \
  target/debug/lrs-vm
