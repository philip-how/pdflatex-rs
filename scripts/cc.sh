#!/bin/sh
# C compiler shim.  The development container has no system cc, so a
# repository-local Zig installation is used when present.  On a normal machine
# this falls back to the system compiler.
set -eu
here="$(cd "$(dirname "$0")/.." && pwd)"
if [ -x "$here/.tools/zig/zig" ]; then
    exec "$here/.tools/zig/zig" cc "$@"
fi
exec cc "$@"
