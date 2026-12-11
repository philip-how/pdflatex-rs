#!/usr/bin/env bash
# Regenerate the committed PDF oracles used by crates/pdflatex-rs/tests/pdf_shipout.rs.
#
# The oracle is the pinned pdfTeX 3.141592653-2.6-1.40.29 from TinyTeX.  Every
# fixture is run with the same explicit source/options as the Rust test:
#
#   pdftex -ini -etex -interaction=nonstopmode NAME.tex
#
# Tests never invoke pdfTeX; they compare against the committed PDFs in
# crates/pdflatex-rs/tests/pdf/oracle/.  Accept non-zero pdfTeX exit status only if
# the expected PDF was still written (some fixtures intentionally exercise
# recoverable TeX diagnostics).
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
PDFDIR="$ROOT/crates/pdflatex-rs/tests/pdf"
ORACLE="$PDFDIR/oracle"
PRELUDE="$ROOT/crates/pdflatex-rs/tests/trace/prelude.tex"
export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"

command -v pdftex >/dev/null || { echo "error: pdftex not found" >&2; exit 2; }
pdftex --version | grep -q '1\.40\.29' || {
    echo "error: oracle must be pdfTeX 1.40.29" >&2
    exit 2
}
mkdir -p "$ORACLE"

files=("$@")
if [ ${#files[@]} -eq 0 ]; then
    shopt -s nullglob
    for f in "$PDFDIR"/*.tex; do files+=("$f"); done
fi

for tex in "${files[@]}"; do
    [ -f "$tex" ] || { echo "error: no such fixture: $tex" >&2; exit 2; }
    base=$(basename "$tex")
    name=${base%.tex}
    tmp=$(mktemp -d "${TMPDIR:-/tmp}/pdflatex-rs-pdf-oracle.XXXXXX")
    trap 'rm -rf "$tmp"' EXIT
    cp "$PRELUDE" "$tmp/prelude.tex"
    cp "$tex" "$tmp/$base"
    if [ -d "$PDFDIR/assets" ]; then
        cp -a "$PDFDIR/assets/." "$tmp/"
    fi
    if [ -d "$PDFDIR/$name.d" ]; then
        cp -a "$PDFDIR/$name.d/." "$tmp/"
    fi
    env_args=()
    if [ -f "$PDFDIR/$name.env" ]; then
        while IFS='=' read -r key value; do
            [ -n "$key" ] || continue
            case "$key" in \#*) continue ;; esac
            env_args+=("$key=$value")
        done <"$PDFDIR/$name.env"
    fi
    (cd "$tmp" && env "${env_args[@]}" pdftex -ini -etex -interaction=nonstopmode "$base" >/dev/null 2>&1) || true
    if [ ! -s "$tmp/$name.pdf" ]; then
        echo "error: pdfTeX produced no $name.pdf" >&2
        tail -40 "$tmp/$name.log" >&2 || true
        exit 1
    fi
    cp "$tmp/$name.pdf" "$ORACLE/$name.pdf"
    echo "oracle: $name.pdf"
    rm -rf "$tmp"
    trap - EXIT
done
