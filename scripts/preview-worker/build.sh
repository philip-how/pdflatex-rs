#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 || -z "$1" ]]; then
    echo "Usage: POPPLER_CPP_INCLUDE_DIR=/path/to/poppler/cpp POPPLER_CPP_LIB=/path/to/libpoppler-cpp.so.2 $0 <output-binary>" >&2
    exit 2
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT_BIN="$1"
CXX="${CXX:-g++}"

POPPLER_INC="${POPPLER_CPP_INCLUDE_DIR:-}"
if [[ -z "$POPPLER_INC" && -d /usr/include/poppler/cpp ]]; then
    POPPLER_INC="/usr/include/poppler/cpp"
fi
if [[ -z "$POPPLER_INC" ]] && command -v pkg-config >/dev/null 2>&1; then
    POPPLER_INC="$(pkg-config --variable=includedir poppler-cpp 2>/dev/null || true)/poppler/cpp"
fi
if [[ -z "$POPPLER_INC" || ! -d "$POPPLER_INC" ]]; then
    echo "ERROR: Poppler C++ headers not found; set POPPLER_CPP_INCLUDE_DIR to version-matched poppler/cpp headers" >&2
    exit 1
fi

POPPLER_LIB="${POPPLER_CPP_LIB:-}"
if [[ -z "$POPPLER_LIB" && -f /usr/lib/x86_64-linux-gnu/libpoppler-cpp.so.2 ]]; then
    POPPLER_LIB="/usr/lib/x86_64-linux-gnu/libpoppler-cpp.so.2"
fi
if [[ -z "$POPPLER_LIB" || ! -f "$POPPLER_LIB" ]]; then
    echo "ERROR: Poppler C++ shared library not found; set POPPLER_CPP_LIB to libpoppler-cpp.so.2" >&2
    exit 1
fi

mkdir -p "$(dirname "$OUT_BIN")"
"$CXX" -std=c++20 -O2 -Wall -Wextra -Werror \
    -I"$POPPLER_INC" \
    "$SCRIPT_DIR/worker.cpp" \
    "$POPPLER_LIB" \
    -ldl \
    -Wl,--export-dynamic-symbol=FT_New_Memory_Face \
    -Wl,--export-dynamic-symbol=FT_Done_Face \
    -Wl,--export-dynamic-symbol=FT_Done_FreeType \
    -Wl,--export-dynamic-symbol=FT_Set_Transform \
    -Wl,--export-dynamic-symbol=FT_Set_Char_Size \
    -Wl,--export-dynamic-symbol=FT_Set_Pixel_Sizes \
    -Wl,--export-dynamic-symbol=FT_Load_Glyph \
    -Wl,--export-dynamic-symbol=FT_Outline_Get_CBox \
    -Wl,--export-dynamic-symbol=FT_Render_Glyph \
    -Wl,--export-dynamic-symbol=FT_Get_Glyph \
    -Wl,--export-dynamic-symbol=FT_Outline_Decompose \
    -Wl,--export-dynamic-symbol=FT_Outline_Check \
    -o "$OUT_BIN"
