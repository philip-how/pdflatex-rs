#!/bin/sh
# V8 package/memoir verification pilot.  Evidence only; no build and no source
# edits.  Runs the retained exact-source test helper as independent processes.
set -eu
cd "$(git rev-parse --show-toplevel)/docs/trial/v8-package-memoir-verification-2026-11-14"
export TMPDIR=/var/tmp
export V8_PM_ROOT="${V8_PM_ROOT:-/var/tmp/v8-package-memoir-2026-11-14}"
export TZ=UTC LC_ALL=C LANG=C
# Driver verifies these identities before running:
#   helper /var/tmp/v8-receipt-manager-target/debug/deps/lrs_vm-a7deaa6d1f4f3644
#          SHA-256 e7a8b047d0c008cba4b15cfa5bce2614580d305ebe04549d2458bc898c60e393
#   format /home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
#          SHA-256 a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea
python3 driver.py
sha256sum -c MANIFEST.sha256
