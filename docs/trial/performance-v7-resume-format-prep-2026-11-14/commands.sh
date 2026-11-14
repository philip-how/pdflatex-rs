#!/usr/bin/env bash
# Reproduce the private V7 fresh-resume format preparation evidence.
#
# One optimization: resume no longer materializes the format State after
# matching the capsule's exact canonical path/length/full-file SHA-256 and
# validating framing.  The reviewed full-load route remains the control.
set -euo pipefail

REPO=/home/philip/.t3/worktrees/latex-rs/t3-aa69a076-a6e4e4ac00b946da
EVID="$REPO/docs/trial/performance-v7-resume-format-prep-2026-11-14"
TARGET=/var/tmp/v7-resume-format-target
RELEASE=/var/tmp/v7-resume-format-release
FMT=/home/philip/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt
BASELINE=/var/tmp/v7-suffix-measure-target/release/deps/lrs_vm-2e9ad020dd81c7a8
FINAL="$RELEASE/release/deps/lrs_vm-2e9ad020dd81c7a8"
CACHE=${V7_FRESH_CACHE:-/home/philip/.cache/latex-rs-v7-fresh-format-2026-11-14}
export PATH=/home/philip/.cargo/bin:$PATH
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 TMPDIR=/var/tmp

test -z "$(git -C "$REPO" diff --name-only 6f0af6fc502d8bb089df7e7b644a6d66c869e1fd..HEAD -- crates)"
test "$(sha256sum "$FMT" | cut -d' ' -f1)" = \
  a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea
test "$(sha256sum "$BASELINE" | cut -d' ' -f1)" = \
  99f41e3e1c678056a1c945e50538952e5a2922fe62ed07bc303ff54254f4d395
test "$(sha256sum "$FINAL" | cut -d' ' -f1)" = \
  d92e8fa5621489928f97c78c9643d715d96f0137804b763918eaf00331c1e813

# Serial debug build for the focused controls and the one full native suite.
( cd "$REPO" && CARGO_TARGET_DIR="$TARGET" \
  cargo test -p lrs-vm --lib --no-run --locked --offline )

# Positive: independent fresh-format resume vs old full-load resume vs clean
# edited rebuild; exact log/PDF/aux.
( cd "$REPO" && env LRS_CHECKPOINT_FORMAT="$FMT" \
    LRS_CHECKPOINT_EVIDENCE_ROOT="$CACHE/focused-green" \
    SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C \
    TMPDIR=/var/tmp taskset -c 3 "$TARGET/debug/deps/lrs_vm-a7deaa6d1f4f3644" \
    checkpoint::tests::loaded_edit_fresh_format_resume_matches_full_load_control \
    --ignored --nocapture --test-threads=1 )

# Fresh negatives: prefix/dependency/raw/aux/log/env/path/format framing/
# state identity/font tables/tracking/reuse/append/rollback.
( cd "$REPO" && env LRS_CHECKPOINT_FORMAT="$FMT" \
    LRS_CHECKPOINT_EVIDENCE_ROOT="$CACHE/focused-negative" \
    SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C \
    TMPDIR=/var/tmp taskset -c 3 "$TARGET/debug/deps/lrs_vm-a7deaa6d1f4f3644" \
    checkpoint::tests::loaded_edit_fresh_format_negative_controls \
    --ignored --nocapture --test-threads=1 )

# All existing loaded controls plus the two new mode tests.
( cd "$REPO" && env LRS_CHECKPOINT_FORMAT="$FMT" \
    LRS_CHECKPOINT_EVIDENCE_ROOT="$CACHE/focused-loaded" \
    SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 TZ=UTC LC_ALL=C LANG=C \
    TMPDIR=/var/tmp taskset -c 3 "$TARGET/debug/deps/lrs_vm-a7deaa6d1f4f3644" \
    checkpoint::tests::loaded_ --ignored --nocapture --test-threads=1 )

# Existing checkpoint controls.
( cd "$REPO" && env SOURCE_DATE_EPOCH=1763000000 FORCE_SOURCE_DATE=1 \
    TZ=UTC LC_ALL=C LANG=C TMPDIR=/var/tmp taskset -c 3 \
    "$TARGET/debug/deps/lrs_vm-a7deaa6d1f4f3644" checkpoint::tests:: \
    --test-threads=1 )

# One final full native suite (actual counts in the committed log).
( cd "$REPO" && CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=1 TMPDIR=/var/tmp \
  CARGO_TARGET_DIR="$TARGET" taskset -c 3 \
  cargo test -j1 -p lrs-vm -p lrs-kpse --locked --offline )

# Serial release build of the same source.
( cd "$REPO" && CARGO_TARGET_DIR="$RELEASE" \
  cargo test -p lrs-vm --lib --release --no-run --locked --offline )

# Paired fresh-process performance: baseline old route vs final new route,
# 2 warmups + 7 alternating samples per fixture, exact outputs each sample.
( cd "$REPO" && taskset -c 3 python3 "$EVID/bench_fresh_resume.py" )
# This writes raw-performance.json in $EVID.

# Self-excluding manifest; verify from a fresh archive (as committed).
( cd "$EVID" && find . -type f ! -name MANIFEST.sha256 -print0 | sort -z | \
    xargs -0 sha256sum > MANIFEST.sha256 )
TMP=$(mktemp -d /var/tmp/v7-fresh-archive.XXXXXX)
( cd "$REPO" && git archive HEAD docs/trial/performance-v7-resume-format-prep-2026-11-14 ) | \
  tar -x -C "$TMP"
( cd "$TMP/docs/trial/performance-v7-resume-format-prep-2026-11-14" && \
  sha256sum -c MANIFEST.sha256 )
rm -rf "$TMP"
