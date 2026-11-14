#!/usr/bin/env bash
# Write a self-excluding SHA-256 manifest for one evidence directory.
set -euo pipefail
DIR=${1:?usage: write-manifest.sh <directory>}
cd "$DIR"
find . -type f ! -name MANIFEST.sha256 -print0 \
  | LC_ALL=C sort -z \
  | xargs -0 -r sha256sum > MANIFEST.sha256
sha256sum MANIFEST.sha256
