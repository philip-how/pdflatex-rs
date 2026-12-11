#!/usr/bin/env bash
# Compare pdfTeX's log with pdflatex-rs's log for one trace test.
#
#   scripts/vm-diff.sh file.tex
#
# Both engines run in separate temporary directories containing the test,
# prelude.tex and aux/.  The two logs are normalized and diffed; the exit
# status is 0 iff they are identical.  PDFLATEX_RS_BIN can point at another binary.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
TRACE="$ROOT/crates/pdflatex-rs/tests/trace"
NORMALIZE="$ROOT/scripts/vm-normalize.py"
ENGINE=${PDFLATEX_RS_BIN:-${LRS_VM:-"$ROOT/target/debug/pdflatex-rs"}}

export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"

if [ $# -ne 1 ]; then
    echo "usage: $0 file.tex" >&2
    exit 2
fi
tex=$1
[ -f "$tex" ] || { echo "error: no such file: $tex" >&2; exit 2; }
command -v pdftex >/dev/null || { echo "error: pdftex not found (TinyTeX?)" >&2; exit 2; }
[ -x "$ENGINE" ] || { echo "error: pdflatex-rs binary not found: $ENGINE" >&2; exit 2; }

if [ "$(head -n 1 "$tex")" = "%!format=latex" ]; then
    echo "skip: $tex needs the LaTeX format (runner skips it for now)" >&2
    exit 2
fi

base=$(basename "$tex")
name=${base%.tex}

prepare() {
    dir=$1
    # Match the trace runner: sibling .tex files may be \input helpers.
    for f in "$(dirname "$tex")"/*.tex; do
        cp "$f" "$dir/"$(basename "$f")
    done
    if [ -f "$TRACE/prelude.tex" ]; then
        cp "$TRACE/prelude.tex" "$dir/prelude.tex"
    fi
    if [ -d "$TRACE/aux" ]; then
        cp -R "$TRACE/aux" "$dir/aux"
    fi
}

pdf_tmp=$(mktemp -d "${TMPDIR:-/tmp}/pdflatex-rs-diff-pdf.XXXXXX")
vm_tmp=$(mktemp -d "${TMPDIR:-/tmp}/pdflatex-rs-diff-vm.XXXXXX")
trap 'rm -rf "$pdf_tmp" "$vm_tmp"' EXIT
prepare "$pdf_tmp"
prepare "$vm_tmp"

set +e
(cd "$pdf_tmp" && pdftex -ini -etex -interaction=nonstopmode "$base" >/dev/null 2>&1)
(cd "$vm_tmp" && "$ENGINE" -ini -etex -interaction=nonstopmode "$base" >/dev/null 2>&1)
set -e

if [ ! -f "$pdf_tmp/$name.log" ]; then
    echo "error: pdftex produced no log for $base" >&2
    exit 2
fi
if [ ! -f "$vm_tmp/$name.log" ]; then
    echo "error: pdflatex-rs produced no log for $base" >&2
    exit 2
fi

python3 "$NORMALIZE" <"$pdf_tmp/$name.log" >"$pdf_tmp/expected.log"
python3 "$NORMALIZE" <"$vm_tmp/$name.log" >"$vm_tmp/actual.log"

if diff -u --label "pdftex/$name.log" --label "pdflatex-rs/$name.log" \
        "$pdf_tmp/expected.log" "$vm_tmp/actual.log"; then
    :
else
    exit 1
fi

# A trace with a generated data file (e.g. \showstream) compares that file
# live against pdfTeX's output; the committed NAME.out is the regression
# copy used by the Rust runner.
if [ -f "$TRACE/$name.out" ]; then
    for engine in pdf vm; do
        if [ "$engine" = pdf ]; then
            dir=$pdf_tmp
        else
            dir=$vm_tmp
        fi
        if [ ! -f "$dir/$name.out" ]; then
            echo "error: $engine produced no $name.out" >&2
            exit 2
        fi
    done
    if ! cmp "$pdf_tmp/$name.out" "$vm_tmp/$name.out"; then
        echo "error: $name.out differs from pdfTeX" >&2
        exit 1
    fi
fi
exit 0
