#!/bin/sh
# Reproduce the unread-suffix research campaign.
#
# This script applies its own retained temporary patch to a clean protected
# source tree, builds one serial release libtest executable in the canonical
# target, runs the three gated campaigns into a scratch evidence directory,
# restores only the files it touched, and verifies the retained bytes.
#
# It refuses to start if the protected source tree is not clean, so it never
# restores or discards someone else's changes.

set -eu

ROOT=$(git rev-parse --show-toplevel)
BUNDLE="$ROOT/docs/trial/unread-suffix-snapshot-2026-11-16"
PATCH="$BUNDLE/instrumentation/instrumentation.patch"
PATCH_SHA256="d388ea0de36225f38e88047124e391366abf0e31e309e6db83f05d47584f45c6"
TARGET=/var/tmp/hyperref-canonical-role-2026-11-15/target
FORMAT="$HOME/.cache/latex-rs-build-tmp/etex-middle-delimiters-2026-11-13/pdflatex.lfmt"
FORMAT_SHA256="a527f09a4bfdee2c0bcd1457912932d1ccbda9d9ec64d3481dd37c91fa78eaea"
ORDINARY=/var/tmp/lrs-session-r1-r5-2026-11-15/helpers/lrs-vm-release
ORDINARY_SHA256="ba99a5d5c7581066ca336389a387e3edd6430087b647f8abcaa4af4f42866d8a"
OUT=${LRS_REPRO_OUT:-/var/tmp/lrs-unread-repro-2026-11-16}
NEW_FILES="crates/lrs-vm/src/deepsnap.rs crates/lrs-vm/src/unread.rs crates/lrs-vm/src/session/unread_suffix_tests.rs"
PROTECTED="crates scripts bench Cargo.toml Cargo.lock vendor .cargo"

cleanup() {
    cd "$ROOT" || return 0
    rm -f $NEW_FILES
    git checkout -- crates 2>/dev/null || true
}
trap cleanup EXIT INT TERM

cd "$ROOT"

echo "== prerequisite hashes =="
echo "$FORMAT_SHA256  $FORMAT" | sha256sum -c -
echo "$ORDINARY_SHA256  $ORDINARY" | sha256sum -c -
echo "$PATCH_SHA256  $PATCH" | sha256sum -c -

echo "== protected tree must be clean =="
if ! git diff --quiet -- $PROTECTED; then
    echo "refusing to start: protected source tree already differs" >&2
    git diff --stat -- $PROTECTED >&2
    exit 1
fi
for file in $NEW_FILES; do
    if [ -e "$file" ]; then
        echo "refusing to start: $file already exists" >&2
        exit 1
    fi
done
git apply --check "$PATCH"
git apply "$PATCH"
echo "temporary patch applied"

echo "== serial release build =="
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_INCREMENTAL=0
export TMPDIR=/var/tmp
export SOURCE_DATE_EPOCH=946684800
export FORCE_SOURCE_DATE=1
export TZ=UTC
export LC_ALL=C
export LANG=C

cargo test -p lrs-vm --release --no-run --target-dir "$TARGET" -j1 \
    --message-format=json > /var/tmp/lrs-unread-cargo-messages.json
EXE=$(python3 - <<'PY'
import json
path = None
with open('/var/tmp/lrs-unread-cargo-messages.json') as handle:
    for line in handle:
        try:
            message = json.loads(line)
        except json.JSONDecodeError:
            continue
        if message.get('reason') != 'compiler-artifact':
            continue
        profile = message.get('profile', {})
        target = message.get('target', {})
        if profile.get('test') and 'lib' in target.get('kind', []) and target.get('name') == 'lrs_vm':
            executable = message.get('executable')
            if executable:
                path = executable
if not path:
    raise SystemExit('libtest executable not found in cargo JSON output')
print(path)
PY
)
echo "libtest executable: $EXE"
sha256sum "$EXE"

rm -rf "$OUT"
mkdir -p "$OUT"
"$EXE" --list > "$OUT/actual-test-list.txt"
export LRS_UNREAD_OUT="$OUT"
RUN="taskset -c 3 $EXE --nocapture"
if ! command -v taskset >/dev/null 2>&1; then
    RUN="$EXE --nocapture"
fi

echo "== campaign 1: exactness, no-capture control, commit, settling, negatives =="
LRS_UNREAD_EXACTNESS=1 $RUN session::unread_suffix_tests::unread_suffix_exactness_campaign
echo "== campaign 2: timing, two warmups + n=5 =="
LRS_UNREAD_TIMING=1 $RUN session::unread_suffix_tests::unread_suffix_timing_campaign
echo "== campaign 3: memory and typed owner inventory =="
LRS_UNREAD_MEMORY=1 $RUN session::unread_suffix_tests::unread_suffix_memory_campaign

echo "== verify retained bytes =="
python3 "$BUNDLE/verify_evidence.py" "$OUT"

echo "== restore only this patch =="
cleanup
trap - EXIT INT TERM
if ! git diff --quiet -- $PROTECTED; then
    echo "protected tree differs after cleanup" >&2
    exit 1
fi
echo "protected source/test diff vs base is empty"
