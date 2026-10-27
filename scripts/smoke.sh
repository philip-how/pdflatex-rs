#!/bin/sh
# Build the examples and validate them with the system PDF tools.
set -eu
here="$(cd "$(dirname "$0")/.." && pwd)"
bin="${LRS_BIN:-$here/target/release/lrs}"
[ -x "$bin" ] || { echo "build $bin first (cargo build --release)" >&2; exit 1; }
out="${TMPDIR:-/tmp}/loom-smoke"
mkdir -p "$out"
for f in "$here"/examples/*.tex; do
    name="$(basename "$f" .tex)"
    "$bin" build "$f" -o "$out/$name.pdf" >/dev/null
    pdfinfo "$out/$name.pdf" >/dev/null
    if command -v pdftotext >/dev/null 2>&1; then
        pdftotext "$out/$name.pdf" - >/dev/null
    fi
    if command -v gs >/dev/null 2>&1; then
        gs -q -dNOPAUSE -dBATCH -sDEVICE=nullpage "$out/$name.pdf" >/dev/null 2>&1
    fi
    echo "ok $name -> $out/$name.pdf"
done
