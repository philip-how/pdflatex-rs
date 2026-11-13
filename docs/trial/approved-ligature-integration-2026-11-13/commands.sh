#!/bin/sh
# Verification commands for the approved partial ligature integration.
# Run from the integration checkout.  Raw outputs stay outside git.
set -eu

export PATH="$HOME/.cargo/bin:$PATH"
export SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C
export TMPDIR=/var/tmp

FORMAT=/home/philip/.cache/latex-rs-build-tmp/lrs-vm-latex-fmt.wc2GzE/ours/pdflatex.lfmt
SPCONF=/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-2026-11-13/sources/arxiv-2611.14043/spconf.sty
OUT=/home/philip/.cache/latex-rs-build-tmp/corpus-stage2-native-pilot-2026-11-13/approved-ligature-2026-11-13

# 1. Full suite: actual 511 passed / 0 failed / 21 ignored.
cargo test -j1 -p lrs-vm -p lrs-kpse

# 2. Original 14043 live oracle: 1 passed.
LRS_REAL_FORMAT="$FORMAT" LRS_LINEBREAK_14043_SPCONF="$SPCONF" \
  cargo test -j1 -p lrs-vm --test linebreak_14043 -- --ignored --nocapture

# 3. Permanent font-six known gap: deliberately red, 1 failed, not a pass.
LRS_PDFTEX=/home/philip/.local/bin/pdftex \
  cargo test -j1 -p lrs-vm --test font6_ligature_known_gap -- --ignored --nocapture

# 4. Four affected stage-2 documents: 4/4 gate+target+every-pass aux pass.
python3 docs/trial/approved-ligature-integration-2026-11-13/run_affected_cases.py \
  --output "$OUT"
