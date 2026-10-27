#!/bin/sh
# Linker shim for machines without gcc/clang.  rust-lld is shipped with the
# Rust toolchain and understands the arguments rustc passes it.
set -eu
if command -v rustc >/dev/null 2>&1; then
    RUSTC=rustc
elif [ -x "$HOME/.cargo/bin/rustc" ]; then
    RUSTC="$HOME/.cargo/bin/rustc"
else
    echo "rustc not found" >&2
    exit 1
fi
SYSROOT="$("$RUSTC" --print sysroot)"
HOST="$("$RUSTC" -vV | sed -n 's/^host: //p')"
exec "$SYSROOT/lib/rustlib/$HOST/bin/rust-lld" "$@"
