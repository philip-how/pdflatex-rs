#!/usr/bin/env bash
# Download the TeX specifications and the TRIP test files into .spec/.
#
# Idempotent: files that already exist (and are non-empty) are skipped.
# All downloads are checked: curl -f makes any HTTP error fatal.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
SPEC="$ROOT/.spec"
TRIP="$SPEC/triptrap"

mkdir -p "$SPEC" "$TRIP"

fetch() {
    url=$1
    dest=$2
    if [ -s "$dest" ]; then
        echo "skip  ${dest#$ROOT/}"
        return
    fi
    echo "fetch $url"
    tmp="$dest.part"
    rm -f "$tmp"
    if ! curl -fsSL --retry 3 --connect-timeout 20 -o "$tmp" "$url"; then
        rm -f "$tmp"
        echo "error: failed to download $url" >&2
        exit 1
    fi
    mv "$tmp" "$dest"
}

# The two sources that define the semantics.
fetch https://mirrors.ctan.org/systems/knuth/dist/tex/tex.web        "$SPEC/tex.web"
fetch https://raw.githubusercontent.com/TeX-Live/texlive-source/trunk/texk/web2c/etexdir/etex.ch "$SPEC/etex.ch"
fetch https://raw.githubusercontent.com/TeX-Live/texlive-source/trunk/texk/web2c/pdftexdir/pdftex.web "$SPEC/pdftex.web"

# The TeX TRIP test.  This list is the trip-related subset of
# https://api.github.com/repos/TeX-Live/texlive-source/contents/texk/web2c/triptrap
# (trap.* / mtrap.* / mftrap.* / mptrap.* belong to the Metafont and
# MetaPost trap tests.)
for f in README texmf.cnf \
         trip.tex trip.pl trip.fot trip.log tripin.log trip.typ \
         trip.diffs tripman.tex tripos.tex trip1.in trip2.in; do
    fetch "https://raw.githubusercontent.com/TeX-Live/texlive-source/trunk/texk/web2c/triptrap/$f" "$TRIP/$f"
done

# pdfTeX manual.  texlive-source has no text source for it; CTAN ships the
# LaTeX source as systems/doc/pdftex/manual/pdftex.tex.
fetch https://mirrors.ctan.org/systems/doc/pdftex/manual/pdftex.tex "$SPEC/pdftex-manual.tex"

echo "spec files are in ${SPEC#$ROOT/}"
