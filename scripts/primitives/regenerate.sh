#!/usr/bin/env bash
# Regenerate docs/trial/PRIMITIVES.md from the pinned pdfTeX binary.
#
# Prerequisites:
#   - TeX Live 2026 / TinyTeX under ~/.TinyTeX
#   - python3, curl/urllib network access for missing .spec/ sources
#   - the eight-paper corpus under /tmp/texbench/test-latex/.cache/sources
#     (optional; a and b are still measured if it is absent)
#
# The bootstrap log is roughly 250 MB and the runtime logs roughly 100 MB;
# set TMPDIR to a filesystem with space if /tmp is small.

set -euo pipefail

cd "$(dirname "$0")/../.."
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:${PATH}"

exec python3 scripts/primitives/primitives.py "$@"
