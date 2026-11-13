#!/usr/bin/env bash
# Reproduce the font-ID-6 reference debug run.
#
# Inputs (outside git):
#   SRC    TeX Live 2026 source tree, texlive-20260301-source
#   PDFTEX canonical pdftex.web, SHA256 a40dcca596559e0fe72b9b0468c14a2b5265f5acc8109958784db94b006529e6
#   TEXMIN exact source: font6-min/ref/main.tex from the review cache
#
# Usage: ./run.sh /path/to/texlive-20260301-source /path/to/build /path/to/main.tex
set -euo pipefail

SRC=$(cd "${1:?source tree}" && pwd)
mkdir -p "${2:?build directory}"
BUILD=$(cd "$2" && pwd)
MAIN=$(cd "$(dirname "${3:?main.tex}")" && pwd)/$(basename "$3")
REPO=$(cd "$(dirname "$0")/../../.." && pwd)
WEB=${PDFTEX_WEB:-$REPO/.spec/pdftex.web}

# The release tarball's pdftex.web is 38537f...; the pinned .spec file is
# a40dcca5..., which differs only in pdf_write_obj (4 lines).  Replace it
# with the pinned file before applying the instrumentation patch.
cp "$WEB" "$SRC/texk/web2c/pdftexdir/pdftex.web"
patch -p1 -d "$SRC" < "$(dirname "$0")/pdftex-trace.patch"

mkdir -p "$BUILD"
cd "$BUILD"
"$SRC/configure" --without-x --disable-shared --disable-all-pkgs \
  --enable-pdftex --disable-synctex --disable-xetex --enable-missing \
  -C CFLAGS=-g CXXFLAGS=-g > configure.log 2>&1
make -j1 > make-libs.log 2>&1
make -C texk/web2c -j1 pdftex > make-pdftex.log 2>&1

mkdir -p run
cp "$MAIN" run/main.tex
cd run
env SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C TMPDIR=/var/tmp \
  TEXMFROOT=/home/philip/.TinyTeX \
  TEXMFCNF=/home/philip/.TinyTeX/texmf-dist/web2c \
  "$BUILD/texk/web2c/pdftex" -ini -etex -no-shell-escape \
  -interaction=nonstopmode main.tex > run.out 2>&1
grep -E '^(PW-|MKV-)' main.log > trace.txt
sha256sum main.pdf
