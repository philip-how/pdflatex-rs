#!/bin/sh
set -eu
cd "$(dirname "$0")"
if awk 'NF >= 2 { print $2 }' MANIFEST.sha256 | sort | uniq -d | grep -q .; then
    echo "duplicate manifest path" >&2
    exit 1
fi
if awk 'NF >= 2 { print $2 }' MANIFEST.sha256 | grep -qx 'MANIFEST.sha256'; then
    echo "manifest must be self-excluding" >&2
    exit 1
fi
sha256sum -c MANIFEST.sha256
