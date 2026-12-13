#!/usr/bin/env bash
set -euo pipefail

args=("$@")
for ((i = 0; i + 1 < ${#args[@]}; i++)); do
    if [[ ${args[i]} == --crate-name && ${args[i+1]} == zlib_rs ]]; then
        args=()
        for arg; do
            if [[ $arg != -Cprofile-use=* ]]; then
                args+=("$arg")
            fi
        done
        break
    fi
done

exec "$PDFLATEX_RS_PGO_RUSTC" "${args[@]}"
