#!/usr/bin/env bash
# Regenerate crates/pdflatex-rs/tests/hyphenation-en-us.tsv from pdfTeX.
#
# The oracle loads the hyph-utf8 American English pattern file the way
# LaTeX's hyphen.cfg/language.dat does for `usenglishmax': language.dat
# names `loadhyph-en-us.tex', which \inputs `hyph-en-us.tex'.  It sets
# LaTeX's \lefthyphenmin=2 \righthyphenmin=3, and asks \showhyphens for
# each word in tests/hyphenation-words.txt.  The TSV records the word,
# pdfTeX's hyphenated form and the hyphen positions (the number of letters
# before each hyphen, 1-based).
#
#   scripts/vm-hyph-oracle.sh [output.tsv]
#
# This script is the test oracle only; pdflatex-rs never invokes pdfTeX.

set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
WORDS="$ROOT/crates/pdflatex-rs/tests/hyphenation-words.txt"
OUT=${1:-"$ROOT/crates/pdflatex-rs/tests/hyphenation-en-us.tsv"}

export PATH="$HOME/.TinyTeX/bin/x86_64-linux:${PATH}"
command -v pdftex >/dev/null || { echo "error: pdftex not found (TinyTeX?)" >&2; exit 1; }
command -v kpsewhich >/dev/null || { echo "error: kpsewhich not found (TinyTeX?)" >&2; exit 1; }

patterns=$(kpsewhich hyph-en-us.tex)
[ -n "$patterns" ] || { echo "error: hyph-en-us.tex not found" >&2; exit 1; }
loader=$(kpsewhich loadhyph-en-us.tex)
[ -n "$loader" ] || { echo "error: loadhyph-en-us.tex not found" >&2; exit 1; }

tmp=$(mktemp -d "${TMPDIR:-/tmp}/pdflatex-rs-hyph.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
cp "$patterns" "$tmp/hyph-en-us.tex"
cp "$loader" "$tmp/loadhyph-en-us.tex"
cp "$WORDS" "$tmp/words.txt"

{
    cat <<'EOF'
\catcode`\{=1 \catcode`\}=2 \catcode`\#=6
\font\tenrm=cmr10
\skip0=0pt
\def\showhyphens#1{\setbox0\vbox{\parfillskip=\skip0\hsize=16383.99999pt\tenrm
  \pretolerance=-1 \tolerance=-1 \hbadness=0 \showboxdepth=0\ #1}}
\showboxbreadth=1000 \showboxdepth=1000
\lefthyphenmin=2 \righthyphenmin=3
\input loadhyph-en-us.tex
EOF
    n=0
    while IFS= read -r word; do
        [ -n "$word" ] || continue
        n=$((n + 1))
        printf '\\message{@@%d}\\showhyphens{%s}\n' "$n" "$word"
    done <"$WORDS"
    printf '\\end\n'
} >"$tmp/oracle.tex"

(cd "$tmp" && pdftex -ini -etex -interaction=nonstopmode oracle.tex >/dev/null 2>&1) || true
[ -f "$tmp/oracle.log" ] || { echo "error: pdftex produced no log" >&2; exit 1; }

python3 - "$tmp/oracle.log" "$WORDS" "$OUT" <<'PY'
import re
import sys

log_path, words_path, out_path = sys.argv[1:]
words = [w for w in open(words_path, encoding="utf-8").read().split() if w]
lines = open(log_path, encoding="utf-8", errors="replace").read().splitlines()

blocks = {}
i = 0
while i < len(lines):
    line = lines[i]
    marker = re.search(r"@@(\d+)", line)
    if marker:
        n = int(marker.group(1))
        # Find the start of the box display.
        i += 1
        while i < len(lines) and not lines[i].startswith("[] "):
            i += 1
        if i >= len(lines):
            break
        chunk = []
        first = lines[i]
        chunk.append(first[3:])
        i += 1
        while i < len(lines) and lines[i].strip():
            chunk.append(lines[i])
            i += 1
        pieces = [part.strip().removeprefix("\\tenrm").strip() for part in chunk]
        blocks[n] = pieces
        continue
    i += 1

rows = []
bad = []
for n, word in enumerate(words, 1):
    pieces = blocks.get(n)
    if pieces is None:
        bad.append(f"{word}: no \\showhyphens block")
        continue
    plain = "".join(pieces)
    if plain != word:
        bad.append(f"{word}: pdfTeX showed {pieces!r}")
        continue
    # Each line of the depth-zero box display is one pre-break fragment, so
    # its end is a hyphen position.  (These words are far shorter than the
    # showbox line width, so wrapping never creates a false fragment.)
    positions = []
    seen = 0
    for piece in pieces[:-1]:
        seen += len(piece)
        positions.append(seen)
    shown = "-".join(pieces)
    rows.append((word, shown, ",".join(str(p) for p in positions)))

if bad:
    print("oracle parse failures:", file=sys.stderr)
    for line in bad:
        print("  " + line, file=sys.stderr)
    sys.exit(1)

with open(out_path, "w", encoding="utf-8") as fh:
    fh.write("# word\thyphenated by pdfTeX (hyph-en-us, \\lefthyphenmin=2, \\righthyphenmin=3)\thyphen positions\n")
    for word, shown, positions in rows:
        fh.write(f"{word}\t{shown}\t{positions}\n")
print(f"wrote {out_path} ({len(rows)} words)")
PY
