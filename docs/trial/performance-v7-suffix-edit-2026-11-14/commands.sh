#!/usr/bin/env bash
# Reproduce the V7 loaded-LaTeX suffix-edit measurement.
#
# This is measurement-only: no production source/profile/format change.
# It rebuilds one release libtest helper from the checked-out trial source,
# renders the predeclared fixtures, times 2 warmups + 7 pairs per fixture,
# runs the focused V6/V7 controls, and verifies the committed evidence.
set -euo pipefail

REPO=/home/philip/.t3/worktrees/latex-rs/t3-168ab1c0-972c8015445a4f76
EVID="$REPO/docs/trial/performance-v7-suffix-edit-2026-11-14"
TARGET=/var/tmp/v7-suffix-measure-target
BIN="$TARGET/release/deps/lrs_vm-2e9ad020dd81c7a8"
FMT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
CACHE=${V7_SUFFIX_CACHE:-/home/philip/.cache/latex-rs-v7-suffix-2026-11-14}
export PATH=/home/philip/.cargo/bin:$HOME/.TinyTeX/bin/x86_64-linux:$PATH
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 TMPDIR=/var/tmp

test "$(git -C "$REPO" rev-parse HEAD)" = e23b4dc34a2035ab1582f3ee8b10f9952da76734
test "$(sha256sum "$FMT" | cut -d' ' -f1)" = \
  a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea
test "$(sha256sum "$BIN" | cut -d' ' -f1)" = \
  99f41e3e1c678056a1c945e50538952e5a2922fe62ed07bc303ff54254f4d395

# One release libtest helper; serial build, own target, no retained overwrite.
( cd "$REPO" && CARGO_TARGET_DIR="$TARGET" \
  cargo test -p lrs-vm --lib --release --no-run --locked --offline )

cd "$EVID"
python3 make_fixtures.py
V7_SUFFIX_CACHE="$CACHE" V7_REPS=7 V7_WARMUPS=2 python3 bench_v7_suffix.py

# Focused controls; stdout and stderr are both kept.
mkdir -p tests
env LRS_CHECKPOINT_FORMAT="$FMT" \
    LRS_CHECKPOINT_EVIDENCE_ROOT="$CACHE/focused-v7" \
    SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C \
    LANG=C TMPDIR=/var/tmp taskset -c 3 "$BIN" \
    checkpoint::tests::loaded_edit_suffix_reuse_matches_clean_edited_rebuild \
    --ignored --nocapture --test-threads=1 \
    > tests/focused-v7.stdout.log 2> tests/focused-v7.stderr.log
env SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C \
    LANG=C TMPDIR=/var/tmp taskset -c 3 "$BIN" checkpoint::tests:: \
    --test-threads=1 \
    > tests/checkpoint-controls.stdout.log 2> tests/checkpoint-controls.stderr.log
env LRS_CHECKPOINT_FORMAT="$FMT" \
    LRS_CHECKPOINT_EVIDENCE_ROOT="$CACHE/focused-loaded" \
    SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C \
    LANG=C TMPDIR=/var/tmp taskset -c 3 "$BIN" \
    checkpoint::tests::loaded_ --ignored --nocapture --test-threads=1 \
    > tests/focused-loaded.stdout.log 2> tests/focused-loaded.stderr.log

python3 verify_evidence.py

# Self-excluding manifest and the external raw manifest.
( find . -type f ! -name MANIFEST.sha256 ! -name archive-verification.txt \
    -print0 | sort -z | xargs -0 sha256sum > MANIFEST.sha256 )
( cd "$CACHE" && find . -type f ! -name raw-sha256.txt -print0 | sort -z | \
    xargs -0 sha256sum > raw-sha256.txt )

echo "measurement and evidence verification complete"
