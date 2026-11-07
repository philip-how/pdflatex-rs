#!/usr/bin/env bash
# Regenerate docs/trial/PRIMITIVES.md from the pinned pdfTeX binary.
#
# Prerequisites:
#   - TeX Live 2026 / TinyTeX under ~/.TinyTeX
#   - python3 and network access for missing .spec/ sources
#   - the pinned corpus under bench/texbench/.cache/sources
#
# The bootstrap log is about 250 MB and the runtime logs about 100 MB; set
# TMPDIR to a filesystem with room if /tmp is small.
#
# Stages can be run separately while iterating:
#   python3 scripts/primitives/primitives.py probe
#   python3 scripts/primitives/primitives.py bootstrap
#   python3 scripts/primitives/primitives.py runtime --doc a
#   python3 scripts/primitives/primitives.py render

set -euo pipefail

cd "$(dirname "$0")/../.."
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:${PATH}"

exec python3 scripts/primitives/primitives.py all "$@"
