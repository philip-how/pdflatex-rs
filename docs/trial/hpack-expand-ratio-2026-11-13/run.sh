#!/usr/bin/env bash
# Minimal near-tie reproduction for the pdfTeX `cal_expand_ratio` early return.
#
# This is a diagnostic, NOT acceptance evidence.  It pins one paragraph line
# to the engine's own natural width minus 55sp through \parshape.  With
# microtype expansion enabled, the integer expansion ratio at that excess is
# zero; pdfTeX returns the first pack before setting the box's glue fields,
# while the pre-fix engine stored a shrinking glue set for the 55sp excess.
#
# Usage:
#   ./run.sh /path/to/reference/pdflatex /path/to/lrs-vm /path/to/pdflatex.lfmt
#
# The reference binary may be the installed oracle; the candidate may be an
# old or new lrs-vm.  Only the two \pdfsavepos markers are compared.
set -euo pipefail

REF=${1:?reference pdflatex}
CAND=${2:?candidate lrs-vm}
FMT=${3:?lrs format}
WORK=${WORK:-/var/tmp/lrs-hpack-expand-ratio-repro}

rm -rf "$WORK"
mkdir -p "$WORK"

python3 - "$WORK" <<'PY'
import pathlib
import sys

work = pathlib.Path(sys.argv[1])
template = r'''\documentclass[11pt]{article}
\usepackage[protrusion=%(protrusion)s,expansion=%(expansion)s,stretch=20,shrink=20,step=1]{microtype}
\pdfprotrudechars=2 \pdfadjustspacing=2
\parindent=0pt
\begin{document}
\newbox\linebox
\newdimen\pw
\pw=\fontdimen6\font
\count255=\lpcode\font`v
\multiply\pw by \count255 \divide\pw by 1000
\setbox\linebox\hbox{\kern-\pw vectors to a basis of $V$. This requires at most $m-a$ columns}
\newdimen\nat \nat=\wd\linebox
\ifnum%(tie)s=1
\parshape 2 0pt \dimexpr\nat-55sp\relax 0pt \hsize
\else
\parshape 2 0pt \hsize 0pt \hsize
\fi
\noindent vectors\pdfsavepos\write16{SP1:\the\pdflastxpos:\the\pdflastypos} to a basis of $V$. This requires at most $m-a$ columns\pdfsavepos\write16{SP2:\the\pdflastxpos:\the\pdflastypos}\break
tail line\par
\end{document}
'''
variants = [
    ("tie-on", "true", "true", 1),
    ("tie-protrusion-off", "false", "true", 1),
    ("tie-expansion-off", "true", "false", 1),
    ("tie-both-off", "false", "false", 1),
    ("natural-line-control", "true", "true", 0),
]
for name, protrusion, expansion, tie in variants:
    (work / f"{name}.tex").write_text(template % {
        "protrusion": protrusion,
        "expansion": expansion,
        "tie": tie,
    })
PY

export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C TMPDIR=/var/tmp

run_one() {
  local name=$1 engine=$2
  local dir="$WORK/$engine-$name"
  mkdir -p "$dir"
  cp "$WORK/$name.tex" "$dir/"
  (
    cd "$dir"
    if [ "$engine" = reference ]; then
      timeout 90 "$REF" -no-shell-escape -interaction=nonstopmode "$name.tex" > run.out 2>&1 || true
    else
      timeout 90 "$CAND" -no-shell-escape -fmt="$FMT" -interaction=nonstopmode "$name.tex" > run.out 2>&1 || true
    fi
  )
}

printf '%-24s %-32s %-32s %s\n' variant reference-markers candidate-markers match
for name in tie-on tie-protrusion-off tie-expansion-off tie-both-off natural-line-control; do
  run_one "$name" reference
  run_one "$name" candidate
  ref=$(grep -ao 'SP[12]:[0-9]*:[0-9]*' "$WORK/reference-$name/$name.log" | tr '\n' ' ')
  cand=$(grep -ao 'SP[12]:[0-9]*:[0-9]*' "$WORK/candidate-$name/$name.log" | tr '\n' ' ')
  if [ -n "$ref" ] && [ "$ref" = "$cand" ]; then match=exact; else match=DIFF; fi
  printf '%-24s %-32s %-32s %s\n' "$name" "${ref% }" "${cand% }" "$match"
done
