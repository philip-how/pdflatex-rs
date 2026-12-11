#!/usr/bin/env bash
# Regenerate docs/trial/PRIMITIVES.md.
#
# The default mode is cheap and offline: it re-renders the table from the
# committed measurement artifacts under docs/trial/primitives/ and fills the
# `status` column from `pdflatex-rs --list-primitives`.  It never runs pdfTeX, so
# it is safe to run after every primitive implementation:
#
#   bash scripts/primitives/regenerate.sh          # render + status
#
# The expensive measurement stages remain available (they rewrite the TSV/JSON
# evidence and then render).  Set TMPDIR to a filesystem with room: the
# bootstrap log is about 250 MB and the runtime logs about 100 MB.
#
#   bash scripts/primitives/regenerate.sh probe
#   bash scripts/primitives/regenerate.sh bootstrap
#   bash scripts/primitives/regenerate.sh runtime --doc a
#   bash scripts/primitives/regenerate.sh all
#
# PDFLATEX_RS_BIN may point at another pdflatex-rs binary for the status column.

set -euo pipefail

cd "$(dirname "$0")/../.."
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:${PATH}"

mode=${1:-render}
case "$mode" in
    render|status)
        cargo build --quiet -p pdflatex-rs
        exec python3 scripts/primitives/primitives.py render
        ;;
    probe|bootstrap|runtime|all)
        exec python3 scripts/primitives/primitives.py "$@"
        ;;
    *)
        echo "usage: $0 [render|probe|bootstrap|runtime|all]" >&2
        exit 2
        ;;
esac
