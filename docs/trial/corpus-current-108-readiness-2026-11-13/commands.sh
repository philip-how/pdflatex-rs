#!/usr/bin/env bash
# Report-local commands for the 2026-11-13/14 current-engine all-108 checkpoint.
# No build, format rebuild, package install, source edit or reference campaign.
set -euo pipefail

WORKTREE=/home/philip/.t3/worktrees/latex-rs/t3-4887f267
CACHE=/home/philip/.cache/latex-rs-build-tmp/corpus-current-108-readiness-2026-11-13
HERE="$WORKTREE/docs/trial/corpus-current-108-readiness-2026-11-13"
export TMPDIR=/var/tmp SOURCE_DATE_EPOCH=946684800 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C
export PATH="$HOME/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH"

# 1. Lock the deduplicated 108-case inventory before any outcome is observed.
cd "$WORKTREE"
python3 "$HERE/run_readiness.py" --preflight

# 2. One consolidated run. The retained reviewed union binary and genuine
#    schema-33 format are verified by hash; 38 early-intake cases rehydrate only
#    missing per-pass reference auxiliary evidence into the new cache; 70 cases
#    reuse retained per-pass reference bytes read-only.
python3 "$HERE/run_readiness.py" --deadline-utc 2026-11-14T00:42:00Z

# 3. Re-aggregate all 108 case records without rerunning anything.
python3 "$HERE/run_readiness.py" --aggregate-only

# 4. Verify the self-excluding raw manifest (6812 files).
cd "$CACHE"
sha256sum -c raw-sha256.txt

# 5. Verify the report-local artifact manifest from its directory.
cd "$HERE"
sha256sum -c artifact-manifest.sha256

# Engine / format identities (not rebuilt or overwritten):
#   binary 64312352 B SHA256 fbd86fda58bc5482a105cd8375dd6dc26a0926a5ca2a54fa46e5237620ca762c
#   format 11326570 B SHA256 a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea
#   format magic LRSFMT01, schema 33
