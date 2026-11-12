#!/usr/bin/env bash
# Run the three smallest existing-corpus readiness repros with both engines.
# These are diagnostics for the dated report, not a replacement for texbench.
#
#   LRS_FMT=/path/to/pdflatex.lfmt ./run-repros.sh
#
# Optional: LRS_VM (default <repo>/target/release/lrs-vm),
#           OUT (default /tmp/lrs-corpus-readiness-repro).
set -u

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
VM="${LRS_VM:-$ROOT/target/release/lrs-vm}"
FMT="${LRS_FMT:-$ROOT/target/release/latex.lfmt}"
OUT="${OUT:-/tmp/lrs-corpus-readiness-repro}"

export PATH="$HOME/.TinyTeX/bin/x86_64-linux:$PATH"
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C
export openin_any=p openout_any=p

if [ ! -x "$VM" ]; then
  echo "missing candidate: $VM" >&2
  exit 2
fi
if [ ! -f "$FMT" ]; then
  echo "missing format: set LRS_FMT to the supplied .lfmt" >&2
  exit 2
fi

rm -rf "$OUT"
mkdir -p "$OUT"

run_case() {
  local name="$1" main="$2"
  local dir="$OUT/$name"
  mkdir -p "$dir/ref" "$dir/cand"

  ( cd "$dir/ref" && timeout 120 pdflatex -no-shell-escape \
      -interaction=nonstopmode -halt-on-error -file-line-error \
      "$HERE/$name/$main" > pass1.log 2>&1 )
  local ref_status=$?

  ( cd "$dir/cand" && timeout 120 "$VM" "-fmt=$FMT" \
      -interaction=nonstopmode "$HERE/$name/$main" > pass1.log 2>&1 )
  local cand_status=$?

  echo "=== $name"
  echo "reference exit: $ref_status"
  echo "candidate exit: $cand_status"
  echo "reference log: $dir/ref/pass1.log"
  echo "candidate log: $dir/cand/pass1.log"
  return 0
}

extract_text() {
  local pdf="$1"
  if [ ! -f "$pdf" ]; then
    echo "(no PDF)"
  elif command -v pdftotext >/dev/null 2>&1; then
    pdftotext "$pdf" - 2>/dev/null | head -3
  else
    python3 - "$pdf" <<'PY' 2>/dev/null || echo "(no text extractor)"
import sys, fitz
print(fitz.open(sys.argv[1])[0].get_text(), end="")
PY
  fi
}

run_case 01-times-vf hello.tex
echo "reference text:"; extract_text "$OUT/01-times-vf/ref/hello.pdf"
echo "candidate text:"; extract_text "$OUT/01-times-vf/cand/hello.pdf"
grep -m1 '\*\*\* (lrs-vm' "$OUT/01-times-vf/cand/pass1.log" || true

run_case 02-source-date date.tex
echo "reference text:"; extract_text "$OUT/02-source-date/ref/date.pdf"
echo "candidate text:"; extract_text "$OUT/02-source-date/cand/date.pdf"

run_case 03-shor-array array.tex
echo "first candidate errors:"
grep -m5 '^! ' "$OUT/03-shor-array/cand/pass1.log" || true

echo
echo "Artifacts under: $OUT"
echo "Expected readiness outcomes:"
echo "  01-times-vf: reference 0, candidate 1, missing ptmr7t map face"
echo "  02-source-date: both 0, dates January 1, 2000 vs November 13, 2026"
echo "  03-shor-array: reference 0, candidate 1, \\vrule-in-math-mode errors"
