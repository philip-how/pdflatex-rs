#!/usr/bin/env bash
# Generate expected .log files for the pdflatex-rs trace corpus.
#
#   scripts/vm-oracle.sh [file.tex ...]
#
# With no arguments every crates/pdflatex-rs/tests/trace/*.tex except prelude.tex
# is processed.  Each test runs in its own temporary directory (the test,
# prelude.tex and aux/ are copied there), the pdfTeX log is normalized with
# scripts/vm-normalize.py, and NAME.log is written next to NAME.tex.
#
# A test whose first line is exactly `%!format=latex' runs under pdflatex
# instead of `pdftex -ini -etex'.  The marker is also the signal for the
# Rust test runner to skip that test until the .lfmt format exists.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
TRACE="$ROOT/crates/pdflatex-rs/tests/trace"
NORMALIZE="$ROOT/scripts/vm-normalize.py"

export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"

command -v pdftex >/dev/null || { echo "error: pdftex not found (TinyTeX?)" >&2; exit 1; }
command -v pdflatex >/dev/null || { echo "error: pdflatex not found (TinyTeX?)" >&2; exit 1; }
command -v python3 >/dev/null || { echo "error: python3 not found" >&2; exit 1; }

files=("$@")
if [ ${#files[@]} -eq 0 ]; then
    shopt -s nullglob
    for f in "$TRACE"/*.tex; do
        [ "$(basename "$f")" = prelude.tex ] && continue
        files+=("$f")
    done
fi
if [ ${#files[@]} -eq 0 ]; then
    echo "error: no tests found in $TRACE" >&2
    exit 1
fi

for tex in "${files[@]}"; do
    if [ ! -f "$tex" ]; then
        echo "error: no such file: $tex" >&2
        exit 1
    fi

    dir=$(cd "$(dirname "$tex")" && pwd)
    base=$(basename "$tex")
    name=${base%.tex}
    out="$dir/$name.log"
    format=initex
    max_print=""
    first_line=$(head -n 1 "$tex")
    if [ "$first_line" = "%!format=latex" ]; then
        format=latex
    fi
    case "$first_line" in
        %!max-print-line=*) max_print=${first_line#%!max-print-line=} ;;
    esac

    tmp=$(mktemp -d "${TMPDIR:-/tmp}/pdflatex-rs-oracle.XXXXXX")
    trap 'rm -rf "$tmp"' EXIT
    # Copy every sibling .tex: traces may \input helper files from the same
    # directory, and the Rust runner does the same.
    for f in "$dir"/*.tex; do
        cp "$f" "$tmp/"$(basename "$f")
    done
    if [ -f "$TRACE/prelude.tex" ]; then
        cp "$TRACE/prelude.tex" "$tmp/prelude.tex"
    fi
    if [ -d "$TRACE/aux" ]; then
        cp -R "$TRACE/aux" "$tmp/aux"
    fi

    if [ -n "$max_print" ]; then
        export max_print_line="$max_print"
    fi
    if [ "$format" = latex ]; then
        (cd "$tmp" && pdflatex -interaction=nonstopmode "$base" >/dev/null 2>&1) || true
    else
        (cd "$tmp" && pdftex -ini -etex -interaction=nonstopmode "$base" >/dev/null 2>&1) || true
    fi
    unset max_print_line

    log="$tmp/$name.log"
    if [ ! -f "$log" ]; then
        echo "error: $base produced no log (format: $format)" >&2
        rm -rf "$tmp"
        exit 1
    fi
    python3 "$NORMALIZE" <"$log" >"$out"
    # A trace whose only evidence is a generated data file can name it
    # NAME.out; it is compared byte-for-byte by the Rust runner.
    if [ -f "$tmp/$name.out" ]; then
        cp "$tmp/$name.out" "$dir/$name.out"
    fi
    printf '%-45s %s\n' "$name.log" "$format"
    rm -rf "$tmp"
    trap - EXIT
done
